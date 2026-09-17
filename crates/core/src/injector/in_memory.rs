use async_trait::async_trait;
use std::sync::{Arc, Mutex};

use crate::error::InjectionError;
use crate::injector::traits::TextInjector;

/// In-memory test double for `TextInjector` that records all injected texts deterministically
/// and optionally simulates injection errors.
#[derive(Debug, Clone, Default)]
pub struct InMemoryRecordingInjector {
    injected_texts: Arc<Mutex<Vec<String>>>,
    simulated_error: Arc<Mutex<Option<String>>>,
}

impl InMemoryRecordingInjector {
    /// Creates a new empty `InMemoryRecordingInjector`.
    pub fn new() -> Self {
        Self {
            injected_texts: Arc::new(Mutex::new(Vec::new())),
            simulated_error: Arc::new(Mutex::new(None)),
        }
    }

    /// Creates an `InMemoryRecordingInjector` configured to always fail with the given error message.
    pub fn with_error(error: impl Into<String>) -> Self {
        Self {
            injected_texts: Arc::new(Mutex::new(Vec::new())),
            simulated_error: Arc::new(Mutex::new(Some(error.into()))),
        }
    }

    /// Returns a copy of all strings injected so far.
    pub fn injected_texts(&self) -> Vec<String> {
        self.injected_texts.lock().expect("Mutex poisoned").clone()
    }

    /// Returns the most recent injected string, or `None` if no text has been injected yet.
    pub fn last_injected(&self) -> Option<String> {
        self.injected_texts
            .lock()
            .expect("Mutex poisoned")
            .last()
            .cloned()
    }

    /// Returns the total count of text injection events recorded.
    pub fn count(&self) -> usize {
        self.injected_texts.lock().expect("Mutex poisoned").len()
    }

    /// Clears all recorded text injections.
    pub fn clear(&self) {
        self.injected_texts.lock().expect("Mutex poisoned").clear();
    }

    /// Sets or clears the simulated error.
    pub fn set_error(&self, error: Option<String>) {
        let mut simulated = self.simulated_error.lock().expect("Mutex poisoned");
        *simulated = error;
    }
}

#[async_trait]
impl TextInjector for InMemoryRecordingInjector {
    async fn inject(&self, text: &str) -> Result<(), InjectionError> {
        let error_opt = self.simulated_error.lock().expect("Mutex poisoned").clone();

        if let Some(err) = error_opt {
            return Err(InjectionError::SimulationError(err));
        }

        self.injected_texts
            .lock()
            .expect("Mutex poisoned")
            .push(text.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_in_memory_injector_records_vietnamese_text() {
        let injector = InMemoryRecordingInjector::new();
        assert_eq!(injector.count(), 0);
        assert_eq!(injector.last_injected(), None);

        let sample_vietnamese = "Xin chào Việt Nam! Cà phê sữa đá thơm ngon.";
        injector
            .inject(sample_vietnamese)
            .await
            .expect("inject should succeed");

        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some(sample_vietnamese));
        assert_eq!(
            injector.injected_texts(),
            vec![sample_vietnamese.to_string()]
        );

        let second = "Trí tuệ nhân tạo và nhận dạng giọng nói.";
        injector
            .inject(second)
            .await
            .expect("inject second should succeed");

        assert_eq!(injector.count(), 2);
        assert_eq!(injector.last_injected().as_deref(), Some(second));
        assert_eq!(
            injector.injected_texts(),
            vec![sample_vietnamese.to_string(), second.to_string()]
        );

        injector.clear();
        assert_eq!(injector.count(), 0);
        assert_eq!(injector.last_injected(), None);
    }

    #[tokio::test]
    async fn test_in_memory_injector_simulates_errors() {
        let injector = InMemoryRecordingInjector::with_error("Clipboard locked by OS");
        let result = injector.inject("Thử nghiệm").await;

        assert!(
            matches!(result, Err(InjectionError::SimulationError(msg)) if msg == "Clipboard locked by OS")
        );
        assert_eq!(injector.count(), 0);

        // Recover from error
        injector.set_error(None);
        injector
            .inject("Thành công")
            .await
            .expect("Should succeed after clearing error");
        assert_eq!(injector.count(), 1);
        assert_eq!(injector.last_injected().as_deref(), Some("Thành công"));
    }
}
