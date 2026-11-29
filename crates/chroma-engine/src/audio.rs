//! System audio capture + analysis for audio-reactive effects.
//!
//! On Windows, opening an *input* stream on an *output* device through
//! cpal's WASAPI host uses WASAPI loopback, i.e. captures what the PC is
//! playing. Microphones / line-in are captured as normal input devices.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use chroma_effects::AudioFeatures;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};

pub const BANDS: usize = 16;
const FFT_SIZE: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioSourceKind {
    /// What the system is playing (WASAPI loopback of an output device).
    Loopback,
    /// Microphone / line-in.
    Input,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub name: String,
    pub kind: AudioSourceKind,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioSettings {
    pub enabled: bool,
    /// None = system default output (loopback).
    pub device: Option<String>,
    pub kind: Option<AudioSourceKind>,
    /// 0..100, extra gain before automatic gain control.
    pub gain: f32,
    /// 0..100, temporal smoothing.
    pub smoothing: f32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStatus {
    pub running: bool,
    pub device: Option<String>,
    pub kind: Option<AudioSourceKind>,
    pub sample_rate: Option<u32>,
    pub error: Option<String>,
    pub loopback_supported: bool,
}

pub fn loopback_supported() -> bool {
    cfg!(windows)
}

pub fn list_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    if loopback_supported() {
        let def = host.default_output_device().and_then(|d| d.name().ok());
        if let Ok(devs) = host.output_devices() {
            for d in devs {
                if let Ok(name) = d.name() {
                    out.push(AudioDeviceInfo { is_default: Some(&name) == def.as_ref(), name, kind: AudioSourceKind::Loopback });
                }
            }
        }
    }
    let def = host.default_input_device().and_then(|d| d.name().ok());
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            if let Ok(name) = d.name() {
                out.push(AudioDeviceInfo { is_default: Some(&name) == def.as_ref(), name, kind: AudioSourceKind::Input });
            }
        }
    }
    out
}

/// Spectrum analyser with automatic gain control and beat detection.
pub struct Analyzer {
    sample_rate: f32,
    fft: Arc<dyn rustfft::Fft<f32>>,
    window: Vec<f32>,
    bands: [f32; BANDS],
    agc: f32,
    bass_avg: f32,
    last_beat: Option<Instant>,
}

impl Analyzer {
    pub fn new(sample_rate: u32) -> Self {
        let window = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (FFT_SIZE - 1) as f32).cos())
            .collect();
        Self {
            sample_rate: sample_rate as f32,
            fft: FftPlanner::new().plan_fft_forward(FFT_SIZE),
            window,
            bands: [0.0; BANDS],
            agc: 1e-3,
            bass_avg: 0.0,
            last_beat: None,
        }
    }

    /// Analyse the most recent `FFT_SIZE` mono samples.
    pub fn process(&mut self, samples: &[f32], gain: f32, smoothing: f32) -> AudioFeatures {
        let mut buf: Vec<Complex<f32>> = vec![Complex::default(); FFT_SIZE];
        let start = samples.len().saturating_sub(FFT_SIZE);
        for (i, s) in samples[start..].iter().enumerate() {
            buf[i] = Complex::new(s * self.window[i] * gain, 0.0);
        }
        self.fft.process(&mut buf);
        let bin_hz = self.sample_rate / FFT_SIZE as f32;
        let (lo, hi) = (30f32, 16_000f32.min(self.sample_rate / 2.0));
        let mut raw = [0f32; BANDS];
        for (b, r) in raw.iter_mut().enumerate() {
            let f0 = lo * (hi / lo).powf(b as f32 / BANDS as f32);
            let f1 = lo * (hi / lo).powf((b + 1) as f32 / BANDS as f32);
            let i0 = ((f0 / bin_hz) as usize).max(1);
            let i1 = ((f1 / bin_hz) as usize).max(i0 + 1).min(FFT_SIZE / 2);
            let sum: f32 = buf[i0..i1].iter().map(|c| c.norm()).sum();
            *r = sum / (i1 - i0) as f32;
        }
        // AGC: track the loudest band, decaying slowly.
        let peak = raw.iter().cloned().fold(0.0, f32::max);
        self.agc = (self.agc * 0.995).max(peak).max(1e-3);
        let keep = (smoothing / 100.0).clamp(0.0, 0.95);
        for (b, r) in self.bands.iter_mut().zip(raw) {
            let v = (r / self.agc).sqrt().clamp(0.0, 1.0);
            *b = if v > *b { v * (1.0 - keep * 0.5) + *b * keep * 0.5 } else { v * (1.0 - keep) + *b * keep };
        }
        let avg = |r: std::ops::Range<usize>| self.bands[r.clone()].iter().sum::<f32>() / r.len() as f32;
        let bass = avg(0..4);
        let mid = avg(4..10);
        let treble = avg(10..BANDS);
        let level = avg(0..BANDS);
        // Beat: bass well above its running average, with 150 ms refractory time.
        let beat = bass > 0.25
            && bass > self.bass_avg * 1.35
            && self.last_beat.is_none_or(|t| t.elapsed() > Duration::from_millis(150));
        if beat {
            self.last_beat = Some(Instant::now());
        }
        self.bass_avg = self.bass_avg * 0.95 + bass * 0.05;
        AudioFeatures { active: true, level, bass, mid, treble, bands: self.bands.to_vec(), beat }
    }
}

#[derive(Clone, Default)]
pub struct AudioHub {
    features: Arc<RwLock<AudioFeatures>>,
    status: Arc<RwLock<AudioStatus>>,
    stop: Arc<Mutex<Option<Arc<AtomicBool>>>>,
}

impl AudioHub {
    pub fn features(&self) -> Option<AudioFeatures> {
        self.features.read().ok().map(|f| f.clone()).filter(|f| f.active)
    }

    pub fn status(&self) -> AudioStatus {
        let mut s = self.status.read().map(|s| s.clone()).unwrap_or_default();
        s.loopback_supported = loopback_supported();
        s
    }

    pub fn stop(&self) {
        if let Some(flag) = self.stop.lock().ok().and_then(|mut g| g.take()) {
            flag.store(true, Ordering::SeqCst);
        }
        if let Ok(mut f) = self.features.write() {
            *f = AudioFeatures::default();
        }
        if let Ok(mut s) = self.status.write() {
            s.running = false;
        }
    }

    /// (Re)start capture. Errors are reported through `status()`.
    pub fn start(&self, settings: AudioSettings) {
        self.stop();
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut g) = self.stop.lock() {
            *g = Some(flag.clone());
        }
        let hub = self.clone();
        std::thread::Builder::new()
            .name("chroma-audio".into())
            .spawn(move || {
                if let Err(e) = run_capture(&hub, &settings, &flag) {
                    tracing::warn!("audio capture: {e}");
                    if let Ok(mut s) = hub.status.write() {
                        s.running = false;
                        s.error = Some(e);
                    }
                }
            })
            .ok();
    }
}

fn pick_device(s: &AudioSettings) -> Result<(cpal::Device, AudioSourceKind), String> {
    let host = cpal::default_host();
    let kind = s.kind.unwrap_or(if loopback_supported() { AudioSourceKind::Loopback } else { AudioSourceKind::Input });
    if kind == AudioSourceKind::Loopback && !loopback_supported() {
        return Err("System audio loopback capture is only supported on Windows (WASAPI).".into());
    }
    let mut devs: Vec<cpal::Device> = match kind {
        AudioSourceKind::Loopback => host.output_devices().map_err(|e| e.to_string())?.collect(),
        AudioSourceKind::Input => host.input_devices().map_err(|e| e.to_string())?.collect(),
    };
    let dev = match &s.device {
        Some(name) => devs.drain(..).find(|d| d.name().ok().as_deref() == Some(name.as_str())),
        None => match kind {
            AudioSourceKind::Loopback => host.default_output_device(),
            AudioSourceKind::Input => host.default_input_device(),
        },
    };
    dev.map(|d| (d, kind)).ok_or_else(|| "audio device not found".to_string())
}

fn run_capture(hub: &AudioHub, s: &AudioSettings, stop: &AtomicBool) -> Result<(), String> {
    let (device, kind) = pick_device(s)?;
    let config = match kind {
        AudioSourceKind::Loopback => device.default_output_config(),
        AudioSourceKind::Input => device.default_input_config(),
    }
    .map_err(|e| e.to_string())?;
    let channels = config.channels() as usize;
    let rate = config.sample_rate().0;
    let ring: Arc<Mutex<VecDeque<f32>>> = Arc::new(Mutex::new(VecDeque::with_capacity(FFT_SIZE * 2)));
    let last_data = Arc::new(Mutex::new(Instant::now()));

    let push = {
        let ring = ring.clone();
        let last = last_data.clone();
        move |mono: &mut dyn Iterator<Item = f32>| {
            if let Ok(mut r) = ring.lock() {
                for v in mono {
                    if r.len() >= FFT_SIZE * 2 {
                        r.pop_front();
                    }
                    r.push_back(v);
                }
            }
            if let Ok(mut l) = last.lock() {
                *l = Instant::now();
            }
        }
    };
    let err_fn = |e| tracing::warn!("audio stream error: {e}");
    let stream_cfg: cpal::StreamConfig = config.clone().into();
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => {
            let push = push.clone();
            device.build_input_stream(
                &stream_cfg,
                move |d: &[f32], _: &_| push(&mut d.chunks(channels).map(|f| f.iter().sum::<f32>() / channels as f32)),
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let push = push.clone();
            device.build_input_stream(
                &stream_cfg,
                move |d: &[i16], _: &_| {
                    push(&mut d.chunks(channels).map(|f| f.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / channels as f32))
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::U16 => {
            let push = push.clone();
            device.build_input_stream(
                &stream_cfg,
                move |d: &[u16], _: &_| {
                    push(&mut d.chunks(channels).map(|f| f.iter().map(|&v| (v as f32 - 32768.0) / 32768.0).sum::<f32>() / channels as f32))
                },
                err_fn,
                None,
            )
        }
        other => return Err(format!("unsupported sample format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    let name = device.name().ok();
    if let Ok(mut st) = hub.status.write() {
        *st = AudioStatus { running: true, device: name, kind: Some(kind), sample_rate: Some(rate), error: None, loopback_supported: loopback_supported() };
    }

    let mut analyzer = Analyzer::new(rate);
    let gain = 1.0 + s.gain.clamp(0.0, 100.0) / 100.0 * 9.0;
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(16));
        let samples: Vec<f32> = ring.lock().map(|r| r.iter().copied().collect()).unwrap_or_default();
        // WASAPI loopback delivers nothing while the system is silent.
        let silent = last_data.lock().map(|l| l.elapsed() > Duration::from_millis(300)).unwrap_or(true);
        let f = if samples.len() < FFT_SIZE / 2 || silent {
            AudioFeatures { active: true, bands: vec![0.0; BANDS], ..Default::default() }
        } else {
            analyzer.process(&samples, gain, s.smoothing)
        };
        if let Ok(mut g) = hub.features.write() {
            *g = f;
        }
    }
    drop(stream);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bass_tone_lands_in_low_bands() {
        let mut a = Analyzer::new(48_000);
        let tone: Vec<f32> = (0..FFT_SIZE).map(|i| (i as f32 * std::f32::consts::TAU * 60.0 / 48_000.0).sin()).collect();
        let mut f = AudioFeatures::default();
        for _ in 0..5 {
            f = a.process(&tone, 1.0, 0.0);
        }
        assert!(f.bass > f.treble * 3.0, "bass {} treble {}", f.bass, f.treble);
    }

    #[test]
    fn silence_is_quiet() {
        let mut a = Analyzer::new(48_000);
        let f = a.process(&vec![0.0; FFT_SIZE], 1.0, 0.0);
        assert!(f.level < 0.01);
        assert!(!f.beat);
    }
}
