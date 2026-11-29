use super::{axis, fill, wavelength};
use crate::color::{palette_loop, palette_ramp, Hsv};
use crate::noise::{fbm2, value2, Rng};
use crate::{cycles_per_second as cps, Effect, EffectParams, FrameInput, Layout, Rgb};

/// Bright head travelling along the axis, leaving a decaying, flickering tail.
pub struct Meteor {
    trail: Vec<f32>,
    rng: Rng,
}
impl Default for Meteor {
    fn default() -> Self {
        Self { trail: Vec::new(), rng: Rng::new(0x5EED) }
    }
}
impl Effect for Meteor {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        self.trail.resize(out.len(), 0.0);
        let head = (i.time as f32 * cps(p.speed) * 0.5).fract() * 1.3 - 0.15;
        let width = 0.02 + p.size / 100.0 * 0.1;
        let decay = (-(i.dt.max(0.0)) * (8.0 - p.intensity / 100.0 * 6.0)).exp();
        for (k, x) in axis(l, p).enumerate() {
            let mut v = self.trail[k] * decay;
            if self.rng.f32() < 0.15 {
                v *= 0.85; // random sparkle in the tail
            }
            if (x - head).abs() < width {
                v = 1.0;
            }
            self.trail[k] = v;
            out[k] = p.color(0).lerp(p.color(1), 1.0 - v).scale(v);
        }
    }
}

/// Noise-driven flames rising along the axis (heat at axis = 0).
pub struct Fire;
impl Effect for Fire {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed) * 2.0;
        let default_pal = [Rgb::new(0, 0, 0), Rgb::new(180, 10, 0), Rgb::new(255, 90, 0), Rgb::new(255, 200, 40)];
        let pal: &[Rgb] = if p.colors.len() >= 3 { &p.colors } else { &default_pal };
        let scale = 1.0 + (100.0 - p.size) / 100.0 * 6.0;
        for (k, x) in axis(l, p).enumerate() {
            let cross = l.points[k].y * 3.0 + l.points[k].x * 5.0;
            let n = fbm2(x * scale - t, cross + t * 0.3);
            let heat = (n * (1.25 - x) * (0.7 + p.intensity / 100.0 * 0.8)).clamp(0.0, 1.0);
            out[k] = palette_ramp(pal, heat);
        }
    }
}

/// Soft drifting bands of colour (default: polar greens, teals, violets).
pub struct Aurora;
impl Effect for Aurora {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed) * 0.3;
        let default_pal = [Rgb::new(20, 255, 140), Rgb::new(0, 180, 200), Rgb::new(110, 60, 255)];
        let pal: &[Rgb] = if p.colors.len() >= 2 { &p.colors } else { &default_pal };
        for (k, x) in axis(l, p).enumerate() {
            let y = l.points[k].y;
            let hue_n = value2(x * 2.0 + t * 0.6, y * 1.5 + t * 0.2);
            let glow = fbm2(x * 3.0 - t, y * 2.0 + t * 0.5);
            let v = (glow * (0.5 + p.intensity / 100.0)).clamp(0.05, 1.0);
            out[k] = palette_loop(pal, hue_n).scale(v);
        }
    }
}

/// Random LEDs fade in and out with palette colours.
pub struct Twinkle {
    stars: Vec<(f32, f32, usize)>, // (age, lifetime, colour index)
    rng: Rng,
}
impl Default for Twinkle {
    fn default() -> Self {
        Self { stars: Vec::new(), rng: Rng::new(0xC0FFEE) }
    }
}
impl Effect for Twinkle {
    fn render(&mut self, i: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        self.stars.resize(out.len(), (1.0, 1.0, 0));
        let density = 0.002 + p.intensity / 100.0 * 0.05;
        let life = 0.3 + (100.0 - p.speed) / 100.0 * 2.5;
        for (k, o) in out.iter_mut().enumerate() {
            let s = &mut self.stars[k];
            s.0 += i.dt;
            if s.0 >= s.1 && self.rng.f32() < density * (i.dt * 60.0).max(0.1) {
                *s = (0.0, life * (0.6 + self.rng.f32() * 0.8), self.rng.range(p.colors.len()));
            }
            let a = if s.0 < s.1 { (s.0 / s.1 * std::f32::consts::PI).sin() } else { 0.0 };
            *o = p.color(s.2).scale(a);
        }
    }
}

/// Full hue spectrum laid across both axes, slowly rotating.
pub struct Spectrum;
impl Effect for Spectrum {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed) * 0.1;
        let sat = 0.6 + p.intensity / 250.0;
        for (o, pt) in out.iter_mut().zip(&l.points) {
            let u = p.direction.project(*pt) * 0.7 + pt.y * 0.3;
            *o = Hsv::new(u - t, sat, 1.0).to_rgb();
        }
    }
}

/// Rings expanding from random origins.
pub struct Ripple {
    drops: Vec<(f32, f32, f32, usize)>, // (x, y, age, colour)
    rng: Rng,
    since_last: f32,
}
impl Default for Ripple {
    fn default() -> Self {
        Self { drops: Vec::new(), rng: Rng::new(0xD20F), since_last: 10.0 }
    }
}
impl Effect for Ripple {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let speed = cps(p.speed) * 0.6;
        let interval = 0.2 + (100.0 - p.intensity) / 100.0 * 2.0;
        self.since_last += i.dt;
        if self.since_last >= interval {
            self.since_last = 0.0;
            self.drops.push((self.rng.f32(), self.rng.f32(), 0.0, self.rng.range(p.colors.len())));
        }
        for d in &mut self.drops {
            d.2 += i.dt * speed;
        }
        self.drops.retain(|d| d.2 < 1.5);
        let ring = 0.03 + p.size / 100.0 * 0.15;
        fill(out, Rgb::BLACK);
        for (k, pt) in l.points.iter().enumerate() {
            for d in &self.drops {
                let dist = ((pt.x - d.0).powi(2) + (pt.y - d.1).powi(2)).sqrt();
                let e = 1.0 - ((dist - d.2).abs() / ring).min(1.0);
                if e > 0.0 {
                    out[k] = out[k].max(p.color(d.3).scale(e * (1.0 - d.2 / 1.5)));
                }
            }
        }
    }
}

/// The palette as a gradient scrolling along the axis.
pub struct GradientWave;
impl Effect for GradientWave {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed) * 0.5;
        let w = wavelength(p.size) * 2.0;
        for (o, x) in out.iter_mut().zip(axis(l, p)) {
            *o = palette_loop(&p.colors, x / w - t);
        }
    }
}

/// Two colours travelling in opposite directions, mixed additively.
pub struct DualColorWave;
impl Effect for DualColorWave {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed);
        let w = wavelength(p.size);
        let (a, b) = (p.color(0), if p.colors.len() > 1 { p.color(1) } else { Rgb::new(255, 255, 255) });
        for (o, x) in out.iter_mut().zip(axis(l, p)) {
            let s1 = (0.5 + 0.5 * ((x / w - t) * std::f32::consts::TAU).sin()).powi(2);
            let s2 = (0.5 + 0.5 * ((x / w + t) * std::f32::consts::TAU).sin()).powi(2);
            *o = a.scale(s1).add(b.scale(s2));
        }
    }
}

/// Falling "digital rain" drops in columns.
pub struct Matrix {
    columns: Vec<(f32, f32)>, // (head position, speed factor)
    rng: Rng,
}
impl Default for Matrix {
    fn default() -> Self {
        Self { columns: Vec::new(), rng: Rng::new(0x4D41) }
    }
}
impl Effect for Matrix {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        // Matrix-shaped layouts rain down Y; linear strips rain along the axis.
        let two_d = l.points.iter().any(|pt| (pt.y - 0.5).abs() > 0.01);
        let ncols = if two_d { 24 } else { 1 + (p.intensity / 100.0 * 5.0) as usize };
        if self.columns.len() != ncols {
            self.columns = (0..ncols).map(|_| (self.rng.f32() * -1.0, 0.6 + self.rng.f32() * 0.8)).collect();
        }
        let speed = cps(p.speed) * 0.8;
        for c in &mut self.columns {
            c.0 += i.dt * speed * c.1;
            if c.0 > 1.6 {
                *c = (-self.rng.f32() * 0.5, 0.6 + self.rng.f32() * 0.8);
            }
        }
        let tail = 0.1 + p.size / 100.0 * 0.6;
        let head_color = Rgb::new(200, 255, 200);
        let base = p.color(0);
        for (k, pt) in l.points.iter().enumerate() {
            let (col, pos) = if two_d {
                (((pt.x * (ncols - 1) as f32).round() as usize).min(ncols - 1), pt.y)
            } else {
                (k % ncols, p.direction.project(*pt))
            };
            let d = self.columns[col].0 - pos;
            out[k] = if (0.0..0.03).contains(&d) {
                head_color
            } else if d >= 0.0 && d < tail {
                base.scale(1.0 - d / tail)
            } else {
                Rgb::BLACK
            };
        }
    }
}
