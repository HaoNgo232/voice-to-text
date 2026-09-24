use std::io::Cursor;
use std::path::Path;

use flacenc::bitsink::ByteSink;
use flacenc::component::BitRepr;
use flacenc::config::Encoder as FlacEncoder;
use flacenc::error::Verify;
use flacenc::source::MemSource;
use hound::{WavReader, WavSpec, WavWriter};

use super::resample::{downmix_to_mono, resample_mono_pcm};
use crate::error::AudioError;

pub const STANDARD_SAMPLE_RATE: u32 = 16000;
pub const STANDARD_CHANNELS: u16 = 1;
pub const STANDARD_BITS_PER_SAMPLE: u16 = 16;

/// FLAC block size in samples (recommended 4096 for low-latency speech audio).
const FLAC_BLOCK_SIZE: usize = 4096;

/// Represents raw audio data in memory, preserving samples for immediate retries
/// without re-speaking in case of network or transcription failures.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl AudioBuffer {
    pub fn new(sample_rate: u32, channels: u16, samples: Vec<i16>) -> Self {
        Self {
            sample_rate,
            channels,
            samples,
        }
    }

    /// Creates an empty audio buffer with standard 16kHz mono parameters.
    pub fn empty() -> Self {
        Self {
            sample_rate: STANDARD_SAMPLE_RATE,
            channels: STANDARD_CHANNELS,
            samples: Vec::new(),
        }
    }

    /// Returns true if the audio buffer contains no samples.
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Returns the number of PCM samples in this buffer.
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Returns the duration of the audio in seconds.
    pub fn duration_seconds(&self) -> f32 {
        if self.sample_rate == 0 || self.channels == 0 {
            return 0.0;
        }
        let total_frames = self.samples.len() / self.channels as usize;
        total_frames as f32 / self.sample_rate as f32
    }

    /// Converts the buffer to standard 16kHz mono PCM.
    pub fn to_16k_mono(&self) -> Self {
        if self.sample_rate == STANDARD_SAMPLE_RATE && self.channels == STANDARD_CHANNELS {
            return self.clone();
        }

        let mono_samples = downmix_to_mono(&self.samples, self.channels);
        let resampled = resample_mono_pcm(&mono_samples, self.sample_rate, STANDARD_SAMPLE_RATE);

        Self {
            sample_rate: STANDARD_SAMPLE_RATE,
            channels: STANDARD_CHANNELS,
            samples: resampled,
        }
    }

    /// Encodes the audio buffer into 16-bit PCM WAV byte buffer.
    pub fn to_wav_bytes(&self) -> Result<Vec<u8>, AudioError> {
        if self.is_empty() {
            return Err(AudioError::EmptyBuffer);
        }

        let spec = WavSpec {
            channels: self.channels,
            sample_rate: self.sample_rate,
            bits_per_sample: STANDARD_BITS_PER_SAMPLE,
            sample_format: hound::SampleFormat::Int,
        };

        let mut cursor = Cursor::new(Vec::new());
        let mut writer = WavWriter::new(&mut cursor, spec)
            .map_err(|e| AudioError::WavEncodeError(e.to_string()))?;

        for &sample in &self.samples {
            writer
                .write_sample(sample)
                .map_err(|e| AudioError::WavEncodeError(e.to_string()))?;
        }

        writer
            .finalize()
            .map_err(|e| AudioError::WavEncodeError(e.to_string()))?;

        Ok(cursor.into_inner())
    }

    /// Encodes the audio buffer to lossless FLAC bytes.
    ///
    /// FLAC is lossless and typically reduces uncompressed PCM WAV size by 40–60%,
    /// significantly reducing upload payload to Groq Whisper API.
    /// Returns `Err` if encoding fails so the caller can fall back to WAV.
    pub fn to_flac_bytes(&self) -> Result<Vec<u8>, AudioError> {
        if self.is_empty() {
            return Err(AudioError::EmptyBuffer);
        }

        if self.channels == 0 || self.sample_rate == 0 {
            return Err(AudioError::UnsupportedFormat(
                "Invalid channels or sample rate".to_string(),
            ));
        }

        if !self.samples.len().is_multiple_of(self.channels as usize) {
            return Err(AudioError::UnsupportedFormat(
                "Sample count is not a multiple of channel count".to_string(),
            ));
        }

        let total_frames = self.samples.len() / self.channels as usize;
        if total_frames < 32 {
            return Err(AudioError::FlacEncodeError(
                "Audio buffer has fewer than 32 frames (FLAC minimum block size is 32)".to_string(),
            ));
        }

        // FLAC encoder requires every frame block size to be in [32, 65535].
        // If total_frames <= FLAC_BLOCK_SIZE, encode as a single frame of size total_frames.
        // Otherwise, adjust block_size <= FLAC_BLOCK_SIZE so the final block also has >= 32 frames.
        let block_size = if total_frames <= FLAC_BLOCK_SIZE {
            total_frames
        } else {
            let mut candidate_block_size = FLAC_BLOCK_SIZE;
            while candidate_block_size >= 32 {
                let rem = total_frames % candidate_block_size;
                if rem == 0 || rem >= 32 {
                    break;
                }
                candidate_block_size -= 1;
            }
            if candidate_block_size < 32 {
                32
            } else {
                candidate_block_size
            }
        };

        // flacenc requires i32 samples; sign-extend i16 samples.
        let samples_i32: Vec<i32> = self.samples.iter().map(|&s| s as i32).collect();

        let config = FlacEncoder::default()
            .into_verified()
            .map_err(|(_, e)| AudioError::FlacEncodeError(format!("FLAC config error: {e}")))?;

        let source = MemSource::from_samples(
            &samples_i32,
            self.channels as usize,
            STANDARD_BITS_PER_SAMPLE as usize,
            self.sample_rate as usize,
        );

        let stream = flacenc::encode_with_fixed_block_size(&config, source, block_size)
            .map_err(|e| AudioError::FlacEncodeError(format!("FLAC encode error: {e}")))?;

        let mut sink = ByteSink::new();
        stream
            .write(&mut sink)
            .map_err(|e| AudioError::FlacEncodeError(format!("FLAC write error: {e}")))?;

        Ok(sink.as_slice().to_vec())
    }

    /// Parses an in-memory WAV byte slice into an `AudioBuffer`.
    pub fn from_wav_bytes(bytes: &[u8]) -> Result<Self, AudioError> {
        let cursor = Cursor::new(bytes);
        let mut reader =
            WavReader::new(cursor).map_err(|e| AudioError::WavDecodeError(e.to_string()))?;

        let spec = reader.spec();
        let samples: Result<Vec<i16>, _> = reader.samples::<i16>().collect();
        let samples = samples.map_err(|e| AudioError::WavDecodeError(e.to_string()))?;

        Ok(Self {
            sample_rate: spec.sample_rate,
            channels: spec.channels,
            samples,
        })
    }

    /// Reads and decodes a WAV file from the filesystem.
    pub fn from_wav_file<P: AsRef<Path>>(path: P) -> Result<Self, AudioError> {
        let mut reader =
            WavReader::open(path).map_err(|e| AudioError::WavDecodeError(e.to_string()))?;

        let spec = reader.spec();
        let samples: Result<Vec<i16>, _> = reader.samples::<i16>().collect();
        let samples = samples.map_err(|e| AudioError::WavDecodeError(e.to_string()))?;

        Ok(Self {
            sample_rate: spec.sample_rate,
            channels: spec.channels,
            samples,
        })
    }

    /// Saves the current audio buffer as a WAV file.
    pub fn save_wav_file<P: AsRef<Path>>(&self, path: P) -> Result<(), AudioError> {
        let wav_bytes = self.to_wav_bytes()?;
        std::fs::write(path, wav_bytes)?;
        Ok(())
    }

    /// Parses an in-memory FLAC byte slice into an `AudioBuffer`.
    pub fn from_flac_bytes(bytes: &[u8]) -> Result<Self, AudioError> {
        let cursor = Cursor::new(bytes);
        let mut reader = claxon::FlacReader::new(cursor)
            .map_err(|e| AudioError::FlacDecodeError(e.to_string()))?;

        let streaminfo = reader.streaminfo();
        let samples: Result<Vec<i16>, _> = reader.samples().map(|s| s.map(|v| v as i16)).collect();
        let samples = samples.map_err(|e| AudioError::FlacDecodeError(e.to_string()))?;

        Ok(Self {
            sample_rate: streaminfo.sample_rate,
            channels: streaminfo.channels as u16,
            samples,
        })
    }

    /// Reads and decodes a FLAC file from the filesystem.
    pub fn from_flac_file<P: AsRef<Path>>(path: P) -> Result<Self, AudioError> {
        let mut reader = claxon::FlacReader::open(path)
            .map_err(|e| AudioError::FlacDecodeError(e.to_string()))?;

        let streaminfo = reader.streaminfo();
        let samples: Result<Vec<i16>, _> = reader.samples().map(|s| s.map(|v| v as i16)).collect();
        let samples = samples.map_err(|e| AudioError::FlacDecodeError(e.to_string()))?;

        Ok(Self {
            sample_rate: streaminfo.sample_rate,
            channels: streaminfo.channels as u16,
            samples,
        })
    }

    /// Reads and decodes an audio file (.wav or .flac) based on file extension or content.
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, AudioError> {
        let p = path.as_ref();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();

        match ext.as_str() {
            "flac" => Self::from_flac_file(p),
            "wav" => Self::from_wav_file(p),
            _ => {
                if let Ok(buf) = Self::from_wav_file(p) {
                    Ok(buf)
                } else if let Ok(buf) = Self::from_flac_file(p) {
                    Ok(buf)
                } else {
                    Err(AudioError::UnsupportedFormat(format!(
                        "Unsupported audio format for file: {}",
                        p.display()
                    )))
                }
            }
        }
    }

    /// Saves the current audio buffer as a FLAC file.
    pub fn save_flac_file<P: AsRef<Path>>(&self, path: P) -> Result<(), AudioError> {
        let flac_bytes = self.to_flac_bytes()?;
        std::fs::write(path, flac_bytes)?;
        Ok(())
    }

    /// Encodes the audio buffer to Ogg Opus bytes (16kHz mono at 24 kbps).
    ///
    /// Ogg Opus provides exceptional lossy speech compression (~3KB/s),
    /// reducing mobile upload latency from ~30s down to <3s.
    pub fn to_opus_bytes(&self) -> Result<Vec<u8>, AudioError> {
        super::opus::encode_to_opus(self)
    }

    /// Saves the current audio buffer as an Ogg Opus file.
    pub fn save_opus_file<P: AsRef<Path>>(&self, path: P) -> Result<(), AudioError> {
        let opus_bytes = self.to_opus_bytes()?;
        std::fs::write(path, opus_bytes)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_audio_buffer() {
        let buf = AudioBuffer::empty();
        assert!(buf.is_empty());
        assert_eq!(buf.len(), 0);
        assert_eq!(buf.duration_seconds(), 0.0);
        assert!(matches!(buf.to_wav_bytes(), Err(AudioError::EmptyBuffer)));
    }

    #[test]
    fn test_buffer_duration_and_to_16k() {
        // 32000 samples at 32000Hz mono = 1.0 second
        let samples = vec![0i16; 32000];
        let buf = AudioBuffer::new(32000, 1, samples);
        assert_eq!(buf.duration_seconds(), 1.0);

        let converted = buf.to_16k_mono();
        assert_eq!(converted.sample_rate, 16000);
        assert_eq!(converted.channels, 1);
        assert_eq!(converted.len(), 16000);
    }

    #[test]
    fn test_to_flac_bytes_empty_returns_error() {
        let buf = AudioBuffer::empty();
        assert!(matches!(buf.to_flac_bytes(), Err(AudioError::EmptyBuffer)));
    }

    #[test]
    fn test_to_flac_bytes_produces_valid_flac() {
        // 1 second of silence at 16kHz mono
        let samples = vec![0i16; 16000];
        let buf = AudioBuffer::new(16000, 1, samples);
        let flac = buf.to_flac_bytes().expect("FLAC encode should succeed");

        // FLAC files start with the magic bytes "fLaC" (0x66 0x4C 0x61 0x43)
        assert!(flac.len() > 4, "FLAC output should not be empty");
        assert_eq!(
            &flac[..4],
            b"fLaC",
            "FLAC stream must start with fLaC magic"
        );
    }

    #[test]
    fn test_to_flac_bytes_smaller_than_wav_for_speech_like_audio() {
        // Sine wave approximating speech frequency — non-trivial content that FLAC compresses
        let samples: Vec<i16> = (0..16000)
            .map(|i| ((i as f32 * 0.1).sin() * 16000.0) as i16)
            .collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        let wav = buf.to_wav_bytes().expect("WAV encode");
        let flac = buf.to_flac_bytes().expect("FLAC encode");

        assert!(
            flac.len() < wav.len(),
            "FLAC ({} bytes) should be smaller than WAV ({} bytes)",
            flac.len(),
            wav.len()
        );
    }

    #[test]
    fn test_to_flac_bytes_invalid_format_returns_error() {
        let buf_zero_rate = AudioBuffer::new(0, 1, vec![100, 200, 300]);
        assert!(matches!(
            buf_zero_rate.to_flac_bytes(),
            Err(AudioError::UnsupportedFormat(_))
        ));

        let buf_zero_ch = AudioBuffer::new(16000, 0, vec![100, 200, 300]);
        assert!(matches!(
            buf_zero_ch.to_flac_bytes(),
            Err(AudioError::UnsupportedFormat(_))
        ));

        let buf_odd_samples = AudioBuffer::new(16000, 2, vec![100, 200, 300]);
        assert!(matches!(
            buf_odd_samples.to_flac_bytes(),
            Err(AudioError::UnsupportedFormat(_))
        ));
    }

    #[test]
    fn test_to_flac_bytes_fewer_than_32_samples_returns_error() {
        // FLAC encoder minimum block size is 32 samples
        let buf_too_short = AudioBuffer::new(16000, 1, vec![42i16; 31]);
        assert!(matches!(
            buf_too_short.to_flac_bytes(),
            Err(AudioError::FlacEncodeError(_))
        ));
    }

    #[test]
    fn test_to_flac_bytes_bit_for_bit_identical_roundtrip() {
        // Test multiple waveforms and boundary sizes
        let test_cases: Vec<(&str, Vec<i16>)> = vec![
            (
                "minimum_32_samples",
                (0..32).map(|i| (i as i16) * 100).collect(),
            ),
            ("silence", vec![0i16; 8192]),
            (
                "small_buffer_sub_block",
                (0..100).map(|i| (i as i16).wrapping_mul(71)).collect(),
            ),
            (
                "exact_block_size",
                (0..4096).map(|i| (i as i16).wrapping_mul(17)).collect(),
            ),
            (
                "block_size_plus_one",
                (0..4097).map(|i| (i as i16).wrapping_mul(19)).collect(),
            ),
            (
                "block_size_plus_31",
                (0..4096 + 31)
                    .map(|i| (i as i16).wrapping_mul(23))
                    .collect(),
            ),
            (
                "multi_block_sine_wave",
                (0..16000)
                    .map(|i| ((i as f32 * 0.05).sin() * 20000.0) as i16)
                    .collect(),
            ),
            (
                "extreme_values",
                [
                    i16::MIN,
                    i16::MIN + 1,
                    -1000,
                    -1,
                    0,
                    1,
                    1000,
                    i16::MAX - 1,
                    i16::MAX,
                    -32768,
                    32767,
                    -16384,
                    16384,
                    -8192,
                    8192,
                    0,
                    -1,
                    1,
                ]
                .repeat(2),
            ),
        ];

        for (name, samples) in test_cases {
            let buf = AudioBuffer::new(16000, 1, samples.clone());
            let flac_bytes = buf
                .to_flac_bytes()
                .unwrap_or_else(|e| panic!("Failed to encode FLAC for case '{name}': {e}"));

            // Verify with claxon
            let cursor = Cursor::new(&flac_bytes);
            let mut reader = claxon::FlacReader::new(cursor)
                .unwrap_or_else(|e| panic!("claxon failed to parse FLAC for case '{name}': {e}"));

            assert_eq!(
                reader.streaminfo().sample_rate,
                16000,
                "Sample rate mismatch for '{name}'"
            );
            assert_eq!(
                reader.streaminfo().channels,
                1,
                "Channel count mismatch for '{name}'"
            );
            assert_eq!(
                reader.streaminfo().bits_per_sample,
                16,
                "Bit depth mismatch for '{name}'"
            );

            let decoded: Vec<i16> = reader
                .samples()
                .map(|s| s.expect("valid decoded sample") as i16)
                .collect();

            assert_eq!(
                decoded.len(),
                samples.len(),
                "Decoded length mismatch for '{name}'"
            );
            assert_eq!(
                decoded, samples,
                "Decoded audio not bit-for-bit identical for '{name}'"
            );
        }
    }

    #[test]
    fn test_to_flac_bytes_speech_fixture_compression_and_fidelity() {
        let fixture_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("sample_16k_mono.wav");

        let buf = AudioBuffer::from_wav_file(&fixture_path).expect("Failed to load WAV fixture");
        let wav_bytes = buf.to_wav_bytes().expect("WAV encode");
        let flac_bytes = buf.to_flac_bytes().expect("FLAC encode");

        // 1. Bit-for-bit fidelity check
        let cursor = Cursor::new(&flac_bytes);
        let mut reader = claxon::FlacReader::new(cursor).expect("claxon parse FLAC");
        let decoded: Vec<i16> = reader
            .samples()
            .map(|s| s.expect("sample") as i16)
            .collect();
        assert_eq!(
            decoded, buf.samples,
            "Decoded FLAC must match source PCM bit-for-bit"
        );

        // 2. Compression ratio check: must achieve at least 40% reduction (FLAC size <= 60% of WAV)
        let wav_len = wav_bytes.len() as f64;
        let flac_len = flac_bytes.len() as f64;
        let reduction = (wav_len - flac_len) / wav_len;

        assert!(
            reduction >= 0.40,
            "FLAC reduction was {:.1}%, expected at least 40% (WAV: {} bytes, FLAC: {} bytes)",
            reduction * 100.0,
            wav_len,
            flac_len
        );
    }

    #[test]
    fn test_to_flac_bytes_30s_speech_compression_ratio_and_size() {
        let fixture_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("sample_16k_mono.wav");

        let seed_buf =
            AudioBuffer::from_wav_file(&fixture_path).expect("Failed to load WAV fixture");
        assert!(!seed_buf.is_empty(), "Fixture must contain audio samples");

        // Construct 30-second speech audio buffer (30 * 16,000 = 480,000 samples)
        const TARGET_SAMPLES: usize = 30 * 16000;
        let samples_30s: Vec<i16> = seed_buf
            .samples
            .iter()
            .cloned()
            .cycle()
            .take(TARGET_SAMPLES)
            .collect();
        assert_eq!(samples_30s.len(), TARGET_SAMPLES);

        let buf_30s = AudioBuffer::new(16000, 1, samples_30s);
        assert_eq!(buf_30s.duration_seconds(), 30.0);

        let wav_bytes = buf_30s.to_wav_bytes().expect("WAV encode 30s");
        let flac_bytes = buf_30s.to_flac_bytes().expect("FLAC encode 30s");

        // 1. Bit-for-bit fidelity roundtrip check on 30s audio
        let cursor = Cursor::new(&flac_bytes);
        let mut reader = claxon::FlacReader::new(cursor).expect("claxon parse FLAC 30s");
        let decoded: Vec<i16> = reader
            .samples()
            .map(|s| s.expect("sample") as i16)
            .collect();
        assert_eq!(
            decoded, buf_30s.samples,
            "Decoded 30s FLAC must match source PCM bit-for-bit"
        );

        // 2. Compressed size check: 150KB - 250KB per spec
        let flac_len = flac_bytes.len();
        let flac_kb = flac_len / 1024;
        assert!(
            (150..=250).contains(&flac_kb),
            "Expected 30s FLAC size in 150KB - 250KB range, got {flac_kb} KB ({flac_len} bytes)"
        );

        // 3. Compression reduction check: reduces uncompressed PCM WAV by at least 50%
        let wav_len = wav_bytes.len() as f64;
        let reduction = (wav_len - flac_len as f64) / wav_len;
        assert!(
            reduction >= 0.50,
            "Expected payload reduction of at least 50%, got {:.1}% (WAV: {} bytes, FLAC: {} bytes)",
            reduction * 100.0,
            wav_len,
            flac_len
        );
    }

    #[test]
    fn test_from_flac_bytes_and_file_roundtrip() {
        let samples: Vec<i16> = (0..16000)
            .map(|i| ((i as f32 * 0.1).sin() * 16000.0) as i16)
            .collect();
        let original = AudioBuffer::new(16000, 1, samples);

        let flac_bytes = original.to_flac_bytes().expect("encode flac");
        let decoded = AudioBuffer::from_flac_bytes(&flac_bytes).expect("decode flac bytes");
        assert_eq!(decoded.sample_rate, original.sample_rate);
        assert_eq!(decoded.channels, original.channels);
        assert_eq!(decoded.samples, original.samples);

        // Test save_flac_file and from_flac_file / from_file
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let flac_path = temp_dir.path().join("test.flac");
        let wav_path = temp_dir.path().join("test.wav");

        original.save_flac_file(&flac_path).expect("save flac file");
        original.save_wav_file(&wav_path).expect("save wav file");

        let loaded_flac = AudioBuffer::from_flac_file(&flac_path).expect("load flac file");
        assert_eq!(loaded_flac, original);

        let loaded_generic_flac = AudioBuffer::from_file(&flac_path).expect("generic load flac");
        assert_eq!(loaded_generic_flac, original);

        let loaded_generic_wav = AudioBuffer::from_file(&wav_path).expect("generic load wav");
        assert_eq!(loaded_generic_wav, original);
    }

    #[test]
    fn test_to_opus_bytes_and_save_file() {
        let samples: Vec<i16> = (0..16000)
            .map(|i| ((i as f32 * 0.1).sin() * 16000.0) as i16)
            .collect();
        let buf = AudioBuffer::new(16000, 1, samples);

        let opus_bytes = buf.to_opus_bytes().expect("encode opus");
        assert_eq!(&opus_bytes[..4], b"OggS");

        let temp_dir = tempfile::tempdir().expect("tempdir");
        let opus_path = temp_dir.path().join("test.opus");
        buf.save_opus_file(&opus_path).expect("save opus file");
        let read_bytes = std::fs::read(&opus_path).expect("read file");
        assert_eq!(read_bytes, opus_bytes);
    }
}
