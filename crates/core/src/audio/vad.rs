use super::buffer::AudioBuffer;

/// Configuration for `VadChunker`.
#[derive(Debug, Clone, PartialEq)]
pub struct VadConfig {
    /// Audio sample rate in Hz (default: 16000).
    pub sample_rate: u32,
    /// VAD analysis frame size in samples (default: 160 = 10ms at 16kHz).
    pub frame_size: usize,
    /// Minimum accumulated audio duration before silence splitting is considered (default: 10.0s).
    pub min_chunk_duration_sec: f32,
    /// Maximum accumulated audio duration target for silence splitting (default: 22.0s).
    pub max_chunk_duration_sec: f32,
    /// Unbroken speech fallback threshold triggering energy-trough split (default: 24.0s).
    pub hard_split_duration_sec: f32,
    /// Start of search window for energy-trough fallback (default: 18.0s).
    pub trough_search_start_sec: f32,
    /// Silence pause duration required to trigger a valley cut on speech resumption (default: 0.35s = 350ms).
    pub min_silence_duration_sec: f32,
    /// Generous silence pause duration triggering cut during continuous silence (default: 0.6s = 600ms).
    pub max_silence_duration_sec: f32,
    /// Energy threshold in dBFS below which audio is classified as silence (default: -40.0 dBFS).
    pub silence_threshold_dbfs: f32,
    /// Cosine fade duration applied to energy-trough cut boundaries (default: 0.02s = 20ms).
    pub fade_duration_sec: f32,
    /// Rolling window size for energy trough search (default: 0.05s = 50ms).
    pub trough_window_sec: f32,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            sample_rate: 16000,
            frame_size: 160,
            min_chunk_duration_sec: 10.0,
            max_chunk_duration_sec: 22.0,
            hard_split_duration_sec: 24.0,
            trough_search_start_sec: 18.0,
            min_silence_duration_sec: 0.35,
            max_silence_duration_sec: 0.6,
            silence_threshold_dbfs: -40.0,
            fade_duration_sec: 0.02,
            trough_window_sec: 0.05,
        }
    }
}

/// Represents an audio chunk emitted by `VadChunker`.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioChunk {
    /// Monotonically increasing sequence index (0, 1, 2...).
    pub chunk_index: usize,
    /// Clean 16kHz mono audio buffer.
    pub buffer: AudioBuffer,
    /// Indicates whether this is the final chunk of a dictation session.
    pub is_final_chunk: bool,
}

impl AudioChunk {
    /// Creates a new `AudioChunk`.
    pub fn new(chunk_index: usize, buffer: AudioBuffer, is_final_chunk: bool) -> Self {
        Self {
            chunk_index,
            buffer,
            is_final_chunk,
        }
    }

    /// Returns the chunk duration in seconds from the underlying buffer.
    pub fn duration_seconds(&self) -> f32 {
        self.buffer.duration_seconds()
    }

    /// Returns a reference to the chunk's raw PCM samples.
    pub fn samples(&self) -> &[i16] {
        &self.buffer.samples
    }
}

/// Computes the Root Mean Square (RMS) energy of a slice of 16-bit PCM samples in dBFS.
/// Returns -100.0 dBFS for empty or digital zero signals.
pub(crate) fn compute_frame_rms_dbfs(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return -100.0;
    }
    let mut sum_sq = 0.0f64;
    for &s in samples {
        let norm = s as f64 / 32768.0;
        sum_sq += norm * norm;
    }
    let rms = (sum_sq / samples.len() as f64).sqrt();
    if rms < 1e-7 {
        return -100.0;
    }
    (20.0 * rms.log10()) as f32
}

/// Helper to apply a cosine fade curve (in or out) to a slice of 16-bit PCM samples.
fn apply_cosine_fade(samples: &mut [i16], fade_in: bool) {
    let count = samples.len();
    if count == 0 {
        return;
    }
    for (k, sample) in samples.iter_mut().enumerate() {
        let factor = if fade_in {
            let t = k as f64 / count as f64;
            (0.5 * std::f64::consts::PI * t).sin()
        } else {
            let t = (k + 1) as f64 / count as f64;
            (0.5 * std::f64::consts::PI * t).cos()
        };
        *sample = (*sample as f64 * factor)
            .round()
            .clamp(i16::MIN as f64, i16::MAX as f64) as i16;
    }
}

/// Applies a cosine fade-out to the trailing samples of a buffer.
pub(crate) fn apply_cosine_fade_out(samples: &mut [i16], fade_samples: usize) {
    let count = fade_samples.min(samples.len());
    if count > 0 {
        let start_idx = samples.len() - count;
        apply_cosine_fade(&mut samples[start_idx..], false);
    }
}

/// Applies a cosine fade-in to the leading samples of a buffer.
pub(crate) fn apply_cosine_fade_in(samples: &mut [i16], fade_samples: usize) {
    let count = fade_samples.min(samples.len());
    if count > 0 {
        apply_cosine_fade(&mut samples[..count], true);
    }
}

/// Pure-Rust Voice Activity Detection (VAD) chunker with zero acoustic overlap
/// and energy-trough fallback splitting.
#[derive(Debug, Clone)]
pub struct VadChunker {
    config: VadConfig,
    buffer: Vec<i16>,
    analyzed_samples: usize,
    silence_start_sample: Option<usize>,
    noise_floor_dbfs: f32,
    chunk_index: usize,
}

impl VadChunker {
    /// Creates a new `VadChunker` with custom configuration.
    pub fn new(config: VadConfig) -> Self {
        Self {
            config,
            buffer: Vec::new(),
            analyzed_samples: 0,
            silence_start_sample: None,
            noise_floor_dbfs: -60.0,
            chunk_index: 0,
        }
    }

    /// Creates a new `VadChunker` with default configuration.
    pub fn with_default_config() -> Self {
        Self::new(VadConfig::default())
    }

    /// Returns the configuration currently in use.
    pub fn config(&self) -> &VadConfig {
        &self.config
    }

    /// Returns the current duration in seconds of accumulated audio in the buffer.
    pub fn buffered_duration_sec(&self) -> f32 {
        if self.config.sample_rate == 0 {
            return 0.0;
        }
        self.buffer.len() as f32 / self.config.sample_rate as f32
    }

    /// Returns true if there are no samples currently buffered.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Resets all internal state and clears buffers.
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.analyzed_samples = 0;
        self.silence_start_sample = None;
        self.noise_floor_dbfs = -60.0;
        self.chunk_index = 0;
    }

    /// Estimates voice activity probability for a frame given its energy in dBFS.
    ///
    /// Incorporates the adaptive noise floor and silence threshold. Returns values
    /// strictly below 0.3 for silence frames (at or below `silence_threshold_dbfs` or
    /// within 3 dB of the noise floor).
    pub fn frame_speech_probability(&self, dbfs: f32) -> f32 {
        let floor = self.noise_floor_dbfs + 3.0;
        let ceiling = self.config.silence_threshold_dbfs + 10.0;
        let threshold = self.config.silence_threshold_dbfs;

        if dbfs <= floor {
            return 0.0;
        }

        if dbfs <= threshold {
            if threshold <= floor {
                return 0.0;
            }
            let ratio = (dbfs - floor) / (threshold - floor);
            return (ratio * 0.29).clamp(0.0, 0.29);
        }

        if dbfs >= ceiling {
            return 1.0;
        }

        if ceiling <= threshold {
            return 1.0;
        }

        let ratio = (dbfs - threshold) / (ceiling - threshold);
        (0.3 + 0.7 * ratio).clamp(0.3, 1.0)
    }

    /// Pushes incoming 16kHz mono `i16` PCM samples into the stream processor.
    ///
    /// Slices audio into chunks when:
    /// 1. Natural Pause: Accumulated audio $\ge 10\text{s}$ and silence valley $\ge 350\text{ms}$ is detected.
    ///    Slices strictly at the midpoint of the silence valley with 0ms overlap when speech resumes,
    ///    when silence persists past `max_silence_duration_sec` (600ms), or when reaching `max_chunk_duration_sec` (22s).
    /// 2. Unbroken Speech: Audio reaches `hard_split_duration_sec` (24.0s) without a detected pause.
    ///    Slices at the global minimum energy trough in the 18.0s–24.0s window with 20ms cosine fade.
    pub fn push_samples(&mut self, samples: &[i16]) -> Vec<AudioChunk> {
        self.buffer.extend_from_slice(samples);
        let mut chunks = Vec::new();

        while self.analyzed_samples + self.config.frame_size <= self.buffer.len() {
            let frame_start = self.analyzed_samples;
            let frame_end = frame_start + self.config.frame_size;
            let dbfs = compute_frame_rms_dbfs(&self.buffer[frame_start..frame_end]);

            // Update adaptive noise floor
            if dbfs < self.noise_floor_dbfs {
                self.noise_floor_dbfs = 0.95 * self.noise_floor_dbfs + 0.05 * dbfs;
            } else if dbfs <= self.config.silence_threshold_dbfs {
                self.noise_floor_dbfs = 0.999 * self.noise_floor_dbfs + 0.001 * dbfs;
            }

            let p_speech = self.frame_speech_probability(dbfs);
            let is_silence = p_speech < 0.3;

            self.analyzed_samples = frame_end;

            if !is_silence {
                // Speech resumed or is continuing
                if let Some(silence_start) = self.silence_start_sample.take() {
                    let silence_samples = frame_start - silence_start;
                    let silence_sec = silence_samples as f32 / self.config.sample_rate as f32;
                    let accumulated_before_silence =
                        silence_start as f32 / self.config.sample_rate as f32;

                    if accumulated_before_silence >= self.config.min_chunk_duration_sec
                        && silence_sec >= self.config.min_silence_duration_sec
                    {
                        // Sliced precisely at the midpoint of the completed silence valley
                        let slice_point = silence_start + silence_samples / 2;
                        let chunk_samples = self.buffer[..slice_point].to_vec();
                        self.buffer.drain(..slice_point);

                        self.analyzed_samples = self.analyzed_samples.saturating_sub(slice_point);
                        self.silence_start_sample = None;

                        let chunk = AudioChunk::new(
                            self.chunk_index,
                            AudioBuffer::new(self.config.sample_rate, 1, chunk_samples),
                            false,
                        );
                        self.chunk_index += 1;
                        chunks.push(chunk);
                        continue;
                    }
                }
            } else {
                // Silence frame
                if self.silence_start_sample.is_none() {
                    self.silence_start_sample = Some(frame_start);
                }

                let silence_start = self.silence_start_sample.unwrap();
                let silence_samples = self.analyzed_samples - silence_start;
                let silence_sec = silence_samples as f32 / self.config.sample_rate as f32;
                let accumulated_before_silence =
                    silence_start as f32 / self.config.sample_rate as f32;
                let current_accumulated_sec =
                    self.buffer.len() as f32 / self.config.sample_rate as f32;

                // Case 1A: Silence persists past generous pause threshold (e.g. 600ms)
                if accumulated_before_silence >= self.config.min_chunk_duration_sec
                    && silence_sec >= self.config.max_silence_duration_sec
                {
                    let slice_point = silence_start + silence_samples / 2;
                    let chunk_samples = self.buffer[..slice_point].to_vec();
                    self.buffer.drain(..slice_point);

                    self.analyzed_samples = self.analyzed_samples.saturating_sub(slice_point);
                    self.silence_start_sample = Some(0);

                    let chunk = AudioChunk::new(
                        self.chunk_index,
                        AudioBuffer::new(self.config.sample_rate, 1, chunk_samples),
                        false,
                    );
                    self.chunk_index += 1;
                    chunks.push(chunk);
                    continue;
                }

                // Case 1B: Audio reaches max_chunk_duration_sec (22s) during a detected pause (>= 350ms)
                if current_accumulated_sec >= self.config.max_chunk_duration_sec
                    && accumulated_before_silence >= self.config.min_chunk_duration_sec
                    && silence_sec >= self.config.min_silence_duration_sec
                {
                    let slice_point = silence_start + silence_samples / 2;
                    let chunk_samples = self.buffer[..slice_point].to_vec();
                    self.buffer.drain(..slice_point);

                    self.analyzed_samples = self.analyzed_samples.saturating_sub(slice_point);
                    self.silence_start_sample = Some(0);

                    let chunk = AudioChunk::new(
                        self.chunk_index,
                        AudioBuffer::new(self.config.sample_rate, 1, chunk_samples),
                        false,
                    );
                    self.chunk_index += 1;
                    chunks.push(chunk);
                    continue;
                }
            }

            let current_accumulated_sec = self.buffer.len() as f32 / self.config.sample_rate as f32;

            // Condition 2: Unbroken speech reaches hard_split_duration_sec (24.0s)
            if current_accumulated_sec >= self.config.hard_split_duration_sec {
                let slice_point = self.find_energy_trough_slice_point();
                let fade_samples =
                    (self.config.fade_duration_sec * self.config.sample_rate as f32) as usize;

                let mut chunk_samples = self.buffer[..slice_point].to_vec();
                apply_cosine_fade_out(&mut chunk_samples, fade_samples);

                self.buffer.drain(..slice_point);
                apply_cosine_fade_in(&mut self.buffer, fade_samples);

                self.analyzed_samples = self.analyzed_samples.saturating_sub(slice_point);
                self.silence_start_sample = None;

                let chunk = AudioChunk::new(
                    self.chunk_index,
                    AudioBuffer::new(self.config.sample_rate, 1, chunk_samples),
                    false,
                );
                self.chunk_index += 1;
                chunks.push(chunk);
            }
        }

        chunks
    }

    /// Flushes any remaining buffered samples when dictation session concludes.
    ///
    /// Returns `Some(AudioChunk)` marked with `is_final_chunk = true`, or `None`
    /// if the buffer is empty.
    pub fn finalize(&mut self) -> Option<AudioChunk> {
        if self.buffer.is_empty() {
            return None;
        }

        let remaining = std::mem::take(&mut self.buffer);
        self.analyzed_samples = 0;
        self.silence_start_sample = None;

        let chunk = AudioChunk::new(
            self.chunk_index,
            AudioBuffer::new(self.config.sample_rate, 1, remaining),
            true,
        );
        self.chunk_index += 1;
        Some(chunk)
    }

    /// Identifies the midpoint of the minimum energy trough within the search window [18.0s, 24.0s].
    fn find_energy_trough_slice_point(&self) -> usize {
        let start_sample =
            (self.config.trough_search_start_sec * self.config.sample_rate as f32) as usize;
        let hard_split_samples =
            (self.config.hard_split_duration_sec * self.config.sample_rate as f32) as usize;
        let window_samples =
            (self.config.trough_window_sec * self.config.sample_rate as f32) as usize;
        let end_sample = self.buffer.len().min(hard_split_samples);

        if end_sample <= start_sample + window_samples {
            return (start_sample + end_sample) / 2;
        }

        let mut sum_sq: f64 = self.buffer[start_sample..start_sample + window_samples]
            .iter()
            .map(|&s| {
                let n = s as f64 / 32768.0;
                n * n
            })
            .sum();

        let mut min_sum_sq = sum_sq;
        let mut best_i = start_sample;

        for i in (start_sample + 1)..=(end_sample - window_samples) {
            let prev = self.buffer[i - 1] as f64 / 32768.0;
            let curr = self.buffer[i + window_samples - 1] as f64 / 32768.0;
            sum_sq += curr * curr - prev * prev;
            if sum_sq < 0.0 {
                sum_sq = 0.0;
            }
            if sum_sq < min_sum_sq {
                min_sum_sq = sum_sq;
                best_i = i;
            }
        }

        best_i + window_samples / 2
    }
}

impl Default for VadChunker {
    fn default() -> Self {
        Self::with_default_config()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper to generate a sine wave audio buffer at 16kHz mono.
    fn generate_sine_pcm(duration_sec: f32, freq_hz: f32, amplitude: f32) -> Vec<i16> {
        let sample_rate = 16000;
        let total_samples = (duration_sec * sample_rate as f32) as usize;
        (0..total_samples)
            .map(|i| {
                let t = i as f32 / sample_rate as f32;
                ((2.0 * std::f32::consts::PI * freq_hz * t).sin() * amplitude) as i16
            })
            .collect()
    }

    /// Helper to generate digital silence (zeros).
    fn generate_silence_pcm(duration_sec: f32) -> Vec<i16> {
        let sample_rate = 16000;
        let total_samples = (duration_sec * sample_rate as f32) as usize;
        vec![0i16; total_samples]
    }

    #[test]
    fn test_silence_midpoint_cut_zero_overlap() {
        let mut chunker = VadChunker::with_default_config();

        // 10.0s speech + 0.5s silence valley + 1.0s speech (total 11.5s)
        let speech1 = generate_sine_pcm(10.0, 440.0, 8000.0);
        let silence = generate_silence_pcm(0.5);
        let speech2 = generate_sine_pcm(1.0, 440.0, 8000.0);

        let mut all_samples = speech1;
        all_samples.extend_from_slice(&silence);
        all_samples.extend_from_slice(&speech2);

        // Push in 100ms frames to simulate streaming
        let mut emitted = Vec::new();
        for chunk in all_samples.chunks(1600) {
            emitted.extend(chunker.push_samples(chunk));
        }

        // Exactly one chunk should be emitted when speech resumes after the 0.5s silence
        assert_eq!(
            emitted.len(),
            1,
            "Expected 1 chunk emitted on speech resumption"
        );
        let chunk0 = &emitted[0];
        assert_eq!(chunk0.chunk_index, 0);
        assert!(!chunk0.is_final_chunk);

        // Midpoint slicing: silence valley [10.0s, 10.5s).
        // Midpoint is 10.0s + 250ms = 10.25s.
        assert!(
            (chunk0.duration_seconds() - 10.25).abs() < 0.05,
            "Chunk duration should be ~10.25s, got {}",
            chunk0.duration_seconds()
        );

        // Finalize flushes the remaining audio as the final chunk
        let chunk1 = chunker.finalize().expect("Final chunk should be present");
        assert_eq!(chunk1.chunk_index, 1);
        assert!(chunk1.is_final_chunk);

        // Crucial requirement: 0ms acoustic overlap.
        // Concatenating Chunk 0 and Chunk 1 must exactly equal original samples!
        let mut concatenated = chunk0.samples().to_vec();
        concatenated.extend_from_slice(chunk1.samples());

        assert_eq!(
            concatenated.len(),
            all_samples.len(),
            "Total concatenated length must match original input length"
        );
        assert_eq!(
            concatenated, all_samples,
            "Strict 0ms overlap: concatenated samples must match original audio bit-for-bit"
        );
    }

    #[test]
    fn test_silence_persisting_past_generous_pause_threshold() {
        let mut chunker = VadChunker::with_default_config();

        // 10.0s speech + 0.8s silence (exceeds 600ms pause threshold)
        let speech = generate_sine_pcm(10.0, 440.0, 8000.0);
        let silence = generate_silence_pcm(0.8);

        let mut all_samples = speech;
        all_samples.extend_from_slice(&silence);

        let mut emitted = Vec::new();
        for chunk in all_samples.chunks(1600) {
            emitted.extend(chunker.push_samples(chunk));
        }

        assert_eq!(
            emitted.len(),
            1,
            "Expected 1 chunk emitted when silence reaches 600ms"
        );
        let chunk0 = &emitted[0];
        // At 600ms silence (10.6s), cut at midpoint: 10.0s + 300ms = 10.3s
        assert!(
            (chunk0.duration_seconds() - 10.3).abs() < 0.05,
            "Chunk duration should be ~10.3s, got {}",
            chunk0.duration_seconds()
        );

        let chunk1 = chunker.finalize().expect("Final chunk should be present");
        let mut concatenated = chunk0.samples().to_vec();
        concatenated.extend_from_slice(chunk1.samples());
        assert_eq!(concatenated, all_samples);
    }

    #[test]
    fn test_max_chunk_duration_with_detected_pause() {
        let mut chunker = VadChunker::with_default_config();

        // 21.6s speech + 0.5s pause (total 22.1s, reaching 22s during pause)
        let mut audio = generate_sine_pcm(21.6, 440.0, 8000.0);
        audio.extend_from_slice(&generate_silence_pcm(0.5));

        let mut emitted = Vec::new();
        for chunk in audio.chunks(1600) {
            emitted.extend(chunker.push_samples(chunk));
        }

        assert_eq!(
            emitted.len(),
            1,
            "Expected chunk emitted when reaching 22s during detected pause"
        );
        let chunk0 = &emitted[0];
        // At 22.0s, silence has lasted 0.4s (>= 350ms). Midpoint: 21.6s + 0.2s = 21.8s
        assert!(
            (chunk0.duration_seconds() - 21.8).abs() < 0.05,
            "Chunk duration should be ~21.8s, got {}",
            chunk0.duration_seconds()
        );
    }

    #[test]
    fn test_frame_speech_probability_and_noise_floor() {
        let chunker = VadChunker::with_default_config();
        // Digital silence
        assert_eq!(chunker.frame_speech_probability(-100.0), 0.0);
        // Near noise floor (-60.0 + 3.0 = -57.0)
        assert_eq!(chunker.frame_speech_probability(-58.0), 0.0);
        // Below silence threshold (-40.0)
        assert!(chunker.frame_speech_probability(-45.0) < 0.3);
        assert!(chunker.frame_speech_probability(-40.0) < 0.3);
        // Above silence threshold
        assert!(chunker.frame_speech_probability(-35.0) >= 0.3);
        assert_eq!(chunker.frame_speech_probability(-30.0), 1.0);
        assert_eq!(chunker.frame_speech_probability(-20.0), 1.0);
    }

    #[test]
    fn test_boundary_rms_silence_cut_under_minus_40_dbfs() {
        let mut chunker = VadChunker::with_default_config();

        let speech1 = generate_sine_pcm(10.0, 440.0, 8000.0);
        let silence = generate_silence_pcm(0.5);
        let speech2 = generate_sine_pcm(1.0, 440.0, 8000.0);

        let mut audio = speech1;
        audio.extend_from_slice(&silence);
        audio.extend_from_slice(&speech2);

        let emitted = chunker.push_samples(&audio);
        assert_eq!(emitted.len(), 1);
        let chunk0 = &emitted[0];
        let chunk1 = chunker.finalize().expect("Final chunk");

        // Tail of Chunk 0 (last 1600 samples = 100ms)
        let tail_samples = &chunk0.samples()[chunk0.samples().len() - 1600..];
        let tail_rms_dbfs = compute_frame_rms_dbfs(tail_samples);

        // Head of Chunk 1 (first 1600 samples = 100ms)
        let head_samples = &chunk1.samples()[..1600];
        let head_rms_dbfs = compute_frame_rms_dbfs(head_samples);

        assert!(
            tail_rms_dbfs <= -40.0,
            "Chunk 0 boundary RMS must be <= -40 dBFS, got {:.2} dBFS",
            tail_rms_dbfs
        );
        assert!(
            head_rms_dbfs <= -40.0,
            "Chunk 1 boundary RMS must be <= -40 dBFS, got {:.2} dBFS",
            head_rms_dbfs
        );
    }

    #[test]
    fn test_unbroken_speech_triggers_energy_trough_with_cosine_fade() {
        let mut chunker = VadChunker::with_default_config();

        // 25.0s of continuous speech without a pause.
        // Include a dip at 20.0s-20.1s (100ms inter-word dip with lower amplitude).
        let mut speech_25s = Vec::new();
        for i in 0..(25 * 16000) {
            let t = i as f32 / 16000.0;
            let amp = if (20.0..20.1).contains(&t) {
                300.0 // Trough dip
            } else {
                9000.0 // Speech
            };
            let sample = ((2.0 * std::f32::consts::PI * 300.0 * t).sin() * amp) as i16;
            speech_25s.push(sample);
        }

        // Stream audio in 500ms blocks
        let mut emitted = Vec::new();
        for block in speech_25s.chunks(8000) {
            emitted.extend(chunker.push_samples(block));
        }

        // Should have triggered the > 24s energy trough cut
        assert!(
            !emitted.is_empty(),
            "Expected energy-trough fallback cut triggered for unbroken speech > 24s"
        );
        let chunk0 = &emitted[0];
        assert_eq!(chunk0.chunk_index, 0);
        assert!(!chunk0.is_final_chunk);

        // Sliced duration should be within the 18s-24s search window
        assert!(
            chunk0.duration_seconds() >= 18.0 && chunk0.duration_seconds() <= 24.0,
            "Chunk duration should be within [18.0s, 24.0s], got {}",
            chunk0.duration_seconds()
        );

        // Verify cosine fade-out at end of Chunk 0:
        // Last sample must be 0 (faded to digital zero)
        let last_sample = *chunk0.samples().last().expect("last sample");
        assert_eq!(
            last_sample, 0,
            "Last sample of Chunk 0 must be faded to zero, got {}",
            last_sample
        );

        // Verify cosine fade-in on the remaining buffer
        let chunk1 = chunker.finalize().expect("Final chunk");
        assert_eq!(chunk1.chunk_index, 1);
        assert!(chunk1.is_final_chunk);
        let first_sample = *chunk1.samples().first().expect("first sample");
        assert_eq!(
            first_sample, 0,
            "First sample of Chunk 1 must be faded from zero, got {}",
            first_sample
        );
    }

    #[test]
    fn test_short_utterance_flushed_by_finalize() {
        let mut chunker = VadChunker::with_default_config();

        // 3.5s short utterance (< 10s minimum)
        let speech = generate_sine_pcm(3.5, 440.0, 7000.0);
        let emitted = chunker.push_samples(&speech);

        // No chunk emitted yet since speech is under 10s
        assert!(
            emitted.is_empty(),
            "Short utterance under 10s should not emit intermediate chunks"
        );
        assert_eq!(chunker.buffered_duration_sec(), 3.5);

        // Finalize flushes everything cleanly
        let final_chunk = chunker.finalize().expect("Should flush final chunk");
        assert_eq!(final_chunk.chunk_index, 0);
        assert!(final_chunk.is_final_chunk);
        assert_eq!(final_chunk.samples(), &speech);
        assert_eq!(final_chunk.duration_seconds(), 3.5);

        // Subsequent finalize returns None
        assert!(chunker.finalize().is_none());
        assert!(chunker.is_empty());
    }

    #[test]
    fn test_speech_pauses_before_min_duration_not_sliced() {
        let mut chunker = VadChunker::with_default_config();

        // 4s speech + 0.5s pause + 4s speech (total 8.5s < 10s)
        let mut audio = generate_sine_pcm(4.0, 440.0, 6000.0);
        audio.extend_from_slice(&generate_silence_pcm(0.5));
        audio.extend_from_slice(&generate_sine_pcm(4.0, 440.0, 6000.0));

        let emitted = chunker.push_samples(&audio);
        assert!(
            emitted.is_empty(),
            "Pause before 10s duration should not slice"
        );

        let final_chunk = chunker.finalize().expect("Finalize");
        assert_eq!(final_chunk.samples(), &audio);
    }

    #[test]
    fn test_reset_clears_state() {
        let mut chunker = VadChunker::with_default_config();
        let speech = generate_sine_pcm(5.0, 440.0, 5000.0);
        chunker.push_samples(&speech);
        assert_eq!(chunker.buffered_duration_sec(), 5.0);

        chunker.reset();
        assert_eq!(chunker.buffered_duration_sec(), 0.0);
        assert!(chunker.is_empty());
        assert!(chunker.finalize().is_none());
    }

    #[test]
    fn test_monotonic_chunk_indices() {
        let mut chunker = VadChunker::with_default_config();

        // Feed three segments: 10s speech + 0.5s pause (twice) + 2s speech
        let mut audio = generate_sine_pcm(10.0, 440.0, 6000.0);
        audio.extend_from_slice(&generate_silence_pcm(0.5));
        audio.extend_from_slice(&generate_sine_pcm(10.0, 440.0, 6000.0));
        audio.extend_from_slice(&generate_silence_pcm(0.5));
        audio.extend_from_slice(&generate_sine_pcm(2.0, 440.0, 6000.0));

        let mut chunks = chunker.push_samples(&audio);
        if let Some(final_chunk) = chunker.finalize() {
            chunks.push(final_chunk);
        }

        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].chunk_index, 0);
        assert_eq!(chunks[1].chunk_index, 1);
        assert_eq!(chunks[2].chunk_index, 2);
        assert!(!chunks[0].is_final_chunk);
        assert!(!chunks[1].is_final_chunk);
        assert!(chunks[2].is_final_chunk);
    }
}
