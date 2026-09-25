use thiserror::Error;

#[derive(Error, Debug)]
pub enum AudioError {
    #[error("Audio device unavailable: {0}")]
    DeviceUnavailable(String),

    #[error("Audio stream error: {0}")]
    StreamError(String),

    #[error("Unsupported audio format: {0}")]
    UnsupportedFormat(String),

    #[error("WAV encoding error: {0}")]
    WavEncodeError(String),

    #[error("WAV decoding error: {0}")]
    WavDecodeError(String),

    #[error("FLAC encoding error: {0}")]
    FlacEncodeError(String),

    #[error("FLAC decoding error: {0}")]
    FlacDecodeError(String),

    #[error("Opus encoding error: {0}")]
    OpusEncodeError(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Audio buffer is empty")]
    EmptyBuffer,
}

#[derive(Error, Debug)]
pub enum RecognizerError {
    #[error(
        "Groq API key is missing. Set GROQ_API_KEY environment variable or provide it in config."
    )]
    ApiKeyMissing,

    #[error("HTTP client error: {0}")]
    HttpError(String),

    #[error("Speech recognition API error (HTTP {status}): {message}")]
    ApiError { status: u16, message: String },

    #[error("Serialization / parsing error: {0}")]
    SerializationError(String),

    #[error("Audio encoding error: {0}")]
    AudioEncodingError(String),

    #[error("Simulated recognizer error: {0}")]
    SimulationError(String),
}

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Audio error: {0}")]
    Audio(#[from] AudioError),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Metadata error: {0}")]
    MetadataError(String),
}

#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum InjectionError {
    #[error("Clipboard access error: {0}")]
    Clipboard(String),

    #[error("Key simulation error: {0}")]
    KeySimulation(String),

    #[error("Clipboard restore error: {0}")]
    Restore(String),

    #[error("Simulated injection error: {0}")]
    SimulationError(String),

    #[error("Android accessibility node not found: {0}")]
    AccessibilityNodeNotFound(String),

    #[error("Android accessibility node is not editable: {0}")]
    AccessibilityNodeNotEditable(String),

    #[error("Android accessibility action failed: {0}")]
    AccessibilityActionFailed(String),

    #[error("Android accessibility bridge error: {0}")]
    AccessibilityBridge(String),

    #[error("No active Android InputConnection")]
    NoActiveInputConnection,

    #[error("Android IME InputConnection error: {0}")]
    InputConnectionFailed(String),
}

#[derive(Error, Debug)]
pub enum DictationError {
    #[error("Audio error: {0}")]
    Audio(#[from] AudioError),

    #[error("Speech recognition error: {0}")]
    Recognizer(#[from] RecognizerError),

    #[error("Storage error: {0}")]
    Storage(#[from] StorageError),

    #[error("Text injection error: {0}")]
    Injection(#[from] InjectionError),

    #[error("No audio was captured")]
    NoAudioCaptured,

    #[error("No previous audio session available to retry")]
    NoPreviousSession,

    #[error("Dictation session is already recording")]
    AlreadyRecording,

    #[error("Dictation session is not currently recording")]
    NotRecording,
}
