use super::{axis, fill, wavelength};
use crate::color::{palette_loop, Hsv};
use crate::{cycles_per_second as cps, Effect, EffectParams, FrameInput, Layout, Rgb};

pub struct Static;
impl Effect for Static {
    fn render(&mut self, _: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        fill(out, p.color(0));
    }
}

/// Smooth fade in/out; with several colours each breath uses the next one.
pub struct Breathing;
impl Effect for Breathing {
    fn render(&mut self, i: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let phase = i.time as f32 * cps(p.speed) * 0.5;
        let idx = phase.floor() as usize % p.colors.len();
        let s = (phase.fract() * std::f32::consts::PI).sin();
        let floor = (100.0 - p.intensity) / 100.0 * 0.3;
        fill(out, p.color(idx).scale(floor + (1.0 - floor) * s * s));
    }
}

pub struct Rainbow;
impl Effect for Rainbow {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed) * 0.5;
        let w = wavelength(p.size) * 2.0;
        for (o, x) in out.iter_mut().zip(axis(l, p)) {
            *o = Hsv::new(x / w - t, 1.0, 1.0).to_rgb();
        }
    }
}

/// Every LED shows the same colour, travelling around the palette (or the
/// full hue wheel when only one colour is configured).
pub struct ColorCycle;
impl Effect for ColorCycle {
    fn render(&mut self, i: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed) * 0.25;
        let c = if p.colors.len() > 1 { palette_loop(&p.colors, t) } else { Hsv::new(t, 1.0, 1.0).to_rgb() };
        fill(out, c);
    }
}

/// Sharp attack, exponential decay.
pub struct Pulse;
impl Effect for Pulse {
    fn render(&mut self, i: &FrameInput, _: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let phase = i.time as f32 * cps(p.speed);
        let idx = phase.floor() as usize % p.colors.len();
        let decay = 2.0 + p.intensity / 10.0;
        fill(out, p.color(idx).scale((-phase.fract() * decay).exp()));
    }
}

/// Sine wave of colour 1 travelling over colour 2 (or black).
pub struct Wave;
impl Effect for Wave {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed);
        let w = wavelength(p.size);
        let fg = p.color(0);
        let bg = if p.colors.len() > 1 { p.color(1) } else { Rgb::BLACK };
        let sharp = 1.0 + p.intensity / 25.0;
        for (o, x) in out.iter_mut().zip(axis(l, p)) {
            let s = (0.5 + 0.5 * ((x / w - t) * std::f32::consts::TAU).sin()).powf(sharp);
            *o = bg.lerp(fg, s);
        }
    }
}

/// Slow crossfade through the palette with a slight positional lag.
pub struct ColorShift;
impl Effect for ColorShift {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        let t = i.time as f32 * cps(p.speed) * 0.2;
        let spread = p.size / 100.0 * 0.5;
        let pal: Vec<Rgb> = if p.colors.len() > 1 {
            p.colors.clone()
        } else {
            vec![p.color(0), Hsv { h: p.color(0).to_hsv().h + 0.5, ..p.color(0).to_hsv() }.to_rgb()]
        };
        for (o, x) in out.iter_mut().zip(axis(l, p)) {
            *o = palette_loop(&pal, t + x * spread);
        }
    }
}
