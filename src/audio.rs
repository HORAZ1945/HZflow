use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
const PEAK_HISTORY_LEN: usize = 40;

pub struct AudioCapture {
    buffer: Arc<Mutex<Vec<f32>>>,
    level: Arc<Mutex<f32>>,
    peaks: Arc<Mutex<VecDeque<f32>>>,
    recording: Arc<AtomicBool>,
    stream: Option<Stream>,
    gain: f32,
}

impl AudioCapture {
    pub fn new(gain: f32) -> Self {
        let mut init_peaks = VecDeque::with_capacity(PEAK_HISTORY_LEN);
        for _ in 0..PEAK_HISTORY_LEN {
            init_peaks.push_back(0.0);
        }
        Self {
            buffer: Arc::new(Mutex::new(Vec::with_capacity(
                TARGET_SAMPLE_RATE as usize * 15,
            ))),
            level: Arc::new(Mutex::new(0.0)),
            peaks: Arc::new(Mutex::new(init_peaks)),
            recording: Arc::new(AtomicBool::new(false)),
            stream: None,
            gain,
        }
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.gain = gain.clamp(0.2, 4.0);
    }

    pub fn list_input_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.input_devices()
            .map(|devs| devs.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default()
    }

    pub fn live_level(&self) -> f32 {
        *self.level.lock()
    }

    /// Raw high-energy transient peaks for the sharp Hz Dot-Scope wave.
    pub fn live_peaks(&self) -> Vec<f32> {
        self.peaks.lock().iter().copied().collect()
    }

    /// Returns a snapshot of the currently recording 16 kHz buffer for live streaming dictation.
    pub fn snapshot(&self) -> Vec<f32> {
        self.buffer.lock().clone()
    }

    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Relaxed)
    }

    pub fn start(&mut self, device_name: Option<&str>) -> Result<(), String> {
        if self.is_recording() {
            return Ok(());
        }

        let host = cpal::default_host();
        let device = if let Some(target) = device_name {
            host.input_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(target)))
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }
        .ok_or_else(|| "No microphone device found".to_string())?;

        let supported = device
            .default_input_config()
            .map_err(|e| format!("Failed to read input config: {e}"))?;

        let channels = supported.channels() as usize;
        let src_rate = supported.sample_rate().0;
        let buffer = self.buffer.clone();
        let level = self.level.clone();
        let peaks = self.peaks.clone();
        let recording = self.recording.clone();
        let gain = self.gain;

        buffer.lock().clear();
        {
            let mut p = peaks.lock();
            p.clear();
            for _ in 0..PEAK_HISTORY_LEN {
                p.push_back(0.0);
            }
        }
        recording.store(true, Ordering::Relaxed);

        let err_fn = |err| eprintln!("Audio stream error: {err}");

        let stream = match supported.sample_format() {
            SampleFormat::F32 => device.build_input_stream(
                &supported.into(),
                move |data: &[f32], _| {
                    process_chunk(
                        data, channels, src_rate, gain, &buffer, &level, &peaks, &recording,
                    );
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &supported.into(),
                move |data: &[i16], _| {
                    let floats: Vec<f32> =
                        data.iter().map(|s| *s as f32 / i16::MAX as f32).collect();
                    process_chunk(
                        &floats, channels, src_rate, gain, &buffer, &level, &peaks, &recording,
                    );
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &supported.into(),
                move |data: &[u16], _| {
                    let floats: Vec<f32> = data
                        .iter()
                        .map(|s| (*s as f32 - u16::MAX as f32 * 0.5) / (u16::MAX as f32 * 0.5))
                        .collect();
                    process_chunk(
                        &floats, channels, src_rate, gain, &buffer, &level, &peaks, &recording,
                    );
                },
                err_fn,
                None,
            ),
            other => return Err(format!("Unsupported sample format: {other:?}")),
        }
        .map_err(|e| format!("Failed to build audio stream: {e}"))?;

        stream
            .play()
            .map_err(|e| format!("Failed to start audio stream: {e}"))?;
        self.stream = Some(stream);
        Ok(())
    }

    pub fn stop(&mut self) -> Vec<f32> {
        self.recording.store(false, Ordering::Relaxed);
        self.stream.take();
        *self.level.lock() = 0.0;
        let mut p = self.peaks.lock();
        for v in p.iter_mut() {
            *v = 0.0;
        }
        let mut guard = self.buffer.lock();
        std::mem::take(&mut *guard)
    }
}

#[allow(clippy::too_many_arguments)]
fn process_chunk(
    data: &[f32],
    channels: usize,
    src_rate: u32,
    gain: f32,
    buffer: &Arc<Mutex<Vec<f32>>>,
    level: &Arc<Mutex<f32>>,
    peaks: &Arc<Mutex<VecDeque<f32>>>,
    recording: &Arc<AtomicBool>,
) {
    if !recording.load(Ordering::Relaxed) || channels == 0 || data.is_empty() {
        return;
    }

    let mut mono = Vec::with_capacity(data.len() / channels);
    let mut sq_sum = 0.0f32;
    let mut peak_signed = 0.0f32;
    for frame in data.chunks(channels) {
        let sum: f32 = frame.iter().copied().sum();
        let sample = ((sum / channels as f32) * gain).clamp(-1.0, 1.0);
        sq_sum += sample * sample;
        if sample.abs() > peak_signed.abs() {
            peak_signed = sample;
        }
        mono.push(sample);
    }

    let rms = (sq_sum / mono.len().max(1) as f32).sqrt();
    let visual = (rms * 5.2).clamp(0.0, 1.0);
    {
        let mut lvl = level.lock();
        // Fast attack, quick release so the pill reacts sharply
        if visual > *lvl {
            *lvl = *lvl * 0.20 + visual * 0.80;
        } else {
            *lvl = *lvl * 0.65 + visual * 0.35;
        }
    }
    {
        let mut p = peaks.lock();
        if p.len() >= PEAK_HISTORY_LEN {
            p.pop_front();
        }
        p.push_back((peak_signed * 3.4).clamp(-1.0, 1.0));
    }

    let resampled = if src_rate == TARGET_SAMPLE_RATE || src_rate == 0 {
        mono
    } else {
        let ratio = src_rate as f64 / TARGET_SAMPLE_RATE as f64;
        let out_len = (mono.len() as f64 / ratio).floor() as usize;
        let mut out = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let pos = i as f64 * ratio;
            let idx = pos.floor() as usize;
            let frac = (pos - idx as f64) as f32;
            let s0 = mono[idx.min(mono.len() - 1)];
            let s1 = mono[(idx + 1).min(mono.len() - 1)];
            out.push(s0 + (s1 - s0) * frac);
        }
        out
    };

    buffer.lock().extend_from_slice(&resampled);
}

/// Automatic offline speech DSP chain tailored for Persian & English clarity at 16 kHz:
/// 1) 80 Hz high-pass (kills hum/rumble/desk thumps)
/// 2) 7.6 kHz low-pass (kills upper hiss above speech band)
/// 3) Subtle pre-emphasis presence boost (~1.5–4 kHz consonants)
/// 4) Auto RMS normalization (soft AGC) + peak limiter
/// 5) Leading/trailing dead-silence trim with 120ms safety pad
pub fn enhance_speech(samples: &[f32]) -> Vec<f32> {
    if samples.len() < 400 {
        return samples.to_vec();
    }

    // 1. High-pass ~80 Hz + 2. Low-pass ~7600 Hz
    let sr = TARGET_SAMPLE_RATE as f32;
    let hp_rc = 1.0 / (2.0 * std::f32::consts::PI * 80.0);
    let dt = 1.0 / sr;
    let hp_alpha = hp_rc / (hp_rc + dt);

    let lp_rc = 1.0 / (2.0 * std::f32::consts::PI * 7_600.0);
    let lp_alpha = dt / (lp_rc + dt);

    let mut filtered = Vec::with_capacity(samples.len());
    let mut hp_prev_x = 0.0f32;
    let mut hp_prev_y = 0.0f32;
    let mut lp_prev_y = 0.0f32;
    let mut em_prev = 0.0f32;

    for &x in samples {
        // High-pass
        let hp_y = hp_alpha * (hp_prev_y + x - hp_prev_x);
        hp_prev_x = x;
        hp_prev_y = hp_y;

        // Low-pass
        let lp_y = lp_prev_y + lp_alpha * (hp_y - lp_prev_y);
        lp_prev_y = lp_y;

        // Gentle speech presence boost (pre-emphasis blend)
        let em = lp_y - 0.18 * em_prev;
        em_prev = lp_y;
        filtered.push(lp_y * 0.72 + em * 0.28);
    }

    // 4. Trim leading/trailing silence with 120ms padding
    let thresh = 0.012f32;
    let pad = (TARGET_SAMPLE_RATE as usize * 12) / 100;
    let first = filtered.iter().position(|s| s.abs() > thresh);
    let last = filtered.iter().rposition(|s| s.abs() > thresh);
    let trimmed = if let (Some(f), Some(l)) = (first, last) {
        let start = f.saturating_sub(pad);
        let end = (l + pad).min(filtered.len());
        &filtered[start..end]
    } else {
        filtered.as_slice()
    };

    // 5. Soft AGC RMS normalization + limiter
    let mut sq = 0.0f32;
    let mut max_abs = 0.0f32;
    for &s in trimmed {
        sq += s * s;
        if s.abs() > max_abs {
            max_abs = s.abs();
        }
    }
    let rms = (sq / trimmed.len().max(1) as f32).sqrt();
    let target_rms = 0.11f32;
    let agc_gain = if rms > 0.002 {
        (target_rms / rms).clamp(0.4, 3.8)
    } else {
        1.0
    };
    let peak_cap = if max_abs * agc_gain > 0.95 {
        0.95 / max_abs.max(0.0001)
    } else {
        agc_gain
    };

    trimmed
        .iter()
        .map(|&s| (s * peak_cap).clamp(-0.96, 0.96))
        .collect()
}
