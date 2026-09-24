use opus_pure::{Application, OggOpusWriter, OpusEncoder, OpusHead, MAX_PACKET_BYTES};

use super::buffer::AudioBuffer;
use crate::error::AudioError;

pub type Encoder = OpusEncoder;

pub const OPUS_SAMPLE_RATE: i32 = 16_000;
pub const OPUS_CHANNELS: usize = 1;
pub const OPUS_FRAME_SIZE: usize = 320; // 20ms at 16kHz
pub const OPUS_BITRATE_BPS: i32 = 24_000;
pub const OPUS_GRANULE_SCALE: u32 = 3; // 48_000 / 16_000

/// Encodes an `AudioBuffer` into an Ogg Opus byte stream at 16kHz mono and 24 kbps.
///
/// Steps:
/// 1. Normalizes the audio to 16kHz mono PCM.
/// 2. Initializes `opus_pure::Encoder` in VoIP application mode at 24,000 bps.
/// 3. Wraps packets in an Ogg container using `opus_pure::OggOpusWriter`.
/// 4. Codes audio in 20ms (320-sample) frames. If the final frame is partial,
///    it pads with silence and stamps the duration with `samples_48k = last_samples * 3`
///    per RFC 7845 granule clock specifications.
pub fn encode_to_opus(audio: &AudioBuffer) -> Result<Vec<u8>, AudioError> {
    if audio.is_empty() {
        return Err(AudioError::EmptyBuffer);
    }

    let normalized = audio.to_16k_mono();
    if normalized.is_empty() {
        return Err(AudioError::EmptyBuffer);
    }

    let mut encoder = Encoder::new(OPUS_SAMPLE_RATE, OPUS_CHANNELS, Application::Voip)
        .map_err(|e| AudioError::OpusEncodeError(e.to_string()))?;
    encoder.bitrate_bps = OPUS_BITRATE_BPS;

    let head = OpusHead::for_encoder(&encoder, OPUS_SAMPLE_RATE as u32);
    let mut writer = OggOpusWriter::new(Vec::new(), head)
        .map_err(|e| AudioError::OpusEncodeError(e.to_string()))?;

    let mut packet_buf = vec![0u8; MAX_PACKET_BYTES];
    let mut remaining = &normalized.samples[..];

    while !remaining.is_empty() {
        if remaining.len() >= OPUS_FRAME_SIZE {
            let chunk = &remaining[..OPUS_FRAME_SIZE];
            remaining = &remaining[OPUS_FRAME_SIZE..];
            let n = encoder
                .encode_s16(chunk, OPUS_FRAME_SIZE, &mut packet_buf)
                .map_err(|e| AudioError::OpusEncodeError(e.to_string()))?;
            writer
                .write_packet(&packet_buf[..n])
                .map_err(|e| AudioError::OpusEncodeError(e.to_string()))?;
        } else {
            // Pad the final partial frame with zeros up to OPUS_FRAME_SIZE
            let mut padded = [0i16; OPUS_FRAME_SIZE];
            padded[..remaining.len()].copy_from_slice(remaining);
            let n = encoder
                .encode_s16(&padded, OPUS_FRAME_SIZE, &mut packet_buf)
                .map_err(|e| AudioError::OpusEncodeError(e.to_string()))?;
            // Map remaining 16kHz samples to 48kHz granule clock per RFC 7845: samples_48k = last_samples * 3
            let last_samples = remaining.len() as u32;
            let samples_48k = last_samples * OPUS_GRANULE_SCALE;
            writer
                .write_packet_with_duration(&packet_buf[..n], samples_48k)
                .map_err(|e| AudioError::OpusEncodeError(e.to_string()))?;
            break;
        }
    }

    writer
        .finish()
        .map_err(|e| AudioError::OpusEncodeError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use opus_pure::{OggOpusReader, OpusDecoder, MAX_PACKET_SAMPLES};
    use std::io::Cursor;

    #[test]
    fn test_to_opus_bytes_empty_returns_error() {
        let buf = AudioBuffer::empty();
        assert!(matches!(buf.to_opus_bytes(), Err(AudioError::EmptyBuffer)));
    }

    #[test]
    fn test_to_opus_bytes_produces_valid_ogg_opus() {
        // 1 second of 16kHz mono audio (16,000 samples)
        let samples: Vec<i16> = (0..16_000)
            .map(|i| ((i as f32 * 0.1).sin() * 16_000.0) as i16)
            .collect();
        let buf = AudioBuffer::new(16_000, 1, samples);

        let opus_bytes = buf.to_opus_bytes().expect("Opus encoding should succeed");
        assert!(opus_bytes.len() > 4);
        assert_eq!(&opus_bytes[..4], b"OggS");

        // Verify with OggOpusReader
        let mut reader = OggOpusReader::new(Cursor::new(&opus_bytes)).expect("parse Ogg Opus");
        let head = reader.head().clone();
        assert_eq!(head.channel_count, 1);
        assert_eq!(head.input_sample_rate, 16_000);

        let mut decoder = OpusDecoder::new(16_000, 1).expect("create OpusDecoder");
        let mut total_decoded = 0;
        let mut out = vec![0i16; MAX_PACKET_SAMPLES];
        for packet in reader.packets() {
            let p = packet.expect("valid packet");
            let n = decoder
                .decode_s16(&p.data, OPUS_FRAME_SIZE, &mut out)
                .expect("decode packet");
            total_decoded += n;
        }
        assert_eq!(total_decoded, 16_000);
    }

    #[test]
    fn test_to_opus_bytes_with_partial_trailing_frame() {
        // 500 samples: 1 full frame (320) + 1 partial frame (180)
        let samples: Vec<i16> = (0..500)
            .map(|i| ((i as f32 * 0.05).sin() * 10_000.0) as i16)
            .collect();
        let buf = AudioBuffer::new(16_000, 1, samples);

        let opus_bytes = buf.to_opus_bytes().expect("Opus encode partial frame");
        assert_eq!(&opus_bytes[..4], b"OggS");

        let mut reader = OggOpusReader::new(Cursor::new(&opus_bytes)).expect("parse Ogg Opus");
        let mut count = 0;
        for packet in reader.packets() {
            let _ = packet.expect("packet");
            count += 1;
        }
        // 500 samples / 320 = 2 packets
        assert_eq!(count, 2);
    }

    #[test]
    fn test_to_opus_bytes_compresses_much_better_than_wav_and_flac() {
        // 5 seconds of audio at 16kHz (80,000 samples)
        let samples: Vec<i16> = (0..80_000)
            .map(|i| ((i as f32 * 0.08).sin() * 12_000.0) as i16)
            .collect();
        let buf = AudioBuffer::new(16_000, 1, samples);

        let wav = buf.to_wav_bytes().expect("wav");
        let flac = buf.to_flac_bytes().expect("flac");
        let opus = buf.to_opus_bytes().expect("opus");

        // Opus (24kbps = 3KB/s) for 5s is ~16KB vs WAV 160KB (>9x smaller)
        assert!(
            opus.len() < flac.len(),
            "Opus ({} bytes) must be smaller than FLAC ({} bytes)",
            opus.len(),
            flac.len()
        );
        assert!(
            opus.len() < wav.len() / 5,
            "Opus ({} bytes) must be at least 5x smaller than WAV ({} bytes)",
            opus.len(),
            wav.len()
        );
    }

    #[test]
    fn test_to_opus_bytes_speech_fixture_size_and_compression() {
        let fixture_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("sample_16k_mono.wav");
        let buf = AudioBuffer::from_wav_file(&fixture_path).expect("load fixture");
        let wav = buf.to_wav_bytes().expect("wav");
        let flac = buf.to_flac_bytes().expect("flac");
        let opus = buf.to_opus_bytes().expect("opus");

        assert_eq!(&opus[..4], b"OggS");
        assert!(
            opus.len() < flac.len() * 3 / 4,
            "On real speech, Opus ({} bytes) must be significantly smaller than FLAC ({} bytes)",
            opus.len(),
            flac.len()
        );
        assert!(
            opus.len() < wav.len() / 5,
            "On real speech, Opus ({} bytes) must be at least 5x smaller than WAV ({} bytes)",
            opus.len(),
            wav.len()
        );

        // Verify all packets in fixture decode successfully
        let mut reader = OggOpusReader::new(Cursor::new(&opus)).expect("parse Ogg Opus fixture");
        let mut decoder = OpusDecoder::new(16_000, 1).expect("create OpusDecoder");
        let mut out = vec![0i16; MAX_PACKET_SAMPLES];
        let mut total_decoded = 0;
        for packet in reader.packets() {
            let p = packet.expect("valid packet");
            let n = decoder
                .decode_s16(&p.data, OPUS_FRAME_SIZE, &mut out)
                .expect("decode packet");
            total_decoded += n;
        }
        assert!(total_decoded >= buf.samples.len());
    }

    #[test]
    fn test_to_opus_bytes_f32_decoder_roundtrip_with_trim() {
        use opus_pure::Trim;

        // 1.0 second of 440Hz sine wave (16,000 samples)
        let samples: Vec<i16> = (0..16_000)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.8 * 32767.0) as i16
            })
            .collect();
        let buf = AudioBuffer::new(16_000, 1, samples);

        let opus_bytes = buf.to_opus_bytes().expect("Opus encode should succeed");
        assert_eq!(&opus_bytes[..4], b"OggS");

        let mut reader = OggOpusReader::new(Cursor::new(&opus_bytes)).expect("parse Ogg Opus");
        let decoded_head = reader.head().clone();
        assert_eq!(decoded_head.channel_count, 1);
        assert_eq!(decoded_head.input_sample_rate, 16_000);

        let mut decoder = decoded_head.decoder(16_000).expect("create float decoder");
        let mut trim = Trim::new(&decoded_head, 16_000, 1).expect("create trim");
        let mut frame_buf = vec![0.0f32; MAX_PACKET_SAMPLES];
        let mut decoded_audio = Vec::new();

        for packet in reader.packets() {
            let p = packet.expect("valid packet");
            let n = decoder
                .decode(&p.data, MAX_PACKET_SAMPLES, &mut frame_buf)
                .expect("decode packet");
            decoded_audio.extend_from_slice(trim.keep(&p, &frame_buf[..n]));
        }

        assert!(
            decoded_audio.len() > 15_000,
            "Decoded sample count {} too low",
            decoded_audio.len()
        );
    }

    #[test]
    fn test_to_opus_bytes_normalizes_stereo_and_resamples() {
        // 48kHz stereo, 0.5s = 24,000 stereo frames = 48,000 samples
        let samples = vec![1000i16; 48_000];
        let buf = AudioBuffer::new(48_000, 2, samples);

        let opus_bytes = buf.to_opus_bytes().expect("Opus encode 48k stereo");
        assert_eq!(&opus_bytes[..4], b"OggS");

        let reader = OggOpusReader::new(Cursor::new(&opus_bytes)).expect("parse Ogg Opus");
        let head = reader.head();
        assert_eq!(head.channel_count, 1);
        assert_eq!(head.input_sample_rate, 16_000);
    }
}
