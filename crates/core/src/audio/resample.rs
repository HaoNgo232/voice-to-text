/// Downmixes multi-channel interleaved 16-bit PCM samples to mono.
pub fn downmix_to_mono(samples: &[i16], channels: u16) -> Vec<i16> {
    if channels <= 1 {
        return samples.to_vec();
    }

    let ch = channels as usize;
    let frames = samples.len() / ch;
    let mut mono = Vec::with_capacity(frames);

    for frame_idx in 0..frames {
        let offset = frame_idx * ch;
        let mut sum: i64 = 0;
        for c in 0..ch {
            sum += samples[offset + c] as i64;
        }
        mono.push((sum / ch as i64) as i16);
    }

    mono
}

/// Resamples mono 16-bit PCM samples from `src_rate` to `target_rate` using linear interpolation.
pub fn resample_mono_pcm(samples: &[i16], src_rate: u32, target_rate: u32) -> Vec<i16> {
    if src_rate == target_rate || samples.is_empty() {
        return samples.to_vec();
    }
    if src_rate == 0 || target_rate == 0 {
        return Vec::new();
    }

    let ratio = src_rate as f64 / target_rate as f64;
    let out_len = ((samples.len() as f64) / ratio).round() as usize;
    let mut resampled = Vec::with_capacity(out_len);

    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let src_idx = src_pos.floor() as usize;
        let frac = src_pos - src_pos.floor();

        if src_idx + 1 < samples.len() {
            let s0 = samples[src_idx] as f64;
            let s1 = samples[src_idx + 1] as f64;
            let interpolated = s0 + frac * (s1 - s0);
            resampled.push(interpolated.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16);
        } else if src_idx < samples.len() {
            resampled.push(samples[src_idx]);
        } else {
            break;
        }
    }

    resampled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_downmix_stereo_to_mono() {
        // Interleaved stereo [L1, R1, L2, R2]
        let stereo = vec![100, 200, -300, -100];
        let mono = downmix_to_mono(&stereo, 2);
        assert_eq!(mono, vec![150, -200]);
    }

    #[test]
    fn test_resample_same_rate() {
        let input = vec![10, 20, 30];
        let output = resample_mono_pcm(&input, 16000, 16000);
        assert_eq!(input, output);
    }

    #[test]
    fn test_resample_48k_to_16k() {
        // Downsampling 3:1
        let input = vec![0, 100, 200, 300, 400, 500];
        let output = resample_mono_pcm(&input, 48000, 16000);
        assert_eq!(output.len(), 2);
    }
}
