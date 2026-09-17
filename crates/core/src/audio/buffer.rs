use std::io::Cursor;
use std::path::Path;

use hound::{WavReader, WavSpec, WavWriter};

use super::resample::{downmix_to_mono, resample_mono_pcm};
use crate::error::AudioError;

pub const STANDARD_SAMPLE_RATE: u32 = 16000;
pub const STANDARD_CHANNELS: u16 = 1;
pub const STANDARD_BITS_PER_SAMPLE: u16 = 16;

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
}
