use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::audio::{AudioBuffer, AudioSource};
use crate::error::DictationError;
use crate::injector::TextInjector;
use crate::recognizer::SpeechRecognizer;
use crate::storage::{CacheStats, PurgeStats, StorageManager, TranscriptRecord};

/// Preserved state of the most recent dictation session for zero re-speaking resilience.
#[derive(Debug, Clone)]
pub struct LastSession {
    pub session_id: String,
    pub audio_buffer: AudioBuffer,
    pub audio_file_path: PathBuf,
}

/// Deep module encapsulating audio capture, buffer retention, retry logic,
/// storage persistence, and speech recognition dispatch.
pub struct DictationEngine {
    audio_source: Box<dyn AudioSource>,
    recognizer: Arc<dyn SpeechRecognizer>,
    storage: StorageManager,
    last_session: Option<LastSession>,
    injector: Option<Arc<dyn TextInjector>>,
}

impl DictationEngine {
    /// Constructs a new DictationEngine with default cache storage directory.
    pub fn new(audio_source: Box<dyn AudioSource>, recognizer: Arc<dyn SpeechRecognizer>) -> Self {
        let cache_dir = std::env::temp_dir().join("voice_to_text_buffer");
        let storage =
            StorageManager::new(cache_dir).expect("Failed to initialize default cache storage");
        Self::with_storage(audio_source, recognizer, storage)
    }

    /// Constructs a DictationEngine rooted at a custom cache directory.
    pub fn with_cache_dir(
        audio_source: Box<dyn AudioSource>,
        recognizer: Arc<dyn SpeechRecognizer>,
        cache_dir: impl AsRef<Path>,
    ) -> Result<Self, DictationError> {
        let storage = StorageManager::new(cache_dir)?;
        Ok(Self::with_storage(audio_source, recognizer, storage))
    }

    /// Constructs a DictationEngine with an injected StorageManager.
    pub fn with_storage(
        audio_source: Box<dyn AudioSource>,
        recognizer: Arc<dyn SpeechRecognizer>,
        storage: StorageManager,
    ) -> Self {
        Self {
            audio_source,
            recognizer,
            storage,
            last_session: None,
            injector: None,
        }
    }

    /// Constructs a new DictationEngine with an injected TextInjector.
    pub fn new_with_injector(
        audio_source: Box<dyn AudioSource>,
        recognizer: Arc<dyn SpeechRecognizer>,
        injector: Arc<dyn TextInjector>,
    ) -> Self {
        Self::new(audio_source, recognizer).with_injector(injector)
    }

    /// Attaches an injected TextInjector to this DictationEngine.
    pub fn with_injector(mut self, injector: Arc<dyn TextInjector>) -> Self {
        self.injector = Some(injector);
        self
    }

    /// Sets or removes the TextInjector on this DictationEngine.
    pub fn set_injector(&mut self, injector: Option<Arc<dyn TextInjector>>) {
        self.injector = injector;
    }

    /// Returns a reference to the active TextInjector, if configured.
    pub fn injector(&self) -> Option<&Arc<dyn TextInjector>> {
        self.injector.as_ref()
    }

    /// Sets or replaces the SpeechRecognizer on this DictationEngine.
    pub fn set_recognizer(&mut self, recognizer: Arc<dyn SpeechRecognizer>) {
        self.recognizer = recognizer;
    }

    /// Access the active SpeechRecognizer.
    pub fn recognizer(&self) -> &Arc<dyn SpeechRecognizer> {
        &self.recognizer
    }

    /// Starts capturing audio through the audio source (Dictation Session activation).
    pub fn start_session(&mut self) -> Result<(), DictationError> {
        if self.audio_source.is_recording() {
            return Err(DictationError::AlreadyRecording);
        }
        self.audio_source.start()?;
        Ok(())
    }

    /// Stops audio capture and returns the captured AudioBuffer.
    pub fn stop_session(&mut self) -> Result<AudioBuffer, DictationError> {
        if !self.audio_source.is_recording() {
            return Err(DictationError::NotRecording);
        }

        let audio = self.audio_source.stop()?;
        Ok(audio)
    }

    /// Cancels active audio recording session without saving to disk or transcribing.
    pub fn cancel_session(&mut self) -> Result<(), DictationError> {
        if self.audio_source.is_recording() {
            let _ = self.audio_source.stop()?;
        }
        Ok(())
    }

    /// Stops capturing audio, saves the audio buffer to disk, and immediately dispatches it to STT.
    ///
    /// Even if cloud transcription fails (e.g. network drop or API error):
    /// 1. The raw audio file is safely retained on disk.
    /// 2. The session buffer is preserved in state so `retry_last()` can re-send it with zero re-speaking.
    pub async fn stop_and_transcribe(&mut self) -> Result<String, DictationError> {
        let audio = self.stop_session()?;

        // Save raw audio to disk buffer PRIOR to calling cloud STT
        let (session_id, audio_path) = self.storage.save_audio(&audio)?;
        let result = self.recognizer.transcribe(&audio).await;
        self.handle_transcription_result(session_id, audio_path, audio, result)
            .await
    }

    /// Re-submits the preserved audio buffer from the most recent session
    /// without requiring the user to re-speak.
    ///
    /// Even if the engine in-memory state was cleared or recreated, it seamlessly
    /// recovers the most recently cached audio buffer from the 24-hour disk cache.
    /// If successful, saves the result into Transcription History.
    pub async fn retry_last(&mut self) -> Result<String, DictationError> {
        let session = self.get_or_recover_last_session()?;
        let result = self.recognizer.transcribe(&session.audio_buffer).await;
        self.handle_transcription_result(
            session.session_id,
            session.audio_file_path,
            session.audio_buffer,
            result,
        )
        .await
    }

    /// Re-transcribes a specific past session by its session ID without re-speaking.
    ///
    /// Locates the session in history, loads the preserved audio buffer file from disk,
    /// submits to speech recognition, and upon success updates the record in-place
    /// from `Failed` to `Success`.
    pub async fn retry_session(&mut self, session_id: &str) -> Result<String, DictationError> {
        let record = self
            .storage
            .history()
            .into_iter()
            .find(|r| r.id == session_id)
            .ok_or(DictationError::NoPreviousSession)?;

        let audio_path = record
            .audio_file_path
            .filter(|p| p.exists())
            .ok_or(DictationError::NoPreviousSession)?;

        let audio = self.storage.load_audio(&audio_path)?;

        self.last_session = Some(LastSession {
            session_id: session_id.to_string(),
            audio_buffer: audio.clone(),
            audio_file_path: audio_path.clone(),
        });

        let result = self.recognizer.transcribe(&audio).await;
        match result {
            Ok(transcript) => {
                self.storage.update_success(session_id, &transcript)?;

                if let Some(ref injector) = self.injector {
                    injector.inject(&transcript).await?;
                }

                Ok(transcript)
            }
            Err(err) => Err(DictationError::Recognizer(err)),
        }
    }

    /// Recovers the most recent session from in-memory state or disk buffer cache.
    fn get_or_recover_last_session(&self) -> Result<LastSession, DictationError> {
        if let Some(last) = self.last_session.as_ref() {
            let audio = if last.audio_file_path.exists() {
                self.storage
                    .load_audio(&last.audio_file_path)
                    .unwrap_or_else(|_| last.audio_buffer.clone())
            } else {
                last.audio_buffer.clone()
            };
            return Ok(LastSession {
                session_id: last.session_id.clone(),
                audio_file_path: last.audio_file_path.clone(),
                audio_buffer: audio,
            });
        }

        if let Ok(Some((session_id, path))) = self.storage.latest_cached_audio() {
            let audio = self.storage.load_audio(&path)?;
            return Ok(LastSession {
                session_id,
                audio_file_path: path,
                audio_buffer: audio,
            });
        }

        Err(DictationError::NoPreviousSession)
    }

    /// Handles transcription post-processing, buffer retention, history persistence, and text injection.
    async fn handle_transcription_result(
        &mut self,
        session_id: String,
        audio_path: PathBuf,
        audio: AudioBuffer,
        result: Result<String, crate::error::RecognizerError>,
    ) -> Result<String, DictationError> {
        self.last_session = Some(LastSession {
            session_id: session_id.clone(),
            audio_buffer: audio.clone(),
            audio_file_path: audio_path.clone(),
        });

        match result {
            Ok(transcript) => {
                let duration_sec = audio.duration_seconds();
                let updated = self.storage.update_success(&session_id, &transcript)?;
                if !updated {
                    self.storage.record_success(
                        &session_id,
                        Some(audio_path),
                        duration_sec,
                        &transcript,
                    )?;
                }

                if let Some(ref injector) = self.injector {
                    injector.inject(&transcript).await?;
                }

                Ok(transcript)
            }
            Err(err) => {
                let duration_sec = audio.duration_seconds();
                self.storage.record_failure(
                    &session_id,
                    Some(audio_path),
                    duration_sec,
                    &err.to_string(),
                )?;
                Err(DictationError::Recognizer(err))
            }
        }
    }

    /// Returns a reference to the last session info if any.
    pub fn last_session(&self) -> Option<&LastSession> {
        self.last_session.as_ref()
    }

    /// Returns the session ID of the last dictation session if any.
    pub fn last_session_id(&self) -> Option<&str> {
        self.last_session.as_ref().map(|s| s.session_id.as_str())
    }

    /// Returns a reference to the last captured audio buffer if any.
    pub fn last_audio(&self) -> Option<&AudioBuffer> {
        self.last_session.as_ref().map(|s| &s.audio_buffer)
    }

    /// Returns a reference to the last saved audio file path if any.
    pub fn last_audio_path(&self) -> Option<&Path> {
        self.last_session
            .as_ref()
            .map(|s| s.audio_file_path.as_path())
    }

    /// Checks if audio recording is currently active.
    pub fn is_recording(&self) -> bool {
        self.audio_source.is_recording()
    }

    /// Retrieves all past transcription history records.
    pub fn history(&self) -> Vec<TranscriptRecord> {
        self.storage.history()
    }

    /// Immediately purges all cached audio buffer files, updating transcription history
    /// records to unlink expired audio while indefinitely preserving text transcripts.
    pub fn purge_audio_cache(&mut self) -> Result<CacheStats, DictationError> {
        let stats = self.storage.purge_audio_cache()?;
        // Clear last session since its audio file has been purged
        self.last_session = None;
        Ok(stats)
    }

    /// Scans and purges audio buffer files older than `max_age` (e.g. 24 hours),
    /// keeping transcript text intact.
    pub fn purge_expired(&mut self, max_age: Duration) -> Result<PurgeStats, DictationError> {
        let stats = self.storage.purge_expired(max_age)?;
        Ok(stats)
    }

    /// Access the underlying StorageManager.
    pub fn storage(&self) -> &StorageManager {
        &self.storage
    }

    /// Access mutable reference to the underlying StorageManager.
    pub fn storage_mut(&mut self) -> &mut StorageManager {
        &mut self.storage
    }

    /// Calculates total size in bytes of all cached audio buffer files.
    pub fn cache_size(&self) -> Result<u64, DictationError> {
        Ok(self.storage.cache_size()?)
    }

    /// Deletes a specific transcription history record and its associated audio file.
    pub fn delete_history_record(&mut self, id: &str) -> Result<bool, DictationError> {
        Ok(self.storage.delete_history_record(id)?)
    }

    /// Clears all transcription history records and removes associated cached audio files.
    pub fn clear_history(&mut self) -> Result<(), DictationError> {
        Ok(self.storage.clear_history()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::WavFileAudioSource;
    use crate::recognizer::FakeSpeechRecognizer;
    use crate::storage::TranscriptionStatus;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_engine_state_guards() {
        let temp_dir = tempdir().expect("tempdir");
        let dummy_buffer = AudioBuffer::new(16000, 1, vec![1, 2, 3]);
        let source = WavFileAudioSource::new(dummy_buffer);
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text("test"));
        let mut engine =
            DictationEngine::with_cache_dir(Box::new(source), recognizer, temp_dir.path())
                .expect("engine");

        // Cannot stop when not recording
        assert!(matches!(
            engine.stop_session(),
            Err(DictationError::NotRecording)
        ));

        // Cannot retry when no previous session exists
        assert!(matches!(
            engine.retry_last().await,
            Err(DictationError::NoPreviousSession)
        ));

        // Start recording
        assert!(engine.start_session().is_ok());

        // Cannot start again while recording
        assert!(matches!(
            engine.start_session(),
            Err(DictationError::AlreadyRecording)
        ));

        // Stop recording
        assert!(engine.stop_session().is_ok());
    }

    #[tokio::test]
    async fn test_engine_auto_inject_on_transcribe_and_retry() {
        let temp_dir = tempdir().expect("tempdir");
        let dummy_buffer = AudioBuffer::new(16000, 1, vec![1, 2, 3]);
        let source = WavFileAudioSource::new(dummy_buffer);
        let canned = "Xin chào tiếng Việt có dấu đầy đủ.";
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(canned));
        let injector = Arc::new(crate::injector::InMemoryRecordingInjector::new());

        let mut engine =
            DictationEngine::with_cache_dir(Box::new(source), recognizer, temp_dir.path())
                .expect("engine")
                .with_injector(injector.clone());

        assert!(engine.injector().is_some());

        // Transcribe flow triggers injection
        engine.start_session().expect("start");
        let result = engine.stop_and_transcribe().await.expect("transcribe");
        assert_eq!(result, canned);
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(canned));

        // Retry flow triggers injection as well
        let retried = engine.retry_last().await.expect("retry");
        assert_eq!(retried, canned);
        assert_eq!(injector.count(), 2);
        assert_eq!(
            injector.injected_texts(),
            vec![canned.to_string(), canned.to_string()]
        );
    }

    #[tokio::test]
    async fn test_engine_injection_failure_returns_error() {
        let temp_dir = tempdir().expect("tempdir");
        let dummy_buffer = AudioBuffer::new(16000, 1, vec![1, 2, 3]);
        let source = WavFileAudioSource::new(dummy_buffer);
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text("test"));
        let injector = Arc::new(crate::injector::InMemoryRecordingInjector::with_error(
            "Injected fail",
        ));

        let mut engine =
            DictationEngine::with_cache_dir(Box::new(source), recognizer, temp_dir.path())
                .expect("engine")
                .with_injector(injector);

        engine.start_session().expect("start");
        let result = engine.stop_and_transcribe().await;
        assert!(
            matches!(result, Err(DictationError::Injection(crate::error::InjectionError::SimulationError(e))) if e == "Injected fail")
        );

        // Storage and audio buffer are still preserved despite injection failure!
        assert!(engine.last_audio().is_some());
    }

    #[tokio::test]
    async fn test_full_turn_session_capture_and_guaranteed_flush() {
        use crate::audio::DynamicAudioSource;

        let temp_dir = tempdir().expect("tempdir");
        let source = DynamicAudioSource::new(16000, 1);
        let expected_text = "Toàn bộ phiên thu âm được lưu trọn vẹn không mất chữ cuối.";
        let recognizer = Arc::new(FakeSpeechRecognizer::with_canned_text(expected_text));
        let injector = Arc::new(crate::injector::InMemoryRecordingInjector::new());

        let mut engine =
            DictationEngine::with_cache_dir(Box::new(source.clone()), recognizer, temp_dir.path())
                .expect("engine")
                .with_injector(injector.clone());

        // 1. Start dictation session (full turn capture)
        engine.start_session().expect("start session");
        assert!(engine.is_recording());

        // 2. Stream chunk 1 (leading speech: 1000 samples)
        let chunk1: Vec<i16> = (1..=1000).collect();
        source.push_samples(&chunk1);

        // 3. Stream chunk 2 (middle speech: 2000 samples)
        let chunk2: Vec<i16> = (1001..=3000).collect();
        source.push_samples(&chunk2);

        // 4. Stream chunk 3 (trailing speech right before stop: 500 samples)
        let chunk3: Vec<i16> = (3001..=3500).collect();
        source.push_samples(&chunk3);

        // 5. Finalize session (stop and transcribe)
        let transcript = engine
            .stop_and_transcribe()
            .await
            .expect("stop and transcribe");
        assert_eq!(transcript, expected_text);
        assert!(!engine.is_recording());

        // 6. Verify zero trailing truncation: all 3500 samples are present in memory buffer
        let last_audio = engine.last_audio().expect("last audio");
        assert_eq!(last_audio.samples.len(), 3500);
        let expected_samples: Vec<i16> = (1..=3500).collect();
        assert_eq!(last_audio.samples, expected_samples);

        // 7. Verify audio buffer was safely saved to disk before calling recognizer
        let saved_path = engine.last_audio_path().expect("audio path");
        assert!(saved_path.exists());
        let disk_audio = engine.storage().load_audio(saved_path).expect("load audio");
        assert_eq!(disk_audio.samples, expected_samples);

        // 8. Verify history record has valid session ID, audio path, and duration
        let history = engine.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].transcript_text, expected_text);
        assert_eq!(history[0].audio_file_path, Some(saved_path.to_path_buf()));
        assert_eq!(history[0].duration_sec, 3500.0 / 16000.0);

        // 9. Verify injector received the complete transcript
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(expected_text));
    }

    #[tokio::test]
    async fn test_retry_from_disk_cache_after_engine_recreation() {
        use crate::audio::DynamicAudioSource;

        let temp_dir = tempdir().expect("tempdir");
        let source1 = DynamicAudioSource::new(16000, 1);
        let recognizer_failing = Arc::new(FakeSpeechRecognizer::with_error("Network timeout"));

        let mut engine1 = DictationEngine::with_cache_dir(
            Box::new(source1.clone()),
            recognizer_failing,
            temp_dir.path(),
        )
        .expect("engine 1");

        // Start session and push audio samples
        engine1.start_session().expect("start");
        let samples: Vec<i16> = (100..=500).collect();
        source1.push_samples(&samples);

        // First attempt fails with network error
        let result = engine1.stop_and_transcribe().await;
        assert!(result.is_err());

        // Audio must be safely retained on disk
        let saved_path = engine1.last_audio_path().expect("saved path").to_path_buf();
        assert!(saved_path.exists());

        // Simulate complete engine restart / memory clearing
        drop(engine1);

        // Recreate new engine pointing to the same cache directory
        let source2 = DynamicAudioSource::new(16000, 1);
        let recovered_text = "Thử lại thành công từ bộ đệm trên đĩa.";
        let recognizer_ok = Arc::new(FakeSpeechRecognizer::with_canned_text(recovered_text));

        let mut engine2 =
            DictationEngine::with_cache_dir(Box::new(source2), recognizer_ok, temp_dir.path())
                .expect("engine 2");

        // In-memory last_session is None on new instance
        assert!(engine2.last_session().is_none());

        // retry_last() should seamlessly recover the saved audio buffer from disk!
        let retried = engine2
            .retry_last()
            .await
            .expect("retry_last from disk cache must succeed");
        assert_eq!(retried, recovered_text);

        // Now last_session is populated on engine2
        assert!(engine2.last_session().is_some());
        assert_eq!(engine2.last_audio().expect("last audio").samples, samples);
        assert_eq!(engine2.last_audio_path(), Some(saved_path.as_path()));

        // History now records the success
        let history = engine2.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].transcript_text, recovered_text);
        assert_eq!(history[0].audio_file_path, Some(saved_path));
        assert_eq!(history[0].status, TranscriptionStatus::Success);
    }

    #[tokio::test]
    async fn test_retry_session_in_place_update_and_guards() {
        use crate::audio::DynamicAudioSource;

        let temp_dir = tempdir().expect("tempdir");
        let source = DynamicAudioSource::new(16000, 1);
        let failing_recognizer = Arc::new(FakeSpeechRecognizer::with_error("HTTP 500 API Crash"));
        let injector = Arc::new(crate::injector::InMemoryRecordingInjector::new());

        let mut engine = DictationEngine::with_cache_dir(
            Box::new(source.clone()),
            failing_recognizer,
            temp_dir.path(),
        )
        .expect("engine")
        .with_injector(injector.clone());

        // 1. Record audio samples
        engine.start_session().expect("start session");
        let samples: Vec<i16> = (1..=1600).collect();
        source.push_samples(&samples);

        // 2. Transcription fails
        let result = engine.stop_and_transcribe().await;
        assert!(result.is_err());

        // 3. Verify failure is immediately persisted in history
        let history = engine.history();
        assert_eq!(history.len(), 1);
        let session_id = history[0].id.clone();
        assert_eq!(
            history[0].status,
            TranscriptionStatus::Failed {
                error_message: "Simulated recognizer error: HTTP 500 API Crash".to_string()
            }
        );
        assert_eq!(history[0].transcript_text, "");
        assert!(history[0].audio_file_path.as_ref().unwrap().exists());

        // 4. Swap recognizer to success
        let success_text = "Thử lại phiên âm cụ thể thành công rực rỡ!";
        engine.set_recognizer(Arc::new(FakeSpeechRecognizer::with_canned_text(
            success_text,
        )));

        // 5. Call retry_session(session_id)
        let retry_result = engine
            .retry_session(&session_id)
            .await
            .expect("retry_session must succeed");
        assert_eq!(retry_result, success_text);

        // 6. Verify in-place update from Failed to Success without duplicate record
        let updated_history = engine.history();
        assert_eq!(updated_history.len(), 1);
        assert_eq!(updated_history[0].id, session_id);
        assert_eq!(updated_history[0].status, TranscriptionStatus::Success);
        assert_eq!(updated_history[0].transcript_text, success_text);

        // 7. Verify injector was called on retry
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(success_text));

        // 8. Error guards
        let non_existent = engine.retry_session("non-existent-id").await;
        assert!(matches!(
            non_existent,
            Err(DictationError::NoPreviousSession)
        ));

        // 9. Clear history
        engine.clear_history().expect("clear history");
        assert_eq!(engine.history().len(), 0);
    }
}
