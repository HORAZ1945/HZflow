use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;

pub struct AudioCapture {
    buffer: Arc<Mutex<Vec<f32>>>,
    level: Arc<Mutex<f32>>,
    recording: Arc<AtomicBool>,
    stream: Option<Stream>,
    gain: f32,
}

impl AudioCapture {
    pub fn new(gain: f32) -> Self {
        Self {
            buffer: Arc::new(Mutex::new(Vec::with_capacity(TARGET_SAMPLE_RATE as usize * 15))),
            level: Arc::new(Mutex::new(0.0)),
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
        let recording = self.recording.clone();
        let gain = self.gain;

        buffer.lock().clear();
        recording.store(true, Ordering::Relaxed);

        let err_fn = |err| eprintln!("Audio stream error: {err}");

        let stream = match supported.sample_format() {
            SampleFormat::F32 => device.build_input_stream(
                &supported.into(),
                move |data: &[f32], _| {
                    process_chunk(data, channels, src_rate, gain, &buffer, &level, &recording);
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &supported.into(),
                move |data: &[i16], _| {
                    let floats: Vec<f32> = data.iter().map(|s| *s as f32 / i16::MAX as f32).collect();
                    process_chunk(&floats, channels, src_rate, gain, &buffer, &level, &recording);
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
                    process_chunk(&floats, channels, src_rate, gain, &buffer, &level, &recording);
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
        let mut guard = self.buffer.lock();
        std::mem::take(&mut *guard)
    }
}

fn process_chunk(
    data: &[f32],
    channels: usize,
    src_rate: u32,
    gain: f32,
    buffer: &Arc<Mutex<Vec<f32>>>,
    level: &Arc<Mutex<f32>>,
    recording: &Arc<AtomicBool>,
) {
    if !recording.load(Ordering::Relaxed) || channels == 0 || data.is_empty() {
        return;
    }

    // Downmix to mono
    let mut mono = Vec::with_capacity(data.len() / channels);
    let mut sq_sum = 0.0f32;
    for frame in data.chunks(channels) {
        let sum: f32 = frame.iter().copied().sum();
        let sample = ((sum / channels as f32) * gain).clamp(-1.0, 1.0);
        sq_sum += sample * sample;
        mono.push(sample);
    }

    // Smooth RMS meter value for animations
    let rms = (sq_sum / mono.len().max(1) as f32).sqrt();
    let visual = (rms * 4.2).clamp(0.0, 1.0);
    {
        let mut lvl = level.lock();
        *lvl = *lvl * 0.55 + visual * 0.45;
    }

    // Linear resample to 16 kHz if needed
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
