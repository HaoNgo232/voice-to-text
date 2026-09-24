use std::f32::consts::PI;
use std::io::Cursor;

use hound::WavReader;
use opus_pure::{
    Application, OggOpusReader, OggOpusWriter, OpusDecoder, OpusEncoder, OpusHead, Trim,
    MAX_PACKET_BYTES, MAX_PACKET_SAMPLES,
};

#[test]
fn test_opus_pure_16k_mono_encode_f32_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let rate: i32 = 16_000;
    let channels: usize = 1;
    let frame_samples: usize = 320; // 20 ms frame at 16 kHz

    // Generate 1.0 second of 440Hz sine wave f32 audio (16,000 samples)
    let total_samples = rate as usize;
    let mut pcm: Vec<f32> = Vec::with_capacity(total_samples);
    for i in 0..total_samples {
        let t = i as f32 / rate as f32;
        let sample = (2.0 * PI * 440.0 * t).sin() * 0.8;
        pcm.push(sample);
    }

    // 1. Initialize encoder
    let mut encoder = OpusEncoder::new(rate, channels, Application::Voip)?;
    encoder.bitrate_bps = 24_000; // 24 kbps speech mode

    // 2. Initialize Ogg container writer
    let head = OpusHead::for_encoder(&encoder, rate as u32);
    let mut ogg_output = Vec::new();
    let mut writer = OggOpusWriter::new(&mut ogg_output, head.clone())?;

    // 3. Encode chunk by chunk (20ms frames)
    let mut packet_buf = vec![0u8; MAX_PACKET_BYTES];
    let mut total_packets = 0;
    for chunk in pcm.chunks_exact(frame_samples * channels) {
        let packet_size = encoder.encode(chunk, frame_samples, &mut packet_buf)?;
        writer.write_packet(&packet_buf[..packet_size])?;
        total_packets += 1;
    }
    writer.finish()?;

    println!("Total packets encoded: {total_packets}");
    println!("Total Ogg Opus bytes: {}", ogg_output.len());
    println!("Raw PCM bytes: {}", total_samples * 2);
    println!(
        "Compression ratio: {:.2}x",
        (total_samples * 2) as f64 / ogg_output.len() as f64
    );

    // Verify Ogg header magic "OggS"
    assert!(ogg_output.len() > 4);
    assert_eq!(&ogg_output[..4], b"OggS");

    // 4. Verify decoding back with OggOpusReader
    let mut reader = OggOpusReader::new(Cursor::new(&ogg_output))?;
    let decoded_head = reader.head().clone();
    assert_eq!(decoded_head.channel_count, 1);
    assert_eq!(decoded_head.input_sample_rate, 16_000);

    let mut decoder = decoded_head.decoder(16_000)?;
    let mut trim = Trim::new(&decoded_head, 16_000, 1)?;

    let mut frame_buf = vec![0.0f32; MAX_PACKET_SAMPLES * channels];
    let mut decoded_audio = Vec::new();

    for packet in reader.packets() {
        let packet = packet?;
        let n = decoder.decode(&packet.data, MAX_PACKET_SAMPLES, &mut frame_buf)?;
        decoded_audio.extend_from_slice(trim.keep(&packet, &frame_buf[..n * channels]));
    }

    println!("Decoded samples count: {}", decoded_audio.len());
    // Should decode close to the original 1 second of audio
    assert!(
        decoded_audio.len() > 15_000,
        "Decoded sample count {} too low",
        decoded_audio.len()
    );

    Ok(())
}

#[test]
fn test_opus_pure_16k_mono_encode_i16_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let rate: i32 = 16_000;
    let channels: usize = 1;
    let frame_samples: usize = 320; // 20 ms frame at 16 kHz

    // 1 second of i16 audio (16,000 samples)
    let total_samples = rate as usize;
    let mut pcm: Vec<i16> = Vec::with_capacity(total_samples);
    for i in 0..total_samples {
        let t = i as f32 / rate as f32;
        let sample = ((2.0 * PI * 440.0 * t).sin() * 0.8 * 32767.0) as i16;
        pcm.push(sample);
    }

    let mut encoder = OpusEncoder::new(rate, channels, Application::Voip)?;
    encoder.bitrate_bps = 24_000;

    let head = OpusHead::for_encoder(&encoder, rate as u32);
    let mut ogg_output = Vec::new();
    let mut writer = OggOpusWriter::new(&mut ogg_output, head.clone())?;

    let mut packet_buf = vec![0u8; MAX_PACKET_BYTES];
    for chunk in pcm.chunks_exact(frame_samples * channels) {
        let n = encoder.encode_s16(chunk, frame_samples, &mut packet_buf)?;
        writer.write_packet(&packet_buf[..n])?;
    }
    writer.finish()?;

    assert_eq!(&ogg_output[..4], b"OggS");

    // Decode with OpusDecoder
    let mut decoder = OpusDecoder::new(rate, channels)?;
    let mut reader = OggOpusReader::new(Cursor::new(&ogg_output))?;

    let mut total_decoded_samples = 0;
    let mut out_samples = vec![0i16; MAX_PACKET_SAMPLES * channels];
    for packet in reader.packets() {
        let packet = packet?;
        let samples = decoder.decode_s16(&packet.data, frame_samples, &mut out_samples)?;
        assert_eq!(samples, frame_samples);
        total_decoded_samples += samples;
    }

    assert_eq!(total_decoded_samples, total_samples);
    Ok(())
}

#[test]
fn test_opus_pure_encode_wav_fixture() -> Result<(), Box<dyn std::error::Error>> {
    let fixture_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/sample_16k_mono.wav"
    );

    let mut reader = WavReader::open(fixture_path)?;
    let spec = reader.spec();
    assert_eq!(spec.sample_rate, 16_000);
    assert_eq!(spec.channels, 1);
    assert_eq!(spec.bits_per_sample, 16);

    let raw_wav_bytes = std::fs::read(fixture_path)?;
    let pcm_samples: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
    let raw_pcm_bytes = pcm_samples.len() * 2;

    let rate: i32 = 16_000;
    let channels: usize = 1;
    let frame_samples: usize = 320; // 20ms

    let mut encoder = OpusEncoder::new(rate, channels, Application::Voip)?;
    encoder.bitrate_bps = 24_000;

    let head = OpusHead::for_encoder(&encoder, rate as u32);
    let mut ogg_output = Vec::new();
    let mut writer = OggOpusWriter::new(&mut ogg_output, head)?;

    let mut packet_buf = vec![0u8; MAX_PACKET_BYTES];
    let mut remaining = &pcm_samples[..];

    while !remaining.is_empty() {
        if remaining.len() >= frame_samples {
            let chunk = &remaining[..frame_samples];
            remaining = &remaining[frame_samples..];
            let n = encoder.encode_s16(chunk, frame_samples, &mut packet_buf)?;
            writer.write_packet(&packet_buf[..n])?;
        } else {
            // Pad last frame with zeros
            let mut padded = vec![0i16; frame_samples];
            padded[..remaining.len()].copy_from_slice(remaining);
            let n = encoder.encode_s16(&padded, frame_samples, &mut packet_buf)?;
            // Write with exact remaining duration mapped to 48kHz clock
            let samples_48k = (remaining.len() * 48_000 / 16_000) as u32;
            writer.write_packet_with_duration(&packet_buf[..n], samples_48k)?;
            break;
        }
    }
    writer.finish()?;

    println!("--- Real WAV Fixture Results ---");
    println!("Raw WAV container size: {} bytes", raw_wav_bytes.len());
    println!("Raw PCM payload size:   {} bytes", raw_pcm_bytes);
    println!("Encoded Ogg Opus size:  {} bytes", ogg_output.len());
    println!(
        "Compression ratio vs PCM: {:.2}x ({:.1}% space saving)",
        raw_pcm_bytes as f64 / ogg_output.len() as f64,
        (1.0 - (ogg_output.len() as f64 / raw_pcm_bytes as f64)) * 100.0
    );
    println!(
        "Compression ratio vs WAV: {:.2}x ({:.1}% space saving)",
        raw_wav_bytes.len() as f64 / ogg_output.len() as f64,
        (1.0 - (ogg_output.len() as f64 / raw_wav_bytes.len() as f64)) * 100.0
    );

    assert_eq!(&ogg_output[..4], b"OggS");
    assert!(ogg_output.len() < raw_wav_bytes.len() / 5);

    Ok(())
}
