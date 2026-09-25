use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jlong, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use tracing::{error, info};

use crate::audio::{AudioBuffer, AudioSource, DynamicAudioSource};
use crate::engine::DictationEngine;
use crate::error::AudioError;
use crate::recognizer::{FakeSpeechRecognizer, GroqConfig, GroqWhisperAdapter, SpeechRecognizer};

/// In-memory audio source fed by Android's `AudioRecord` streaming PCM samples.
/// Wraps `DynamicAudioSource` to manage sample buffers and recording state,
/// while providing odd-length byte alignment resilience for streaming JNI buffers.
#[derive(Clone)]
pub struct AndroidAudioSource {
    inner: DynamicAudioSource,
    pending_byte: Arc<Mutex<Option<u8>>>,
}

impl Default for AndroidAudioSource {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidAudioSource {
    pub fn new() -> Self {
        Self::with_format(16000, 1)
    }

    pub fn with_format(sample_rate: u32, channels: u16) -> Self {
        Self {
            inner: DynamicAudioSource::new(sample_rate, channels),
            pending_byte: Arc::new(Mutex::new(None)),
        }
    }

    /// Appends a raw PCM 16-bit signed chunk (little endian).
    /// Preserves alignment across odd-length byte chunks so no trailing audio bytes are dropped or misaligned.
    #[allow(unknown_lints)]
    #[allow(clippy::chunks_exact_to_as_chunks)]
    pub fn push_pcm_bytes(&self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if !self.inner.is_recording() {
            return;
        }

        let mut pending = self.pending_byte.lock().unwrap();
        let mut offset = 0;
        let mut new_samples = Vec::new();

        if let Some(prev) = pending.take() {
            let sample = i16::from_le_bytes([prev, bytes[0]]);
            new_samples.push(sample);
            offset = 1;
        }

        let slice = &bytes[offset..];
        let chunks = slice.chunks_exact(2);
        let rem = chunks.remainder();
        if !rem.is_empty() {
            *pending = Some(rem[0]);
        }

        for chunk in chunks {
            new_samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
        }

        self.inner.push_samples(&new_samples);
    }

    /// Appends 16-bit audio samples directly.
    pub fn push_pcm_samples(&self, new_samples: &[i16]) {
        self.inner.push_samples(new_samples);
    }

    /// Clears any buffered samples.
    pub fn clear(&self) {
        self.inner.clear();
        *self.pending_byte.lock().unwrap() = None;
    }

    /// Current count of buffered samples.
    pub fn sample_count(&self) -> usize {
        self.inner.sample_count()
    }
}

impl AudioSource for AndroidAudioSource {
    fn start(&mut self) -> Result<(), AudioError> {
        *self.pending_byte.lock().unwrap() = None;
        self.inner.start()
    }

    fn stop(&mut self) -> Result<AudioBuffer, AudioError> {
        *self.pending_byte.lock().unwrap() = None;
        self.inner.stop()
    }

    fn is_recording(&self) -> bool {
        self.inner.is_recording()
    }
}

/// Core bridge engine managing the Rust DictationEngine lifecycle for Android.
pub struct AndroidBridgeCore {
    engine: Mutex<Option<DictationEngine>>,
    audio_source: AndroidAudioSource,
    runtime: tokio::runtime::Runtime,
}

impl Default for AndroidBridgeCore {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidBridgeCore {
    pub fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Failed to initialize Tokio runtime for Android bridge");
        Self {
            engine: Mutex::new(None),
            audio_source: AndroidAudioSource::new(),
            runtime,
        }
    }

    /// Initializes the DictationEngine with Groq Whisper adapter or a custom recognizer.
    pub fn init_engine(
        &self,
        api_key: &str,
        cache_dir: impl AsRef<Path>,
        custom_recognizer: Option<Arc<dyn SpeechRecognizer>>,
    ) -> Result<(), String> {
        let recognizer: Arc<dyn SpeechRecognizer> = if let Some(rec) = custom_recognizer {
            rec
        } else if api_key.is_empty() || api_key == "mock" || api_key == "test" {
            Arc::new(FakeSpeechRecognizer::with_canned_text("Xin chào Việt Nam!"))
        } else {
            let config = GroqConfig::new(api_key);
            Arc::new(GroqWhisperAdapter::new(config))
        };

        let source = Box::new(self.audio_source.clone());
        let engine = DictationEngine::with_cache_dir(source, recognizer, cache_dir.as_ref())
            .map_err(|e| format!("Failed to create DictationEngine: {e}"))?;

        let mut lock = self.engine.lock().unwrap();
        *lock = Some(engine);
        info!("Android DictationEngine successfully initialized");
        Ok(())
    }

    /// Starts audio recording session.
    pub fn start_listening(&self) -> Result<(), String> {
        let mut lock = self.engine.lock().unwrap();
        let engine = lock
            .as_mut()
            .ok_or_else(|| "Engine not initialized. Call initEngine first.".to_string())?;

        crate::android::log_info("VoiceToTextBridge", "start_listening called");

        // Non-blocking network pre-warm: pre-resolve DNS and wake mobile cellular/Wi-Fi radio from idle
        self.runtime.spawn(async {
            let _ = tokio::net::lookup_host("api.groq.com:443").await;
        });

        engine
            .start_recording()
            .map_err(|e| format!("Failed to start listening: {e}"))
    }

    /// Writes raw PCM bytes (from Kotlin AudioRecord) into the active audio stream.
    pub fn write_audio_chunk(&self, pcm_bytes: &[u8]) {
        self.audio_source.push_pcm_bytes(pcm_bytes);
    }

    /// Writes PCM samples into the active audio stream.
    pub fn write_audio_samples(&self, samples: &[i16]) {
        self.audio_source.push_pcm_samples(samples);
    }

    /// Stops listening, preserves audio in 24h buffer, and calls speech-to-text.
    pub fn stop_and_transcribe(&self) -> Result<String, String> {
        let t0 = std::time::Instant::now();
        crate::android::log_info("VoiceToTextBridge", "stop_and_transcribe invoked from JNI");

        let mut lock = self.engine.lock().unwrap();
        let engine = lock
            .as_mut()
            .ok_or_else(|| "Engine not initialized. Call initEngine first.".to_string())?;

        let res = self
            .runtime
            .block_on(async { engine.stop_and_transcribe().await })
            .map_err(|e| format!("Transcription failed: {e}"));

        crate::android::log_info(
            "VoiceToTextBridge",
            &format!("stop_and_transcribe completed in {:.2?}", t0.elapsed()),
        );
        res
    }

    /// Re-submits the last session's audio buffer without re-speaking.
    pub fn retry_last(&self) -> Result<String, String> {
        let t0 = std::time::Instant::now();
        crate::android::log_info("VoiceToTextBridge", "retry_last invoked from JNI");

        let mut lock = self.engine.lock().unwrap();
        let engine = lock
            .as_mut()
            .ok_or_else(|| "Engine not initialized. Call initEngine first.".to_string())?;

        let res = self
            .runtime
            .block_on(async { engine.retry_last().await })
            .map_err(|e| format!("Retry failed: {e}"));

        crate::android::log_info(
            "VoiceToTextBridge",
            &format!("retry_last completed in {:.2?}", t0.elapsed()),
        );
        res
    }

    /// Purges all cached audio files while retaining transcription history.
    pub fn purge_cache(&self) -> Result<u64, String> {
        let mut lock = self.engine.lock().unwrap();
        let engine = lock
            .as_mut()
            .ok_or_else(|| "Engine not initialized. Call initEngine first.".to_string())?;

        let stats = engine
            .purge_audio_cache()
            .map_err(|e| format!("Purge failed: {e}"))?;
        Ok(stats.bytes_reclaimed)
    }

    /// Returns whether dictation is currently recording.
    pub fn is_listening(&self) -> bool {
        let lock = self.engine.lock().unwrap();
        lock.as_ref().map(|e| e.is_recording()).unwrap_or(false)
    }

    /// Cancels audio recording session and clears pending audio buffers.
    pub fn cancel_listening(&self) -> Result<(), String> {
        crate::android::log_info("VoiceToTextBridge", "cancel_listening invoked");
        let mut lock = self.engine.lock().unwrap();
        if let Some(engine) = lock.as_mut() {
            if engine.is_recording() {
                let _ = engine.cancel_session();
            }
        }
        self.audio_source.clear();
        Ok(())
    }

    /// Destroys and cleans up the active engine instance.
    pub fn destroy_engine(&self) {
        let mut lock = self.engine.lock().unwrap();
        *lock = None;
        self.audio_source.clear();
    }

    /// Returns cache size in bytes.
    pub fn cache_size(&self) -> Result<u64, String> {
        let lock = self.engine.lock().unwrap();
        let engine = lock
            .as_ref()
            .ok_or_else(|| "Engine not initialized".to_string())?;
        engine.cache_size().map_err(|e| e.to_string())
    }

    /// Exposes audio source for inspection.
    pub fn audio_source(&self) -> &AndroidAudioSource {
        &self.audio_source
    }
}

/// Global singleton instance of the bridge.
pub fn global_bridge() -> &'static AndroidBridgeCore {
    static BRIDGE: OnceLock<AndroidBridgeCore> = OnceLock::new();
    BRIDGE.get_or_init(AndroidBridgeCore::new)
}

// -----------------------------------------------------------------------------
// JNI C-ABI Export Functions
// Packages: com.voicetotext.android.VoiceToTextBridge & VoiceToTextEngine
// -----------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_initEngine(
    mut env: JNIEnv,
    _class: JClass,
    api_key: JString,
    cache_dir: JString,
) -> jboolean {
    let api_key_str: String = match env.get_string(&api_key) {
        Ok(s) => s.into(),
        Err(e) => {
            error!("JNI error reading api_key: {e}");
            return JNI_FALSE;
        }
    };

    let cache_dir_str: String = match env.get_string(&cache_dir) {
        Ok(s) => s.into(),
        Err(e) => {
            error!("JNI error reading cache_dir: {e}");
            return JNI_FALSE;
        }
    };

    match global_bridge().init_engine(&api_key_str, PathBuf::from(cache_dir_str), None) {
        Ok(_) => JNI_TRUE,
        Err(e) => {
            error!("initEngine failed: {e}");
            let _ = env.throw_new("java/lang/IllegalStateException", e);
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_startListening(
    mut env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match global_bridge().start_listening() {
        Ok(_) => JNI_TRUE,
        Err(e) => {
            error!("startListening failed: {e}");
            let _ = env.throw_new("java/lang/IllegalStateException", e);
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_writeAudioChunk(
    env: JNIEnv,
    _class: JClass,
    pcm_bytes: JByteArray,
) -> jboolean {
    match env.convert_byte_array(&pcm_bytes) {
        Ok(bytes) => {
            global_bridge().write_audio_chunk(&bytes);
            JNI_TRUE
        }
        Err(e) => {
            error!("writeAudioChunk conversion error: {e}");
            JNI_FALSE
        }
    }
}

fn return_jstring_result(env: &mut JNIEnv, result: Result<String, String>) -> jstring {
    match result {
        Ok(text) => match env.new_string(text) {
            Ok(jstr) => jstr.into_raw(),
            Err(e) => {
                error!("JString creation error: {e}");
                std::ptr::null_mut()
            }
        },
        Err(e) => {
            error!("Operation failed: {e}");
            let _ = env.throw_new("java/lang/IllegalStateException", e);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_stopAndTranscribe(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let result = global_bridge().stop_and_transcribe();
    return_jstring_result(&mut env, result)
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_retryLast(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let result = global_bridge().retry_last();
    return_jstring_result(&mut env, result)
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_purgeCache(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    match global_bridge().purge_cache() {
        Ok(bytes) => bytes as jlong,
        Err(e) => {
            error!("purgeCache failed: {e}");
            -1
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_isListening(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if global_bridge().is_listening() {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_cancelListening(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match global_bridge().cancel_listening() {
        Ok(_) => JNI_TRUE,
        Err(e) => {
            error!("cancelListening failed: {e}");
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_voicetotext_android_VoiceToTextBridge_destroyEngine(
    _env: JNIEnv,
    _class: JClass,
) {
    global_bridge().destroy_engine();
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_android_audio_source_lifecycle() {
        let mut source = AndroidAudioSource::new();
        assert!(!source.is_recording());

        source.start().expect("start success");
        assert!(source.is_recording());

        // Push samples
        source.push_pcm_samples(&[100, 200, 300, -100]);
        assert_eq!(source.sample_count(), 4);

        let buffer = source.stop().expect("stop success");
        assert!(!source.is_recording());
        assert_eq!(buffer.samples, vec![100, 200, 300, -100]);
        assert_eq!(buffer.sample_rate, 16000);
        assert_eq!(buffer.channels, 1);
    }

    #[test]
    fn test_android_audio_source_pcm_bytes() {
        let mut source = AndroidAudioSource::new();
        source.start().expect("start");

        // Little-endian 16-bit integers: 0x0001 (1), 0x0002 (2), 0xFFFE (-2)
        let bytes: [u8; 6] = [0x01, 0x00, 0x02, 0x00, 0xFE, 0xFF];
        source.push_pcm_bytes(&bytes);

        let buffer = source.stop().expect("stop");
        assert_eq!(buffer.samples, vec![1, 2, -2]);
    }

    #[test]
    fn test_android_audio_source_odd_pcm_bytes_reassembly() {
        let mut source = AndroidAudioSource::new();
        source.start().expect("start");

        // Split 3 samples ([1, 2, -2]) across odd-sized chunks
        // Chunk 1 has 3 bytes (1 full sample + high byte of sample 2)
        // Chunk 2 has 3 bytes (low byte of sample 2 + 1 full sample)
        source.push_pcm_bytes(&[0x01, 0x00, 0x02]);
        source.push_pcm_bytes(&[0x00, 0xFE, 0xFF]);

        let buffer = source.stop().expect("stop");
        assert_eq!(buffer.samples, vec![1, 2, -2]);
    }

    #[test]
    fn test_bridge_core_lifecycle_and_zero_respeaking() {
        let temp_dir = tempdir().expect("tempdir");
        let bridge = AndroidBridgeCore::new();

        let canned_text = "Hệ thống nhận diện giọng nói tiếng Việt mượt mà.";
        let fake_rec = Arc::new(FakeSpeechRecognizer::with_canned_text(canned_text));

        // Initialize engine with fake recognizer
        bridge
            .init_engine("test_key", temp_dir.path(), Some(fake_rec))
            .expect("init engine");

        assert!(!bridge.is_listening());

        // Start listening
        bridge.start_listening().expect("start listening");
        assert!(bridge.is_listening());

        // Duplicate start should fail
        assert!(bridge.start_listening().is_err());

        // Feed audio
        let audio_data = vec![10i16; 16000]; // 1 second of audio
        bridge.write_audio_samples(&audio_data);

        // Stop & transcribe
        let transcript = bridge.stop_and_transcribe().expect("transcription");
        assert_eq!(transcript, canned_text);
        assert!(!bridge.is_listening());

        // Retry last without re-speaking
        let retried = bridge.retry_last().expect("retry last");
        assert_eq!(retried, canned_text);

        // Purge cache
        let purged = bridge.purge_cache().expect("purge cache");
        assert!(purged > 0);

        // Clean up
        bridge.destroy_engine();
        assert!(bridge.start_listening().is_err());
    }

    #[test]
    fn test_bridge_core_uninitialized_guards() {
        let bridge = AndroidBridgeCore::new();
        assert!(bridge.start_listening().is_err());
        assert!(bridge.stop_and_transcribe().is_err());
        assert!(bridge.retry_last().is_err());
        assert!(bridge.purge_cache().is_err());
        assert!(!bridge.is_listening());
        assert!(bridge.cancel_listening().is_ok());
    }

    #[test]
    fn test_bridge_core_cancel_listening() {
        let temp_dir = tempdir().expect("tempdir");
        let bridge = AndroidBridgeCore::new();
        bridge
            .init_engine("test_key", temp_dir.path(), None)
            .expect("init engine");

        assert!(!bridge.is_listening());
        bridge.start_listening().expect("start listening");
        assert!(bridge.is_listening());

        bridge.cancel_listening().expect("cancel listening");
        assert!(!bridge.is_listening());

        // Can start listening again without AlreadyRecording error
        bridge.start_listening().expect("start listening again");
        assert!(bridge.is_listening());
        bridge.cancel_listening().expect("cancel listening");
        assert!(!bridge.is_listening());
    }

    #[test]
    fn test_bridge_core_audio_encoding_error_reporting() {
        let temp_dir = tempdir().expect("tempdir");
        let bridge = AndroidBridgeCore::new();

        let groq_config = GroqConfig::new("test_key").with_simulate_opus_failure(true);
        let groq_rec = Arc::new(GroqWhisperAdapter::new(groq_config));

        bridge
            .init_engine("test_key", temp_dir.path(), Some(groq_rec))
            .expect("init engine");

        bridge.start_listening().expect("start listening");
        let audio_data = vec![10i16; 16000];
        bridge.write_audio_samples(&audio_data);

        let res = bridge.stop_and_transcribe();
        assert!(res.is_err(), "Must fail fast with AudioEncodingError");
        let err_msg = res.unwrap_err();
        assert!(
            err_msg.contains("Audio encoding error: Simulated Opus encoding failure"),
            "Error message must contain Audio encoding error: Simulated Opus encoding failure, but got: {err_msg}"
        );

        // Verify that retry_last retains the buffer even after an encoding failure
        let retry_res = bridge.retry_last();
        assert!(retry_res.is_err());
        let retry_err = retry_res.unwrap_err();
        assert!(
            retry_err.contains("Audio encoding error: Simulated Opus encoding failure"),
            "Retry error must also report Audio encoding error: {retry_err}"
        );
    }
}
