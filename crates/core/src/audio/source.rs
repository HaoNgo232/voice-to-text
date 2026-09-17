use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat};

use super::buffer::AudioBuffer;
use crate::error::AudioError;

/// Seam for audio input providers (microphone stream or canned test fixture).
pub trait AudioSource: Send + Sync {
    /// Starts capturing or reading audio.
    fn start(&mut self) -> Result<(), AudioError>;

    /// Stops capturing and returns an AudioBuffer standardized to 16kHz mono.
    fn stop(&mut self) -> Result<AudioBuffer, AudioError>;

    /// Returns true if currently capturing.
    fn is_recording(&self) -> bool;
}

/// Deterministic audio source that replays audio from a WAV file or buffer.
/// Used for integration tests, benchmarks, and regression tests.
pub struct WavFileAudioSource {
    buffer: AudioBuffer,
    recording: bool,
}

impl WavFileAudioSource {
    pub fn new(buffer: AudioBuffer) -> Self {
        Self {
            buffer: buffer.to_16k_mono(),
            recording: false,
        }
    }

    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, AudioError> {
        let buffer = AudioBuffer::from_wav_file(path)?;
        Ok(Self::new(buffer))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, AudioError> {
        let buffer = AudioBuffer::from_wav_bytes(bytes)?;
        Ok(Self::new(buffer))
    }
}

impl AudioSource for WavFileAudioSource {
    fn start(&mut self) -> Result<(), AudioError> {
        self.recording = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, AudioError> {
        self.recording = false;
        Ok(self.buffer.clone())
    }

    fn is_recording(&self) -> bool {
        self.recording
    }
}

/// Real microphone audio capture using `cpal`.
/// Uses a dedicated audio worker thread so that non-Send cpal Streams on ALSA/Linux
/// are safely isolated and managed entirely within the recording thread.
pub struct CpalAudioSource {
    recording: Arc<AtomicBool>,
    collected_samples: Arc<Mutex<Vec<i16>>>,
    stop_tx: Option<Sender<()>>,
    worker_handle: Option<JoinHandle<Result<(), String>>>,
    sample_rate: Arc<AtomicU32>,
    channels: Arc<AtomicU16>,
}

impl Default for CpalAudioSource {
    fn default() -> Self {
        Self::new()
    }
}

impl CpalAudioSource {
    pub fn new() -> Self {
        Self {
            recording: Arc::new(AtomicBool::new(false)),
            collected_samples: Arc::new(Mutex::new(Vec::new())),
            stop_tx: None,
            worker_handle: None,
            sample_rate: Arc::new(AtomicU32::new(0)),
            channels: Arc::new(AtomicU16::new(0)),
        }
    }
}

impl AudioSource for CpalAudioSource {
    fn start(&mut self) -> Result<(), AudioError> {
        if self.recording.load(Ordering::SeqCst) {
            return Ok(());
        }

        let (stop_tx, stop_rx) = channel::<()>();
        let (init_tx, init_rx) = channel::<Result<(), AudioError>>();

        let recording = self.recording.clone();
        let samples_buffer = Arc::new(Mutex::new(Vec::new()));
        self.collected_samples = samples_buffer.clone();

        let sample_rate_arc = self.sample_rate.clone();
        let channels_arc = self.channels.clone();

        let handle = std::thread::spawn(move || -> Result<(), String> {
            let host = cpal::default_host();
            let device = match host.default_input_device() {
                Some(d) => d,
                None => {
                    let _ = init_tx.send(Err(AudioError::DeviceUnavailable(
                        "No default input device found".to_string(),
                    )));
                    return Err("No default input device found".to_string());
                }
            };

            let config = match device.default_input_config() {
                Ok(c) => c,
                Err(e) => {
                    let _ = init_tx.send(Err(AudioError::DeviceUnavailable(e.to_string())));
                    return Err(e.to_string());
                }
            };

            let sample_rate = config.sample_rate().0;
            let channels = config.channels();
            let sample_format = config.sample_format();

            sample_rate_arc.store(sample_rate, Ordering::SeqCst);
            channels_arc.store(channels, Ordering::SeqCst);

            recording.store(true, Ordering::SeqCst);
            let flag = recording.clone();
            let buf = samples_buffer.clone();

            let err_fn = |err| {
                tracing::error!("An error occurred on the audio input stream: {}", err);
            };

            let stream = match sample_format {
                SampleFormat::F32 => device.build_input_stream(
                    &config.into(),
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        if !flag.load(Ordering::SeqCst) {
                            return;
                        }
                        if let Ok(mut lock) = buf.lock() {
                            for &sample in data {
                                let sample_i16 =
                                    (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
                                lock.push(sample_i16);
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => device.build_input_stream(
                    &config.into(),
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        if !flag.load(Ordering::SeqCst) {
                            return;
                        }
                        if let Ok(mut lock) = buf.lock() {
                            lock.extend_from_slice(data);
                        }
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::U16 => device.build_input_stream(
                    &config.into(),
                    move |data: &[u16], _: &cpal::InputCallbackInfo| {
                        if !flag.load(Ordering::SeqCst) {
                            return;
                        }
                        if let Ok(mut lock) = buf.lock() {
                            for &sample in data {
                                let sample_i16 = sample.to_sample::<i16>();
                                lock.push(sample_i16);
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                other => {
                    let _ =
                        init_tx.send(Err(AudioError::UnsupportedFormat(format!("{:?}", other))));
                    return Err(format!("Unsupported format: {:?}", other));
                }
            };

            let stream = match stream {
                Ok(s) => s,
                Err(e) => {
                    let _ = init_tx.send(Err(AudioError::StreamError(e.to_string())));
                    return Err(e.to_string());
                }
            };

            if let Err(e) = stream.play() {
                let _ = init_tx.send(Err(AudioError::StreamError(e.to_string())));
                return Err(e.to_string());
            }

            // Successfully started stream
            let _ = init_tx.send(Ok(()));

            // Wait until stop signal is received
            let _ = stop_rx.recv();

            // Explicitly drop stream inside the thread where it was allocated
            drop(stream);

            Ok(())
        });

        match init_rx.recv() {
            Ok(Ok(())) => {
                self.stop_tx = Some(stop_tx);
                self.worker_handle = Some(handle);
                Ok(())
            }
            Ok(Err(e)) => {
                self.recording.store(false, Ordering::SeqCst);
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                self.recording.store(false, Ordering::SeqCst);
                let _ = handle.join();
                Err(AudioError::StreamError(
                    "Audio initialization thread disconnected".to_string(),
                ))
            }
        }
    }

    fn stop(&mut self) -> Result<AudioBuffer, AudioError> {
        self.recording.store(false, Ordering::SeqCst);

        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }

        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }

        let samples = {
            let mut lock = self
                .collected_samples
                .lock()
                .map_err(|_| AudioError::StreamError("Mutex poisoned".to_string()))?;
            std::mem::take(&mut *lock)
        };

        if samples.is_empty() {
            return Err(AudioError::EmptyBuffer);
        }

        let sample_rate = self.sample_rate.load(Ordering::SeqCst);
        let channels = self.channels.load(Ordering::SeqCst);

        let raw_buffer = AudioBuffer::new(sample_rate, channels, samples);
        Ok(raw_buffer.to_16k_mono())
    }

    fn is_recording(&self) -> bool {
        self.recording.load(Ordering::SeqCst)
    }
}
