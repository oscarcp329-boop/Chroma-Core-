use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    /// Hue in turns (0..1, wraps).
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
    pub const WHITE: Rgb = Rgb { r: 255, g: 255, b: 255 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_f32(r: f32, g: f32, b: f32) -> Self {
        Self { r: to_u8(r), g: to_u8(g), b: to_u8(b) }
    }

    pub fn to_f32(self) -> [f32; 3] {
        [self.r as f32 / 255.0, self.g as f32 / 255.0, self.b as f32 / 255.0]
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        let s = match s.len() {
            3 => s.chars().flat_map(|c| [c, c]).collect::<String>(),
            6 => s.to_string(),
            _ => return None,
        };
        let v = u32::from_str_radix(&s, 16).ok()?;
        Some(Self::new((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn scale(self, k: f32) -> Self {
        let k = k.clamp(0.0, 1.0);
        let f = |c: u8| (c as f32 * k + 0.5) as u8;
        Self::new(f(self.r), f(self.g), f(self.b))
    }

    pub fn lerp(self, other: Rgb, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8;
        Self::new(f(self.r, other.r), f(self.g, other.g), f(self.b, other.b))
    }

    /// Saturating per-channel add.
    pub fn add(self, o: Rgb) -> Self {
        Self::new(self.r.saturating_add(o.r), self.g.saturating_add(o.g), self.b.saturating_add(o.b))
    }

    pub fn max(self, o: Rgb) -> Self {
        Self::new(self.r.max(o.r), self.g.max(o.g), self.b.max(o.b))
    }

    /// `s` = 1 keeps the colour, 0 gives luminance grey.
    pub fn desaturate(self, s: f32) -> Self {
        let [r, g, b] = self.to_f32();
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let s = s.clamp(0.0, 1.0);
        Self::from_f32(l + (r - l) * s, l + (g - l) * s, l + (b - l) * s)
    }

    pub fn to_hsv(self) -> Hsv {
        let [r, g, b] = self.to_f32();
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / d).rem_euclid(6.0) / 6.0
        } else if max == g {
            ((b - r) / d + 2.0) / 6.0
        } else {
            ((r - g) / d + 4.0) / 6.0
        };
        Hsv { h, s: if max == 0.0 { 0.0 } else { d / max }, v: max }
    }
}

impl Hsv {
    pub fn new(h: f32, s: f32, v: f32) -> Self {
        Self { h, s, v }
    }
    pub fn to_rgb(self) -> Rgb {
        let h = self.h.rem_euclid(1.0) * 6.0;
        let s = self.s.clamp(0.0, 1.0);
        let v = self.v.clamp(0.0, 1.0);
        let i = h.floor();
        let f = h - i;
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (r, g, b) = match i as i32 % 6 {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Rgb::from_f32(r, g, b)
    }
}

/// Sample a palette as a smooth loop (`t` wraps at 1).
pub fn palette_loop(colors: &[Rgb], t: f32) -> Rgb {
    match colors.len() {
        0 => Rgb::BLACK,
        1 => colors[0],
        n => {
            let x = t.rem_euclid(1.0) * n as f32;
            let i = x.floor() as usize % n;
            colors[i].lerp(colors[(i + 1) % n], x.fract())
        }
    }
}

/// Sample a palette as a clamped gradient (0 = first, 1 = last).
pub fn palette_ramp(colors: &[Rgb], t: f32) -> Rgb {
    match colors.len() {
        0 => Rgb::BLACK,
        1 => colors[0],
        n => {
            let x = t.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (x.floor() as usize).min(n - 2);
            colors[i].lerp(colors[i + 1], x - i as f32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_roundtrip() {
        assert_eq!(Rgb::from_hex("#7C3AED"), Some(Rgb::new(0x7C, 0x3A, 0xED)));
        assert_eq!(Rgb::from_hex("fff"), Some(Rgb::WHITE));
        assert_eq!(Rgb::from_hex("zz"), None);
        assert_eq!(Rgb::new(1, 2, 255).to_hex(), "#0102FF");
    }
    #[test]
    fn hsv_roundtrip() {
        for c in [Rgb::new(255, 0, 0), Rgb::new(10, 200, 90), Rgb::new(124, 58, 237)] {
            let back = c.to_hsv().to_rgb();
            assert!((back.r as i32 - c.r as i32).abs() <= 1);
            assert!((back.g as i32 - c.g as i32).abs() <= 1);
            assert!((back.b as i32 - c.b as i32).abs() <= 1);
        }
    }
}
