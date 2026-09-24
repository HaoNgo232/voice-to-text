use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::Utc;
use uuid::Uuid;

use crate::audio::AudioBuffer;
use crate::error::StorageError;

/// Statistics representing cleaned up cache files and reclaimed disk space.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CacheStats {
    pub files_removed: usize,
    pub bytes_reclaimed: u64,
}

pub type PurgeStats = CacheStats;

/// Manages local audio buffer file caching and retention.
#[derive(Debug, Clone)]
pub struct AudioBufferStorage {
    audio_dir: PathBuf,
}

impl AudioBufferStorage {
    /// Creates a new `AudioBufferStorage` rooted under `<cache_dir>/audio_buffer/`.
    /// Creates the directory recursively if it does not already exist.
    pub fn new(cache_dir: impl AsRef<Path>) -> Result<Self, StorageError> {
        let audio_dir = cache_dir.as_ref().join("audio_buffer");
        fs::create_dir_all(&audio_dir)?;
        Ok(Self { audio_dir })
    }

    /// Returns the directory path where audio buffers are stored.
    pub fn audio_dir(&self) -> &Path {
        &self.audio_dir
    }

    /// Saves raw audio to `<cache_dir>/audio_buffer/<timestamp>_<uuid>.wav` prior to calling STT.
    /// Returns the generated session UUID and the absolute path to the saved file.
    pub fn save_audio(&self, audio: &AudioBuffer) -> Result<(String, PathBuf), StorageError> {
        let session_id = Uuid::new_v4().to_string();
        let path = self.save_audio_with_id(&session_id, audio)?;
        Ok((session_id, path))
    }

    /// Saves raw audio for a specific session ID.
    pub fn save_audio_with_id(
        &self,
        session_id: &str,
        audio: &AudioBuffer,
    ) -> Result<PathBuf, StorageError> {
        let timestamp = Utc::now().format("%Y%m%dT%H%M%SZ");
        let filename = format!("{}_{}.wav", timestamp, session_id);
        let target_path = self.audio_dir.join(filename);

        audio.save_wav_file(&target_path)?;
        Ok(target_path)
    }

    /// Loads an audio buffer from the given file path.
    pub fn load_audio(&self, path: impl AsRef<Path>) -> Result<AudioBuffer, StorageError> {
        let buffer = AudioBuffer::from_wav_file(path)?;
        Ok(buffer)
    }

    /// Immediately deletes all cached audio files in the audio buffer directory
    /// and returns the reclaimed byte count and number of removed files.
    pub fn purge_audio_cache(&self) -> Result<CacheStats, StorageError> {
        self.purge_expired(Duration::ZERO)
    }

    /// Scans and purges audio buffer files older than `max_age` (e.g. 24 hours).
    /// Returns the number of files removed and bytes reclaimed.
    pub fn purge_expired(&self, max_age: Duration) -> Result<PurgeStats, StorageError> {
        let mut stats = PurgeStats::default();

        if !self.audio_dir.exists() {
            return Ok(stats);
        }

        let now = SystemTime::now();
        let entries = fs::read_dir(&self.audio_dir)?;

        for entry in entries {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() {
                let is_audio = path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("wav") || ext.eq_ignore_ascii_case("flac")
                });

                if is_audio {
                    let metadata = entry.metadata()?;
                    let modified = metadata.modified().unwrap_or(now);
                    let age = now.duration_since(modified).unwrap_or(Duration::ZERO);

                    if age >= max_age {
                        let file_size = metadata.len();
                        if let Ok(()) = fs::remove_file(&path) {
                            stats.files_removed += 1;
                            stats.bytes_reclaimed += file_size;
                        }
                    }
                }
            }
        }

        Ok(stats)
    }

    /// Lists all `.wav` and `.flac` audio buffer files currently residing in the audio buffer directory.
    pub fn list_audio_files(&self) -> Result<Vec<PathBuf>, StorageError> {
        let mut files = Vec::new();
        if !self.audio_dir.exists() {
            return Ok(files);
        }

        for entry in fs::read_dir(&self.audio_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file()
                && path.extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("flac")
                })
            {
                files.push(path);
            }
        }
        files.sort();
        Ok(files)
    }

    /// Returns the session ID and path to the most recent audio buffer in the cache directory, if any.
    pub fn latest_cached_audio(&self) -> Result<Option<(String, PathBuf)>, StorageError> {
        let files = self.list_audio_files()?;
        if let Some(latest) = files.last() {
            let stem = latest
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let session_id = stem
                .split_once('_')
                .map(|(_, id)| id.to_string())
                .unwrap_or_else(|| stem.to_string());
            Ok(Some((session_id, latest.clone())))
        } else {
            Ok(None)
        }
    }

    #[deprecated(
        note = "use latest_cached_audio instead to adhere to CONTEXT.md domain terminology"
    )]
    pub fn latest_audio_file(&self) -> Result<Option<(String, PathBuf)>, StorageError> {
        self.latest_cached_audio()
    }

    /// Calculates total size in bytes of all cached audio buffer files.
    pub fn cache_size(&self) -> Result<u64, StorageError> {
        let mut total = 0;
        for path in self.list_audio_files()? {
            if let Ok(meta) = fs::metadata(path) {
                total += meta.len();
            }
        }
        Ok(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_buffer() -> AudioBuffer {
        AudioBuffer::new(16000, 1, vec![100, 200, 300, 400])
    }

    #[test]
    fn test_save_and_load_audio_buffer() {
        let dir = tempdir().expect("tempdir");
        let storage = AudioBufferStorage::new(dir.path()).expect("new storage");

        let buffer = sample_buffer();
        let (session_id, path) = storage.save_audio(&buffer).expect("save_audio");

        assert!(path.exists());
        assert!(path.to_string_lossy().contains(&session_id));
        assert!(path.to_string_lossy().ends_with(".wav"));

        let loaded = storage.load_audio(&path).expect("load_audio");
        assert_eq!(loaded.samples, buffer.samples);
        assert_eq!(loaded.sample_rate, buffer.sample_rate);
    }

    #[test]
    fn test_purge_audio_cache() {
        let dir = tempdir().expect("tempdir");
        let storage = AudioBufferStorage::new(dir.path()).expect("new storage");

        let buffer = sample_buffer();
        let (_, path1) = storage.save_audio(&buffer).expect("save 1");
        let (_, path2) = storage.save_audio(&buffer).expect("save 2");

        assert!(path1.exists());
        assert!(path2.exists());

        let stats = storage.purge_audio_cache().expect("purge_audio_cache");
        assert_eq!(stats.files_removed, 2);
        assert!(stats.bytes_reclaimed > 0);

        assert!(!path1.exists());
        assert!(!path2.exists());
        assert_eq!(storage.list_audio_files().unwrap().len(), 0);
    }

    #[test]
    fn test_purge_expired_files() {
        let dir = tempdir().expect("tempdir");
        let storage = AudioBufferStorage::new(dir.path()).expect("new storage");

        let buffer = sample_buffer();
        let (_, path_old) = storage.save_audio(&buffer).expect("save old");
        let (_, path_new) = storage.save_audio(&buffer).expect("save new");

        // Set path_old mtime to 25 hours ago
        let now = SystemTime::now();
        let past = now - Duration::from_secs(25 * 3600);
        let past_filetime = filetime::FileTime::from_system_time(past);
        filetime::set_file_mtime(&path_old, past_filetime).expect("set_file_mtime");

        // Purge files older than 24 hours
        let stats = storage
            .purge_expired(Duration::from_secs(24 * 3600))
            .expect("purge_expired");

        assert_eq!(stats.files_removed, 1);
        assert!(stats.bytes_reclaimed > 0);
        assert!(!path_old.exists());
        assert!(path_new.exists());
    }

    #[test]
    fn test_latest_cached_audio_and_flac_support() {
        let dir = tempdir().expect("tempdir");
        let storage = AudioBufferStorage::new(dir.path()).expect("new storage");

        assert_eq!(storage.latest_cached_audio().unwrap(), None);

        let buffer = sample_buffer();
        let (session_id_1, wav_path) = storage.save_audio(&buffer).expect("save wav");

        let (latest_id, latest_path) = storage
            .latest_cached_audio()
            .unwrap()
            .expect("must find latest");
        assert_eq!(latest_id, session_id_1);
        assert_eq!(latest_path, wav_path);

        // Create a flac buffer file with a later filename
        let flac_path = storage
            .audio_dir()
            .join("20991231T235959Z_custom-flac-session.flac");
        std::fs::write(&flac_path, b"dummy flac content").expect("write flac");

        let files = storage.list_audio_files().unwrap();
        assert_eq!(files.len(), 2);
        assert!(files.contains(&flac_path));

        let (latest_id_2, latest_path_2) = storage
            .latest_cached_audio()
            .unwrap()
            .expect("must find latest flac");
        assert_eq!(latest_id_2, "custom-flac-session");
        assert_eq!(latest_path_2, flac_path);
    }
}
