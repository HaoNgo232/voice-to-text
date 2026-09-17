use async_trait::async_trait;
use crate::error::InjectionError;

/// Core seam for text injection into active input fields across platforms.
#[async_trait]
pub trait TextInjector: Send + Sync {
    /// Injects the provided text into whichever input currently has cursor focus.
    async fn inject(&self, text: &str) -> Result<(), InjectionError>;
}
