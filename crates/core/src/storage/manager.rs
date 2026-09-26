use std::path::{Path, PathBuf};
use std::time::Duration;

use super::audio::{AudioBufferStorage, CacheStats, PurgeStats};
use super::history::{TranscriptRecord, TranscriptionHistoryStore};
use crate::audio::AudioBuffer;
use crate::error::StorageError;

/// Unified manager orchestrating audio buffer file retention and transcription history.
#[derive(Debug, Clone)]
pub struct StorageManager {
    audio_storage: AudioBufferStorage,
    history_store: TranscriptionHistoryStore,
    cache_dir: PathBuf,
}

impl StorageManager {
    /// Creates a new StorageManager with audio buffers under `<cache_dir>/audio_buffer/`
    /// and history in `<cache_dir>/transcription_history.json`.
    pub fn new(cache_dir: impl AsRef<Path>) -> Result<Self, StorageError> {
        let cache_dir = cache_dir.as_ref().to_path_buf();
        let audio_storage = AudioBufferStorage::new(&cache_dir)?;
        let history_file = cache_dir.join("transcription_history.json");
        let history_store = TranscriptionHistoryStore::new(history_file)?;

        Ok(Self {
            audio_storage,
            history_store,
            cache_dir,
        })
    }

    /// Returns the cache root directory.
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Access the underlying audio buffer storage.
    pub fn audio_storage(&self) -> &AudioBufferStorage {
        &self.audio_storage
    }

    /// Access the underlying transcription history store.
    pub fn history_store(&self) -> &TranscriptionHistoryStore {
        &self.history_store
    }

    /// Saves raw audio buffer to disk prior to STT dispatch.
    pub fn save_audio(&self, audio: &AudioBuffer) -> Result<(String, PathBuf), StorageError> {
        self.audio_storage.save_audio(audio)
    }

    /// Saves raw audio buffer with an explicit session ID.
    pub fn save_audio_with_id(
        &self,
        session_id: &str,
        audio: &AudioBuffer,
    ) -> Result<PathBuf, StorageError> {
        self.audio_storage.save_audio_with_id(session_id, audio)
    }

    /// Reads an audio buffer from the given file path.
    pub fn load_audio(&self, path: impl AsRef<Path>) -> Result<AudioBuffer, StorageError> {
        self.audio_storage.load_audio(path)
    }

    /// Records a successful transcription into history and persists it to disk.
    pub fn record_success(
        &mut self,
        session_id: &str,
        audio_path: Option<PathBuf>,
        duration_sec: f32,
        transcript_text: &str,
    ) -> Result<TranscriptRecord, StorageError> {
        let record = TranscriptRecord::new(session_id, duration_sec, transcript_text, audio_path);
        self.history_store.add_record(record.clone())?;
        Ok(record)
    }

    /// Records a failed transcription into history and persists it to disk.
    pub fn record_failure(
        &mut self,
        session_id: &str,
        audio_path: Option<PathBuf>,
        duration_sec: f32,
        error_message: &str,
    ) -> Result<TranscriptRecord, StorageError> {
        let record =
            TranscriptRecord::new_failed(session_id, duration_sec, error_message, audio_path);
        self.history_store.add_record(record.clone())?;
        Ok(record)
    }

    /// Updates a transcript record in history to success with new transcript text.
    pub fn update_success(
        &mut self,
        session_id: &str,
        transcript_text: &str,
    ) -> Result<bool, StorageError> {
        self.history_store
            .update_record_success(session_id, transcript_text)
    }

    /// Immediately deletes all cached audio files, syncs history to decouple audio paths,
    /// and returns the reclaimed byte count and number of files removed.
    pub fn purge_audio_cache(&mut self) -> Result<CacheStats, StorageError> {
        let stats = self.audio_storage.purge_audio_cache()?;
        self.history_store.sync_audio_status()?;
        Ok(stats)
    }

    /// Purges audio files older than `max_age` (e.g. 24 hours), updates history records
    /// to reflect expired audio paths without losing text transcripts, and returns stats.
    pub fn purge_expired(&mut self, max_age: Duration) -> Result<PurgeStats, StorageError> {
        let stats = self.audio_storage.purge_expired(max_age)?;
        self.history_store.sync_audio_status()?;
        Ok(stats)
    }

    /// Returns all transcription history records.
    pub fn history(&self) -> Vec<TranscriptRecord> {
        self.history_store.records().to_vec()
    }

    /// Returns the session ID and path of the most recently saved audio buffer in disk cache, if any.
    pub fn latest_cached_audio(&self) -> Result<Option<(String, PathBuf)>, StorageError> {
        self.audio_storage.latest_cached_audio()
    }

    /// Synced alias for latest_cached_audio adhering to CONTEXT.md domain terminology.
    pub fn latest_audio_file(&self) -> Result<Option<(String, PathBuf)>, StorageError> {
        self.latest_cached_audio()
    }

    /// Calculates total size in bytes of all cached audio buffer files.
    pub fn cache_size(&self) -> Result<u64, StorageError> {
        self.audio_storage.cache_size()
    }

    /// Deletes a specific transcription history record and unlinks its audio buffer file if present.
    pub fn delete_history_record(&mut self, id: &str) -> Result<bool, StorageError> {
        if let Some(record) = self.history_store.records().iter().find(|r| r.id == id) {
            if let Some(ref path) = record.audio_file_path {
                if path.exists() {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        self.history_store.delete_record(id)
    }

    /// Clears all transcription history records and unlinks any cached audio files.
    pub fn clear_history(&mut self) -> Result<(), StorageError> {
        for record in self.history_store.records() {
            if let Some(ref path) = record.audio_file_path {
                if path.exists() {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        self.history_store.clear_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;
    use tempfile::tempdir;

    fn sample_buffer() -> AudioBuffer {
        AudioBuffer::new(16000, 1, vec![100, 200, 300, 400])
    }

    #[test]
    fn test_storage_manager_purge_and_retention_preserves_history() {
        let dir = tempdir().expect("tempdir");
        let mut manager = StorageManager::new(dir.path()).expect("new manager");

        let buffer = sample_buffer();
        let (session_id_1, path_1) = manager.save_audio(&buffer).expect("save 1");
        let (session_id_2, path_2) = manager.save_audio(&buffer).expect("save 2");

        // Record both in history
        manager
            .record_success(&session_id_1, Some(path_1.clone()), 0.5, "Đoạn 1")
            .expect("record 1");
        manager
            .record_success(&session_id_2, Some(path_2.clone()), 0.5, "Đoạn 2")
            .expect("record 2");

        assert_eq!(manager.history().len(), 2);
        assert_eq!(manager.history()[0].audio_file_path, Some(path_1.clone()));
        assert_eq!(manager.history()[1].audio_file_path, Some(path_2.clone()));

        // Make session 1 older than 24h
        let now = SystemTime::now();
        let past = now - Duration::from_secs(25 * 3600);
        filetime::set_file_mtime(&path_1, filetime::FileTime::from_system_time(past))
            .expect("set mtime");

        // Run purge_expired(24h)
        let stats = manager
            .purge_expired(Duration::from_secs(24 * 3600))
            .expect("purge expired");
        assert_eq!(stats.files_removed, 1);
        assert!(!path_1.exists());
        assert!(path_2.exists());

        // Check history: session 1 transcript text remains intact, audio_file_path is None!
        let hist = manager.history();
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].transcript_text, "Đoạn 1");
        assert_eq!(hist[0].audio_file_path, None);
        assert_eq!(hist[1].transcript_text, "Đoạn 2");
        assert_eq!(hist[1].audio_file_path, Some(path_2.clone()));

        // Now run full purge_audio_cache()
        let purge_stats = manager.purge_audio_cache().expect("purge cache");
        assert_eq!(purge_stats.files_removed, 1);
        assert!(!path_2.exists());

        // Check history: both texts remain intact, both audio_file_path are None!
        let hist_after = manager.history();
        assert_eq!(hist_after.len(), 2);
        assert_eq!(hist_after[0].transcript_text, "Đoạn 1");
        assert_eq!(hist_after[0].audio_file_path, None);
        assert_eq!(hist_after[1].transcript_text, "Đoạn 2");
        assert_eq!(hist_after[1].audio_file_path, None);
    }

    #[test]
    fn test_storage_manager_load_audio_wav() {
        let dir = tempdir().expect("tempdir");
        let manager = StorageManager::new(dir.path()).expect("new manager");

        // 16kHz mono audio with 16000 samples
        let samples: Vec<i16> = (0..16000)
            .map(|i| ((i as f32 * 0.05).sin() * 15000.0) as i16)
            .collect();
        let expected_buffer = AudioBuffer::new(16000, 1, samples);

        let wav_path = dir.path().join("session_test.wav");
        expected_buffer.save_wav_file(&wav_path).expect("save wav");

        // Load WAV via StorageManager
        let loaded_wav = manager.load_audio(&wav_path).expect("load wav");
        assert_eq!(loaded_wav, expected_buffer);
    }

    #[test]
    fn test_storage_manager_failure_update_success_and_clear_history() {
        let dir = tempdir().expect("tempdir");
        let mut manager = StorageManager::new(dir.path()).expect("new manager");

        let buffer = sample_buffer();
        let (session_id, path) = manager.save_audio(&buffer).expect("save audio");
        assert!(path.exists());

        // Record failure
        let failed_record = manager
            .record_failure(
                &session_id,
                Some(path.clone()),
                0.25,
                "API rate limit reached (HTTP 429)",
            )
            .expect("record failure");
        assert_eq!(
            failed_record.status,
            super::super::history::TranscriptionStatus::Failed {
                error_message: "API rate limit reached (HTTP 429)".to_string()
            }
        );

        let hist = manager.history();
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].id, session_id);
        assert_eq!(
            hist[0].status,
            super::super::history::TranscriptionStatus::Failed {
                error_message: "API rate limit reached (HTTP 429)".to_string()
            }
        );

        // Update in place to success
        let ok = manager
            .update_success(&session_id, "Nội dung thử lại đã thành công")
            .expect("update success");
        assert!(ok);

        let hist_updated = manager.history();
        assert_eq!(hist_updated.len(), 1);
        assert_eq!(
            hist_updated[0].status,
            super::super::history::TranscriptionStatus::Success
        );
        assert_eq!(
            hist_updated[0].transcript_text,
            "Nội dung thử lại đã thành công"
        );
        assert_eq!(hist_updated[0].audio_file_path, Some(path.clone()));

        // Clear history: both history store and audio file should be removed
        manager.clear_history().expect("clear history");
        assert_eq!(manager.history().len(), 0);
        assert!(!path.exists());
    }
}
