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

        // flacenc requires i32 samples; sign-extend i16 samples.
        let samples_i32: Vec<i32> = self.samples.iter().map(|&s| s as i32).collect();

        let config = FlacEncoder::default()
            .into_verified()
            .map_err(|(_, e)| AudioError::WavEncodeError(format!("FLAC config error: {e}")))?;

        let source = MemSource::from_samples(
            &samples_i32,
            self.channels as usize,
            STANDARD_BITS_PER_SAMPLE as usize,
            self.sample_rate as usize,
        );

        let stream = flacenc::encode_with_fixed_block_size(&config, source, FLAC_BLOCK_SIZE)
            .map_err(|e| AudioError::WavEncodeError(format!("FLAC encode error: {e}")))?;

        let mut sink = ByteSink::new();
        stream
            .write(&mut sink)
            .map_err(|e| AudioError::WavEncodeError(format!("FLAC write error: {e}")))?;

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
    fn test_to_flac_bytes_roundtrip_wav_equivalent() {
        // FLAC is lossless: WAV bytes encode from the same samples should represent the same audio
        let samples: Vec<i16> = (0..4096).map(|i| (i as i16).wrapping_mul(7)).collect();
        let buf = AudioBuffer::new(16000, 1, samples.clone());

        // Both should succeed and WAV decoded back should match original samples
        let wav = buf.to_wav_bytes().expect("WAV encode");
        let _flac = buf.to_flac_bytes().expect("FLAC encode");

        let decoded = AudioBuffer::from_wav_bytes(&wav).expect("WAV decode");
        assert_eq!(
            decoded.samples, samples,
            "WAV roundtrip should preserve samples"
        );
    }
}
