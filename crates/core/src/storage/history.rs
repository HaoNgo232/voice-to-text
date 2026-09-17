use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::StorageError;

/// A single persistent transcript record in history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptRecord {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub duration_sec: f32,
    pub transcript_text: String,
    /// Path to local cached audio file if it exists, or None if expired / purged.
    pub audio_file_path: Option<PathBuf>,
}

impl TranscriptRecord {
    pub fn new(
        id: impl Into<String>,
        duration_sec: f32,
        transcript_text: impl Into<String>,
        audio_file_path: Option<PathBuf>,
    ) -> Self {
        Self {
            id: id.into(),
            timestamp: Utc::now(),
            duration_sec,
            transcript_text: transcript_text.into(),
            audio_file_path,
        }
    }
}

/// Persistent JSON store for transcription history records.
#[derive(Debug, Clone)]
pub struct TranscriptionHistoryStore {
    history_file: PathBuf,
    records: Vec<TranscriptRecord>,
}

impl TranscriptionHistoryStore {
    /// Loads the history store from the given JSON file path, or creates an empty one if not found.
    pub fn new(history_file: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let history_file = history_file.into();
        let records = if history_file.exists() {
            let bytes = fs::read(&history_file)?;
            if bytes.is_empty() {
                Vec::new()
            } else {
                let data = String::from_utf8_lossy(&bytes);
                match serde_json::from_str::<Vec<TranscriptRecord>>(&data) {
                    Ok(records) => records,
                    Err(e) => {
                        tracing::warn!(
                            "Failed to parse history store {:?}: {}. Starting with empty records.",
                            history_file,
                            e
                        );
                        Vec::new()
                    }
                }
            }
        } else {
            Vec::new()
        };

        Ok(Self {
            history_file,
            records,
        })
    }

    /// Appends a new transcript record and persists the updated history to disk.
    pub fn add_record(&mut self, record: TranscriptRecord) -> Result<(), StorageError> {
        self.records.push(record);
        self.save()?;
        Ok(())
    }

    /// Returns a slice of all recorded transcripts.
    pub fn records(&self) -> &[TranscriptRecord] {
        &self.records
    }

    /// Checks all records and sets `audio_file_path = None` for any files that no longer exist on disk.
    /// Preserves all transcript text and metadata indefinitely.
    pub fn sync_audio_status(&mut self) -> Result<usize, StorageError> {
        let mut invalidated_count = 0;

        for record in &mut self.records {
            if let Some(ref path) = record.audio_file_path {
                if !path.exists() {
                    record.audio_file_path = None;
                    invalidated_count += 1;
                }
            }
        }

        if invalidated_count > 0 {
            self.save()?;
        }

        Ok(invalidated_count)
    }

    /// Persists the history records to JSON file.
    pub fn save(&self) -> Result<(), StorageError> {
        if let Some(parent) = self.history_file.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&self.records)
            .map_err(|e| StorageError::Serialization(e.to_string()))?;
        fs::write(&self.history_file, json)?;
        Ok(())
    }

    /// Deletes a transcript record by ID and updates the persistent JSON file.
    pub fn delete_record(&mut self, id: &str) -> Result<bool, StorageError> {
        let prev_len = self.records.len();
        self.records.retain(|r| r.id != id);
        if self.records.len() != prev_len {
            self.save()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_history_store_persistence_and_audio_invalidation() {
        let dir = tempdir().expect("tempdir");
        let history_file = dir.path().join("history.json");
        let dummy_audio = dir.path().join("sample.wav");
        fs::write(&dummy_audio, b"RIFF dummy").expect("write dummy wav");

        let mut store = TranscriptionHistoryStore::new(&history_file).expect("new store");
        assert_eq!(store.records().len(), 0);

        let record = TranscriptRecord::new(
            "session-1",
            2.5,
            "Xin chào các bạn",
            Some(dummy_audio.clone()),
        );
        store.add_record(record).expect("add_record");

        assert_eq!(store.records().len(), 1);
        assert_eq!(store.records()[0].transcript_text, "Xin chào các bạn");
        assert_eq!(
            store.records()[0].audio_file_path,
            Some(dummy_audio.clone())
        );

        // Reload store from disk
        let mut reloaded = TranscriptionHistoryStore::new(&history_file).expect("reload store");
        assert_eq!(reloaded.records().len(), 1);
        assert_eq!(
            reloaded.records()[0].audio_file_path,
            Some(dummy_audio.clone())
        );

        // Delete the audio file (simulating retention purge or cache wipe)
        fs::remove_file(&dummy_audio).expect("remove audio");

        // Sync audio status
        let invalidated = reloaded.sync_audio_status().expect("sync status");
        assert_eq!(invalidated, 1);

        // Crucial test: transcript text is preserved permanently, while audio_file_path becomes None
        assert_eq!(reloaded.records().len(), 1);
        assert_eq!(reloaded.records()[0].transcript_text, "Xin chào các bạn");
        assert_eq!(reloaded.records()[0].audio_file_path, None);

        // Reload again to ensure state persisted
        let third = TranscriptionHistoryStore::new(&history_file).expect("reload third");
        assert_eq!(third.records()[0].audio_file_path, None);
        assert_eq!(third.records()[0].transcript_text, "Xin chào các bạn");
    }
}
