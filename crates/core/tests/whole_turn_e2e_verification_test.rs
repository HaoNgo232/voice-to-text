use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use claxon::FlacReader;
use voice_to_text_core::audio::{AudioBuffer, DynamicAudioSource, WavFileAudioSource};
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::injector::InMemoryRecordingInjector;
use voice_to_text_core::recognizer::{FakeSpeechRecognizer, GroqConfig, GroqWhisperAdapter};

/// Resolves path to the standard speech fixture.
fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("sample_16k_mono.wav")
}

/// Loads the standard real speech WAV audio fixture.
fn load_speech_fixture() -> AudioBuffer {
    let path = fixture_path();
    assert!(
        path.exists(),
        "Speech fixture not found at {}",
        path.display()
    );
    let buf = AudioBuffer::from_wav_file(&path).expect("Failed to read WAV speech fixture");
    assert_eq!(buf.sample_rate, 16000, "Fixture must be 16kHz");
    assert_eq!(buf.channels, 1, "Fixture must be mono");
    assert!(!buf.is_empty(), "Fixture must contain audio samples");
    buf
}

/// Spawns an in-process, hermetic HTTP mock server mimicking the Groq Whisper API endpoint.
///
/// Returns the mock endpoint URL and a join handle yielding `(headers_string, raw_request_bytes)`.
async fn spawn_mock_groq_server(
    status_code: u16,
    status_text: &str,
    response_body: &str,
) -> (String, tokio::task::JoinHandle<(String, Vec<u8>)>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral port");
    let addr = listener.local_addr().expect("local address");
    let endpoint = format!("http://{addr}/v1/audio/transcriptions");

    let response_owned = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status_code,
        status_text,
        response_body.len(),
        response_body
    );

    let handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.expect("accept connection");
        let mut data = Vec::new();
        let mut buf = [0u8; 8192];
        let mut header_len = None;
        let mut content_length = None;

        loop {
            let n = socket.read(&mut buf).await.expect("read socket");
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);

            if header_len.is_none() {
                if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h_len = pos + 4;
                    header_len = Some(h_len);
                    let headers_str = String::from_utf8_lossy(&data[..h_len]);
                    for line in headers_str.lines() {
                        let lower = line.to_ascii_lowercase();
                        if lower.starts_with("content-length:") {
                            let len_str = line["content-length:".len()..].trim();
                            if let Ok(cl) = len_str.parse::<usize>() {
                                content_length = Some(cl);
                            }
                        }
                    }
                }
            }

            if let (Some(h_len), Some(cl)) = (header_len, content_length) {
                if data.len() >= h_len + cl {
                    break;
                }
            }
        }

        socket
            .write_all(response_owned.as_bytes())
            .await
            .expect("write mock response");
        socket.flush().await.expect("flush mock response");

        let h_len = header_len.unwrap_or(data.len());
        let headers_str = String::from_utf8_lossy(&data[..h_len]).to_string();
        (headers_str, data)
    });

    (endpoint, handle)
}

/// Extracts raw bytes of a file part named `audio.ogg`, `audio.flac`, or `audio.wav` from raw multipart HTTP body.
fn extract_multipart_file_bytes(raw_http: &[u8]) -> Option<Vec<u8>> {
    let header_end = raw_http.windows(4).position(|w| w == b"\r\n\r\n")?;
    let body = &raw_http[header_end + 4..];

    // Find the file part header
    let ogg_header_marker = b"filename=\"audio.ogg\"";
    let flac_header_marker = b"filename=\"audio.flac\"";
    let wav_header_marker = b"filename=\"audio.wav\"";

    let part_idx = body
        .windows(ogg_header_marker.len())
        .position(|w| w == ogg_header_marker)
        .or_else(|| {
            body.windows(flac_header_marker.len())
                .position(|w| w == flac_header_marker)
        })
        .or_else(|| {
            body.windows(wav_header_marker.len())
                .position(|w| w == wav_header_marker)
        })?;

    // Find end of headers for this part (\r\n\r\n)
    let part_data_start = body[part_idx..]
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|p| part_idx + p + 4)?;

    // Find closing boundary delimiter starting with "\r\n--"
    let part_data_end = body[part_data_start..]
        .windows(4)
        .position(|w| w == b"\r\n--")
        .map(|p| part_data_start + p)?;

    Some(body[part_data_start..part_data_end].to_vec())
}

#[tokio::test]
async fn test_whole_turn_e2e_pipeline_with_real_audio_fixture() {
    let temp_cache = tempdir().expect("create hermetic tempdir");
    let speech_buf = load_speech_fixture();

    let dynamic_source = DynamicAudioSource::new(16000, 1);
    let expected_transcript =
        "Xin chào, đây là bài kiểm tra Voice to Text toàn diện với Groq Whisper.";
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_transcript));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let mut engine = DictationEngine::with_cache_dir(
        Box::new(dynamic_source.clone()),
        recognizer.clone(),
        temp_cache.path(),
    )
    .expect("create dictation engine")
    .with_injector(injector.clone());

    // 1. Start whole-turn session
    engine.start_session().expect("start session");
    assert!(engine.is_recording());

    // 2. Stream real speech audio in realistic 100ms frames (1600 samples each)
    const FRAME_SIZE: usize = 1600;
    for chunk in speech_buf.samples.chunks(FRAME_SIZE) {
        dynamic_source.push_samples(chunk);
    }

    // 3. Stop session via trigger_release (guaranteed final drain and transcribe)
    let transcript = engine
        .trigger_release()
        .await
        .expect("trigger release transcribe");

    // 4. Validate transcript and engine state
    assert_eq!(transcript, expected_transcript);
    assert!(!engine.is_recording());

    // 5. Validate text injection received exact Vietnamese transcript
    assert_eq!(injector.count(), 1);
    assert_eq!(
        injector.last_injected().as_deref(),
        Some(expected_transcript)
    );

    // 6. Validate in-memory audio buffer exactly matches source fixture samples
    let last_audio = engine.last_audio().expect("last audio buffer");
    assert_eq!(last_audio.sample_rate, 16000);
    assert_eq!(last_audio.channels, 1);
    assert_eq!(
        last_audio.samples.len(),
        speech_buf.samples.len(),
        "Preserved samples must match source fixture exactly"
    );
    assert_eq!(last_audio.samples, speech_buf.samples);

    // 7. Validate 24-hour disk cache persistence
    let disk_path = engine
        .last_audio_path()
        .expect("last audio path must exist")
        .to_path_buf();
    assert!(disk_path.exists());
    let session_id = engine.last_session_id().expect("session ID");
    assert!(disk_path.to_str().unwrap().contains(session_id));

    // 8. Validate history entry recorded correctly
    let history = engine.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, session_id);
    assert_eq!(history[0].transcript_text, expected_transcript);
    assert_eq!(history[0].audio_file_path, Some(disk_path));
}

#[tokio::test]
async fn test_whole_turn_guaranteed_zero_trailing_truncation() {
    let temp_cache = tempdir().expect("create hermetic tempdir");
    let speech_buf = load_speech_fixture();

    let dynamic_source = DynamicAudioSource::new(16000, 1);
    let expected_transcript = "Câu nói đầy đủ không hề bị mất một mẫu âm thanh nào ở cuối.";
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_transcript));

    let mut engine = DictationEngine::with_cache_dir(
        Box::new(dynamic_source.clone()),
        recognizer.clone(),
        temp_cache.path(),
    )
    .expect("create dictation engine");

    engine.start_session().expect("start session");

    // Push initial speech samples from fixture
    dynamic_source.push_samples(&speech_buf.samples);

    // Immediately before stopping, push trailing in-flight speech samples
    // Representing words spoken right at the trigger release moment
    let trailing_samples: Vec<i16> = vec![
        1111, 2222, 3333, 4444, 5555, 6666, 7777, 8888, 9999, -1111, -2222, -3333, -4444, -5555,
        -6666, -7777, -8888, -9999, 12345, -12345,
    ];
    dynamic_source.push_samples(&trailing_samples);

    // Stop and transcribe (drains the queue)
    let transcript = engine
        .trigger_release()
        .await
        .expect("trigger release transcribe");
    assert_eq!(transcript, expected_transcript);

    // Total expected samples: speech_buf + trailing_samples
    let mut total_expected = speech_buf.samples.clone();
    total_expected.extend_from_slice(&trailing_samples);

    // Verify in-memory buffer
    let last_audio = engine.last_audio().expect("last audio");
    assert_eq!(
        last_audio.samples.len(),
        total_expected.len(),
        "Audio length must strictly equal sum of base and trailing samples"
    );
    assert_eq!(
        last_audio.samples, total_expected,
        "Audio samples must match exactly without dropping trailing frames"
    );

    // Verify persisted disk audio buffer also preserves 100% of trailing samples
    let disk_path = engine.last_audio_path().expect("audio path").to_path_buf();
    let loaded_from_disk = engine
        .storage()
        .load_audio(&disk_path)
        .expect("load audio from disk");
    assert_eq!(
        loaded_from_disk.samples.len(),
        total_expected.len(),
        "Disk audio buffer must contain 100% of samples"
    );
    assert_eq!(
        loaded_from_disk.samples, total_expected,
        "Disk audio samples must match bit-for-bit with zero trailing truncation"
    );
}

#[test]
fn test_whole_turn_flac_compression_ratio_and_bit_for_bit_fidelity() {
    let speech_buf = load_speech_fixture();

    // 1. Encode to WAV and FLAC
    let wav_bytes = speech_buf.to_wav_bytes().expect("encode WAV");
    let flac_bytes = speech_buf.to_flac_bytes().expect("encode FLAC");

    // 2. Assert FLAC header magic
    assert!(
        flac_bytes.len() > 4,
        "FLAC bytes must be non-empty and have header"
    );
    assert_eq!(
        &flac_bytes[..4],
        b"fLaC",
        "FLAC file must start with magic header fLaC"
    );

    // 3. Assert compression ratio: achieves 40% - 60%+ reduction over uncompressed WAV
    let wav_len = wav_bytes.len() as f64;
    let flac_len = flac_bytes.len() as f64;
    let reduction = (wav_len - flac_len) / wav_len;

    assert!(
        reduction >= 0.40,
        "Expected at least 40% FLAC compression reduction, got {:.2}% (WAV: {} bytes, FLAC: {} bytes)",
        reduction * 100.0,
        wav_len,
        flac_len
    );

    // 4. Assert bit-for-bit lossless fidelity on decode (no acoustic distortion, no clipping)
    let cursor = Cursor::new(&flac_bytes);
    let mut reader = FlacReader::new(cursor).expect("FlacReader parse FLAC");
    assert_eq!(reader.streaminfo().sample_rate, 16000);
    assert_eq!(reader.streaminfo().channels, 1);
    assert_eq!(reader.streaminfo().bits_per_sample, 16);

    let decoded_samples: Vec<i16> = reader
        .samples()
        .map(|s| s.expect("valid FLAC sample") as i16)
        .collect();

    assert_eq!(
        decoded_samples.len(),
        speech_buf.samples.len(),
        "Decoded sample count must match exactly"
    );
    assert_eq!(
        decoded_samples, speech_buf.samples,
        "Decoded FLAC audio must be bit-for-bit identical with no clipping or distortion"
    );

    // 5. Test extended 30-second speech turn per spec §Solution.2
    const TARGET_30S_SAMPLES: usize = 30 * 16000;
    let samples_30s: Vec<i16> = speech_buf
        .samples
        .iter()
        .cloned()
        .cycle()
        .take(TARGET_30S_SAMPLES)
        .collect();
    let buf_30s = AudioBuffer::new(16000, 1, samples_30s);
    assert_eq!(buf_30s.duration_seconds(), 30.0);

    let wav_30s = buf_30s.to_wav_bytes().expect("WAV encode 30s");
    let flac_30s = buf_30s.to_flac_bytes().expect("FLAC encode 30s");

    let reduction_30s = (wav_30s.len() as f64 - flac_30s.len() as f64) / wav_30s.len() as f64;
    assert!(
        reduction_30s >= 0.50,
        "30-second speech must achieve >= 50% compression reduction, got {:.2}%",
        reduction_30s * 100.0
    );

    let flac_kb = flac_30s.len() / 1024;
    assert!(
        (150..=250).contains(&flac_kb),
        "30-second speech FLAC payload must fit within 150-250 KB target per spec, got {flac_kb} KB"
    );

    // Decode 30s audio and verify bit-for-bit equality
    let cursor_30s = Cursor::new(&flac_30s);
    let mut reader_30s = FlacReader::new(cursor_30s).expect("FlacReader parse 30s FLAC");
    let decoded_30s: Vec<i16> = reader_30s
        .samples()
        .map(|s| s.expect("sample") as i16)
        .collect();
    assert_eq!(decoded_30s, buf_30s.samples);
}

#[tokio::test]
async fn test_whole_turn_zero_respeaking_resilience_and_disk_recovery() {
    let temp_cache = tempdir().expect("create hermetic tempdir");
    let speech_buf = load_speech_fixture();

    let dynamic_source = DynamicAudioSource::new(16000, 1);
    let failing_recognizer = Arc::new(FakeSpeechRecognizer::with_error(
        "HTTP 504 Gateway Timeout: Groq API upload failed",
    ));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let mut engine = DictationEngine::with_cache_dir(
        Box::new(dynamic_source.clone()),
        failing_recognizer.clone(),
        temp_cache.path(),
    )
    .expect("create dictation engine")
    .with_injector(injector.clone());

    // 1. Record speech turn
    engine.start_session().expect("start session");
    dynamic_source.push_samples(&speech_buf.samples);

    // 2. Stop and transcribe fails due to network outage
    let fail_result = engine.trigger_release().await;
    assert!(
        fail_result.is_err(),
        "Expected transcription failure on 504 Gateway Timeout"
    );

    // 3. Verify audio buffer is preserved on disk despite recognition failure
    let disk_path = engine
        .last_audio_path()
        .expect("Audio buffer path must be retained on disk")
        .to_path_buf();
    assert!(disk_path.exists());

    let loaded_audio = engine
        .storage()
        .load_audio(&disk_path)
        .expect("load audio from disk");
    assert_eq!(loaded_audio.samples.len(), speech_buf.samples.len());
    assert_eq!(loaded_audio.samples, speech_buf.samples);

    // 4. Network recovery: recognizer succeeds on retry
    let recovered_text = "Nội dung nhận diện thành công sau khi kết nối mạng phục hồi.";
    failing_recognizer.set_canned_text(recovered_text);

    let retried = engine
        .retry_last()
        .await
        .expect("retry_last must succeed without re-speaking");
    assert_eq!(retried, recovered_text);
    assert_eq!(injector.last_injected().as_deref(), Some(recovered_text));

    // 5. App restart / crash recovery test: instantiate brand new engine instance
    drop(engine);

    let new_source = DynamicAudioSource::new(16000, 1);
    let cold_start_recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(
        "Khôi phục thành công từ bộ nhớ đệm đĩa sau khi khởi động lại ứng dụng.",
    ));
    let cold_start_injector = Arc::new(InMemoryRecordingInjector::new());

    let mut cold_engine = DictationEngine::with_cache_dir(
        Box::new(new_source),
        cold_start_recognizer,
        temp_cache.path(),
    )
    .expect("create cold engine")
    .with_injector(cold_start_injector.clone());

    // Verify initially in-memory state is empty
    assert!(cold_engine.last_audio().is_none());

    // Recover previous audio from 24h rolling disk cache with zero re-speaking!
    let cold_retried = cold_engine
        .retry_last()
        .await
        .expect("cold start retry must recover from disk");
    assert_eq!(
        cold_retried,
        "Khôi phục thành công từ bộ nhớ đệm đĩa sau khi khởi động lại ứng dụng."
    );
    assert_eq!(
        cold_start_injector.last_injected().as_deref(),
        Some("Khôi phục thành công từ bộ nhớ đệm đĩa sau khi khởi động lại ứng dụng.")
    );

    // Audio buffer in memory now matches the disk audio exactly
    let recovered_audio = cold_engine.last_audio().expect("recovered audio buffer");
    assert_eq!(recovered_audio.samples, speech_buf.samples);
}

#[tokio::test]
async fn test_whole_turn_hermetic_groq_http_mock_server_ogg_opus_upload() {
    let temp_cache = tempdir().expect("create hermetic tempdir");
    let speech_buf = load_speech_fixture();

    let expected_transcript =
        "Văn bản tiếng Việt trích xuất thành công từ tệp Ogg Opus nén gửi lên Groq Whisper Cloud.";
    let response_body = serde_json::json!({
        "text": expected_transcript
    })
    .to_string();

    // 1. Spawn hermetic HTTP/1.1 mock server
    let (mock_endpoint, server_handle) = spawn_mock_groq_server(200, "OK", &response_body).await;

    // 2. Configure GroqWhisperAdapter pointing to mock endpoint
    let groq_config = GroqConfig::new("test_gsk_secure_token_12345")
        .with_endpoint(mock_endpoint)
        .with_model("whisper-large-v3-turbo")
        .with_language("vi")
        .with_temperature(0.0)
        .with_prompt("Kiểm thử âm thanh tiếng Việt");

    let groq_adapter = Arc::new(GroqWhisperAdapter::new(groq_config));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let dynamic_source = DynamicAudioSource::new(16000, 1);
    let mut engine = DictationEngine::with_cache_dir(
        Box::new(dynamic_source.clone()),
        groq_adapter,
        temp_cache.path(),
    )
    .expect("create dictation engine")
    .with_injector(injector.clone());

    // 3. Start whole-turn session and stream fixture speech
    engine.start_session().expect("start session");
    dynamic_source.push_samples(&speech_buf.samples);

    // 4. Trigger release: flushes, compresses to Ogg Opus RFC 7845, and sends HTTP multipart upload
    let transcript = engine
        .trigger_release()
        .await
        .expect("trigger release with mock server");

    assert_eq!(transcript, expected_transcript);
    assert_eq!(injector.count(), 1);
    assert_eq!(
        injector.last_injected().as_deref(),
        Some(expected_transcript)
    );

    // 5. Inspect the HTTP request received by mock server
    let (headers, raw_request) = server_handle.await.expect("join server task");

    // Assert request method and headers
    assert!(
        headers.contains("POST /v1/audio/transcriptions HTTP/1.1"),
        "Must send POST to transcription path"
    );
    assert!(
        headers.contains("authorization: Bearer test_gsk_secure_token_12345"),
        "Must send Bearer token"
    );
    assert!(
        headers.contains("content-type: multipart/form-data"),
        "Must use multipart/form-data encoding"
    );

    // Assert form parameters
    let raw_str = String::from_utf8_lossy(&raw_request);
    assert!(
        raw_str.contains("name=\"model\"\r\n\r\nwhisper-large-v3-turbo"),
        "Must pass whisper-large-v3-turbo model"
    );
    assert!(
        raw_str.contains("name=\"temperature\"\r\n\r\n0"),
        "Must configure temperature=0.0"
    );
    assert!(
        raw_str.contains("name=\"language\"\r\n\r\nvi"),
        "Must prime Vietnamese language=vi"
    );
    assert!(
        raw_str.contains("name=\"prompt\"\r\n\r\nKiểm thử âm thanh tiếng Việt"),
        "Must pass prompt context"
    );
    assert!(
        raw_str.contains("filename=\"audio.ogg\""),
        "Form part filename must be audio.ogg"
    );

    // 6. Extract the actual uploaded binary audio payload and verify it's valid Ogg Opus (RFC 7845)
    let uploaded_bytes = extract_multipart_file_bytes(&raw_request)
        .expect("Must extract uploaded audio payload from multipart form");
    assert_eq!(
        &uploaded_bytes[..4],
        b"OggS",
        "Uploaded payload must be valid Ogg Opus container starting with OggS"
    );

    let cursor = Cursor::new(&uploaded_bytes);
    let mut reader = opus_pure::OggOpusReader::new(cursor).expect("Parse uploaded Ogg Opus bytes");
    assert_eq!(reader.head().input_sample_rate, 16000);
    assert_eq!(reader.head().channel_count, 1);

    let mut packet_count = 0;
    for packet in reader.packets() {
        let _ = packet.expect("valid packet");
        packet_count += 1;
    }
    assert!(
        packet_count > 0,
        "Uploaded Ogg Opus stream must contain packets"
    );
}

#[tokio::test]
async fn test_whole_turn_hermetic_groq_http_mock_server_fallback_to_flac_on_opus_failure() {
    let temp_cache = tempdir().expect("create hermetic tempdir");
    let speech_buf = load_speech_fixture();

    let expected_transcript =
        "Văn bản tiếng Việt nhận diện thành công sau khi kích hoạt cơ chế fallback FLAC tự động.";
    let response_body = serde_json::json!({
        "text": expected_transcript
    })
    .to_string();

    // 1. Spawn hermetic HTTP/1.1 mock server
    let (mock_endpoint, server_handle) = spawn_mock_groq_server(200, "OK", &response_body).await;

    // 2. Configure GroqWhisperAdapter pointing to mock endpoint with simulated Opus failure
    let groq_config = GroqConfig::new("test_gsk_secure_token_12345")
        .with_endpoint(mock_endpoint)
        .with_model("whisper-large-v3-turbo")
        .with_language("vi")
        .with_temperature(0.0)
        .with_prompt("Kiểm thử fallback FLAC khi lỗi Opus")
        .with_simulate_opus_failure(true);

    let groq_adapter = Arc::new(GroqWhisperAdapter::new(groq_config));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let dynamic_source = DynamicAudioSource::new(16000, 1);
    let mut engine = DictationEngine::with_cache_dir(
        Box::new(dynamic_source.clone()),
        groq_adapter,
        temp_cache.path(),
    )
    .expect("create dictation engine")
    .with_injector(injector.clone());

    // 3. Start whole-turn session and stream fixture speech
    engine.start_session().expect("start session");
    dynamic_source.push_samples(&speech_buf.samples);

    // 4. Trigger release: Opus failure is simulated, engine falls back to FLAC
    let transcript = engine
        .trigger_release()
        .await
        .expect("trigger release with mock server on FLAC fallback");

    assert_eq!(transcript, expected_transcript);
    assert_eq!(injector.count(), 1);
    assert_eq!(
        injector.last_injected().as_deref(),
        Some(expected_transcript)
    );

    // 5. Inspect the HTTP request received by mock server
    let (headers, raw_request) = server_handle.await.expect("join server task");

    assert!(
        headers.contains("POST /v1/audio/transcriptions HTTP/1.1"),
        "Must send POST to transcription path"
    );

    let raw_str = String::from_utf8_lossy(&raw_request);
    assert!(
        raw_str.contains("filename=\"audio.flac\""),
        "Form part filename must be audio.flac when falling back to FLAC"
    );

    // 6. Extract the uploaded audio payload and verify it's valid FLAC
    let uploaded_bytes = extract_multipart_file_bytes(&raw_request)
        .expect("Must extract uploaded audio payload from multipart form");
    assert!(
        uploaded_bytes.len() > 4,
        "Uploaded FLAC payload must not be empty"
    );
    assert_eq!(
        &uploaded_bytes[..4],
        b"fLaC",
        "Uploaded payload must be valid FLAC starting with fLaC magic header"
    );

    // Verify FLAC decodes bit-for-bit with original speech fixture samples
    let cursor = Cursor::new(&uploaded_bytes);
    let mut reader = claxon::FlacReader::new(cursor).expect("Parse uploaded FLAC bytes");
    assert_eq!(reader.streaminfo().sample_rate, 16000);
    assert_eq!(reader.streaminfo().channels, 1);

    let decoded_samples: Vec<i16> = reader
        .samples()
        .map(|s| s.expect("valid sample") as i16)
        .collect();
    assert_eq!(
        decoded_samples, speech_buf.samples,
        "Decoded FLAC samples must match original speech samples bit-for-bit"
    );
}

#[tokio::test]
async fn test_whole_turn_verification_suite_latency_benchmark() {
    let temp_cache = tempdir().expect("create hermetic tempdir");
    let speech_buf = load_speech_fixture();

    let expected_transcript = "Độ trễ xử lý toàn bộ luồng turn-based phải dưới ngân sách cho phép.";
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_transcript));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let dynamic_source = DynamicAudioSource::new(16000, 1);
    let mut engine = DictationEngine::with_cache_dir(
        Box::new(dynamic_source.clone()),
        recognizer,
        temp_cache.path(),
    )
    .expect("create dictation engine")
    .with_injector(injector);

    let t_start = Instant::now();

    // 1. Session start
    engine.start_session().expect("start session");

    // 2. Stream audio fixture
    dynamic_source.push_samples(&speech_buf.samples);

    // 3. Stop, drain, write to disk, and transcribe
    let transcript = engine
        .trigger_release()
        .await
        .expect("trigger release transcribe");

    let elapsed = t_start.elapsed();

    assert_eq!(transcript, expected_transcript);

    // The whole cycle (drain + WAV write + transcription dispatch + text injection)
    // should execute in well under 500 milliseconds in a hermetic test environment.
    assert!(
        elapsed < Duration::from_millis(500),
        "Whole-turn cycle took {:?}, exceeding 500ms benchmark threshold",
        elapsed
    );
}

#[tokio::test]
async fn test_whole_turn_pipeline_with_wav_file_audio_source() {
    let temp_cache = tempdir().expect("create hermetic tempdir");
    let fixture = fixture_path();
    let audio_source = WavFileAudioSource::from_file(&fixture).expect("create WavFileAudioSource");
    let canned = "Kiểm tra nguồn âm thanh từ tệp WAV mẫu 16kHz.";
    let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(canned));
    let injector = Arc::new(InMemoryRecordingInjector::new());

    let mut engine =
        DictationEngine::with_cache_dir(Box::new(audio_source), recognizer, temp_cache.path())
            .expect("create engine")
            .with_injector(injector.clone());

    engine.start_session().expect("start session");
    let transcript = engine.trigger_release().await.expect("transcribe");
    assert_eq!(transcript, canned);
    assert_eq!(injector.last_injected().as_deref(), Some(canned));
}
