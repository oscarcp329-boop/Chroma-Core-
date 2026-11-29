//! Effects driven by live inputs. When the input is missing they render
//! black rather than inventing data; the UI reports the missing source.

use super::{axis, fill};
use crate::color::{palette_ramp, Hsv};
use crate::{Effect, EffectParams, FrameInput, Layout, Rgb};

/// Screen-edge ambient lighting: each LED takes the average colour of the
/// screen column (or row for vertical layouts) at its position.
#[derive(Default)]
pub struct Ambient {
    smooth: Vec<[f32; 3]>,
}
impl Effect for Ambient {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let Some(s) = i.screen.as_ref().filter(|s| s.width > 0 && s.height > 0) else {
            return fill(out, Rgb::BLACK);
        };
        self.smooth.resize(out.len(), [0.0; 3]);
        // Higher speed => faster response.
        let k = (i.dt * (2.0 + p.speed / 100.0 * 20.0)).clamp(0.0, 1.0);
        let band = (1.0 + p.size / 100.0 * 0.4 * s.height as f32) as usize;
        for (idx, x) in axis(l, p).enumerate() {
            let cx = ((x * (s.width - 1) as f32).round() as usize).min(s.width - 1);
            let x0 = cx.saturating_sub(1);
            // Sample the top band of the screen by default (monitor backlight).
            let c = s.average(x0, cx + 2, 0, band.min(s.height)).to_f32();
            let sm = &mut self.smooth[idx];
            for ch in 0..3 {
                sm[ch] += (c[ch] - sm[ch]) * k;
            }
            out[idx] = Rgb::from_f32(sm[0], sm[1], sm[2]);
        }
    }
}

fn audio(i: &FrameInput) -> Option<&crate::AudioFeatures> {
    i.audio.as_ref().filter(|a| a.active)
}

fn gain(p: &EffectParams) -> f32 {
    0.5 + p.intensity / 100.0 * 2.0
}

/// Whole device flashes with bass energy.
#[derive(Default)]
pub struct BassReactive {
    env: f32,
}
impl Effect for BassReactive {
    fn render(&mut self, i: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let Some(a) = audio(i) else { return fill(out, Rgb::BLACK) };
        let target = (a.bass * gain(p)).clamp(0.0, 1.0);
        let release = (i.dt * (2.0 + p.speed / 10.0)).clamp(0.0, 1.0);
        self.env = if target > self.env { target } else { self.env + (target - self.env) * release };
        let c = palette_ramp(&p.colors, self.env);
        fill(out, c.scale(self.env.powf(1.5)));
    }
}

/// Spectrum bands mapped along the axis, hue by frequency.
pub struct AudioSpectrum;
impl Effect for AudioSpectrum {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let Some(a) = audio(i).filter(|a| !a.bands.is_empty()) else { return fill(out, Rgb::BLACK) };
        let n = a.bands.len();
        for (o, x) in out.iter_mut().zip(axis(l, p)) {
            let fi = x.clamp(0.0, 1.0) * (n - 1) as f32;
            let b0 = a.bands[fi.floor() as usize];
            let b1 = a.bands[(fi.floor() as usize + 1).min(n - 1)];
            let v = ((b0 + (b1 - b0) * fi.fract()) * gain(p)).clamp(0.0, 1.0);
            let c = if p.colors.len() >= 2 { palette_ramp(&p.colors, x) } else { Hsv::new(0.75 - x * 0.75, 1.0, 1.0).to_rgb() };
            *o = c.scale(v);
        }
    }
}

/// Classic VU/equalizer bars: each column fills up to its band level.
/// On linear strips the whole strip is one meter of the overall level.
#[derive(Default)]
pub struct Equalizer {
    peaks: Vec<f32>,
}
impl Effect for Equalizer {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let Some(a) = audio(i) else { return fill(out, Rgb::BLACK) };
        let two_d = l.points.iter().any(|pt| (pt.y - 0.5).abs() > 0.01);
        let low = p.color(0);
        let high = if p.colors.len() > 1 { p.color(p.colors.len() - 1) } else { Rgb::new(255, 0, 0) };
        let cols = if two_d { a.bands.len().max(1) } else { 1 };
        self.peaks.resize(cols, 0.0);
        for (c, pk) in self.peaks.iter_mut().enumerate() {
            let lvl = if two_d { a.bands.get(c).copied().unwrap_or(0.0) } else { a.level };
            let lvl = (lvl * gain(p)).clamp(0.0, 1.0);
            *pk = if lvl > *pk { lvl } else { (*pk - i.dt * 0.8).max(lvl) };
        }
        for (k, pt) in l.points.iter().enumerate() {
            let (col, pos) = if two_d {
                (((pt.x * (cols - 1) as f32).round() as usize).min(cols - 1), 1.0 - pt.y)
            } else {
                (0, p.direction.project(*pt))
            };
            let lvl = self.peaks[col];
            out[k] = if pos <= lvl { low.lerp(high, pos) } else { Rgb::BLACK };
        }
    }
}

/// Scrolling history of loudness travelling along the axis.
#[derive(Default)]
pub struct MusicWave {
    history: Vec<f32>,
    acc: f32,
}
impl Effect for MusicWave {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let Some(a) = audio(i) else { return fill(out, Rgb::BLACK) };
        const N: usize = 96;
        if self.history.len() != N {
            self.history = vec![0.0; N];
        }
        self.acc += i.dt * (10.0 + p.speed / 100.0 * 80.0);
        while self.acc >= 1.0 {
            self.acc -= 1.0;
            self.history.rotate_right(1);
            self.history[0] = (a.level * gain(p)).clamp(0.0, 1.0);
        }
        for (o, x) in out.iter_mut().zip(axis(l, p)) {
            let v = self.history[((x * (N - 1) as f32) as usize).min(N - 1)];
            *o = palette_ramp(&p.colors, v).scale(v);
        }
    }
}

/// Colour changes on every detected beat, brightness follows loudness.
#[derive(Default)]
pub struct AudioPulse {
    idx: usize,
    flash: f32,
}
impl Effect for AudioPulse {
    fn render(&mut self, i: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let Some(a) = audio(i) else { return fill(out, Rgb::BLACK) };
        if a.beat {
            self.idx = (self.idx + 1) % p.colors.len();
            self.flash = 1.0;
        }
        self.flash = (self.flash - i.dt * (1.0 + p.speed / 20.0)).max(0.0);
        let v = (a.level * gain(p) * 0.6 + self.flash * 0.6).clamp(0.0, 1.0);
        fill(out, p.color(self.idx).scale(v));
    }
}

/// Colour from a sensor value through user-defined stops
/// (e.g. 40°C blue, 65°C yellow, 85°C red).
#[derive(Default)]
pub struct MetricReactive {
    shown: Option<f32>,
}
impl Effect for MetricReactive {
    fn render(&mut self, i: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let Some(binding) = &p.metric else { return fill(out, Rgb::BLACK) };
        let Some(&v) = i.metrics.get(&binding.metric) else { return fill(out, Rgb::BLACK) };
        let stops = &binding.stops;
        if stops.is_empty() {
            return fill(out, p.color(0));
        }
        // Smooth the displayed value so the colour glides instead of jumping.
        let k = (i.dt * (0.5 + p.speed / 100.0 * 5.0)).clamp(0.0, 1.0);
        let s = self.shown.get_or_insert(v);
        *s += (v - *s) * k;
        let v = *s;
        let c = if v <= stops[0].value {
            stops[0].color
        } else if v >= stops[stops.len() - 1].value {
            stops[stops.len() - 1].color
        } else {
            let j = stops.windows(2).position(|w| v >= w[0].value && v <= w[1].value).unwrap_or(0);
            let (a, b) = (stops[j], stops[j + 1]);
            let span = (b.value - a.value).max(f32::EPSILON);
            a.color.lerp(b.color, (v - a.value) / span)
        };
        fill(out, c);
    }
}
