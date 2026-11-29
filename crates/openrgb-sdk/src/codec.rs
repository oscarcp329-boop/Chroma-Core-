//! Little-endian (de)serialisation of SDK payloads, version aware.

use crate::error::{Error, Result};
use crate::types::*;

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }
    pub fn bytes(&mut self, n: usize, what: &'static str) -> Result<&'a [u8]> {
        if self.remaining() < n {
            return Err(Error::Truncated(what));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    pub fn u16(&mut self, what: &'static str) -> Result<u16> {
        let b = self.bytes(2, what)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn u32(&mut self, what: &'static str) -> Result<u32> {
        let b = self.bytes(4, what)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn i32(&mut self, what: &'static str) -> Result<i32> {
        Ok(self.u32(what)? as i32)
    }
    /// u16 length (including NUL) followed by the bytes.
    pub fn string(&mut self, what: &'static str) -> Result<String> {
        let len = self.u16(what)? as usize;
        let raw = self.bytes(len, what)?;
        let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
        Ok(String::from_utf8_lossy(&raw[..end]).into_owned())
    }
    pub fn color(&mut self, what: &'static str) -> Result<Color> {
        Ok(Color::from_wire(self.u32(what)?))
    }
    pub fn colors(&mut self, what: &'static str) -> Result<Vec<Color>> {
        let n = self.u16(what)? as usize;
        if self.remaining() < n * 4 {
            return Err(Error::Truncated(what));
        }
        (0..n).map(|_| self.color(what)).collect()
    }
}

#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.u32(v as u32)
    }
    pub fn string(&mut self, s: &str) -> &mut Self {
        let bytes: Vec<u8> = s.bytes().filter(|&b| b != 0).collect();
        self.u16((bytes.len() + 1) as u16);
        self.buf.extend_from_slice(&bytes);
        self.buf.push(0);
        self
    }
    pub fn colors(&mut self, c: &[Color]) -> &mut Self {
        self.u16(c.len() as u16);
        for col in c {
            self.u32(col.to_wire());
        }
        self
    }
    /// Prefix the current buffer with its own total length (`data_size`
    /// fields in the spec count themselves).
    pub fn finish_sized(self) -> Vec<u8> {
        let total = (self.buf.len() + 4) as u32;
        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&total.to_le_bytes());
        out.extend_from_slice(&self.buf);
        out
    }
}

/// NUL-terminated string payload (client name, profile names).
pub fn cstring(s: &str) -> Vec<u8> {
    let mut v: Vec<u8> = s.bytes().filter(|&b| b != 0).collect();
    v.push(0);
    v
}

pub fn decode_mode(r: &mut Reader, ver: u32) -> Result<Mode> {
    let name = r.string("mode name")?;
    let value = r.i32("mode value")?;
    let flags = r.u32("mode flags")?;
    let speed_min = r.u32("mode speed_min")?;
    let speed_max = r.u32("mode speed_max")?;
    let (brightness_min, brightness_max) = if ver >= 3 {
        (r.u32("mode brightness_min")?, r.u32("mode brightness_max")?)
    } else {
        (0, 0)
    };
    let colors_min = r.u32("mode colors_min")?;
    let colors_max = r.u32("mode colors_max")?;
    let speed = r.u32("mode speed")?;
    let brightness = if ver >= 3 { r.u32("mode brightness")? } else { 0 };
    let direction = r.u32("mode direction")?;
    let color_mode = ColorMode::from(r.u32("mode color_mode")?);
    let colors = r.colors("mode colors")?;
    Ok(Mode {
        name,
        value,
        flags,
        speed_min,
        speed_max,
        brightness_min,
        brightness_max,
        colors_min,
        colors_max,
        speed,
        brightness,
        direction,
        color_mode,
        colors,
    })
}

pub fn encode_mode(w: &mut Writer, m: &Mode, ver: u32) {
    w.string(&m.name).i32(m.value).u32(m.flags).u32(m.speed_min).u32(m.speed_max);
    if ver >= 3 {
        w.u32(m.brightness_min).u32(m.brightness_max);
    }
    w.u32(m.colors_min).u32(m.colors_max).u32(m.speed);
    if ver >= 3 {
        w.u32(m.brightness);
    }
    w.u32(m.direction).u32(m.color_mode.to_wire()).colors(&m.colors);
}

fn decode_zone(r: &mut Reader, ver: u32) -> Result<Zone> {
    let name = r.string("zone name")?;
    let zone_type = ZoneType::from(r.i32("zone type")?);
    let leds_min = r.u32("zone leds_min")?;
    let leds_max = r.u32("zone leds_max")?;
    let leds_count = r.u32("zone leds_count")?;
    let matrix_len = r.u16("zone matrix_len")? as usize;
    let matrix = if matrix_len > 0 {
        let height = r.u32("matrix height")?;
        let width = r.u32("matrix width")?;
        let cells = (height as usize)
            .checked_mul(width as usize)
            .ok_or(Error::Protocol("matrix size overflow".into()))?;
        if cells * 4 + 8 != matrix_len {
            return Err(Error::Protocol(format!(
                "matrix length {matrix_len} does not match {height}x{width}"
            )));
        }
        let map = (0..cells).map(|_| r.u32("matrix data")).collect::<Result<Vec<_>>>()?;
        Some(MatrixMap { height, width, map })
    } else {
        None
    };
    let mut segments = Vec::new();
    if ver >= 4 {
        let n = r.u16("num segments")?;
        for _ in 0..n {
            segments.push(Segment {
                name: r.string("segment name")?,
                segment_type: r.i32("segment type")?,
                start_idx: r.u32("segment start")?,
                leds_count: r.u32("segment leds")?,
            });
        }
    }
    let flags = if ver >= 5 { r.u32("zone flags")? } else { 0 };
    Ok(Zone { name, zone_type, leds_min, leds_max, leds_count, matrix, segments, flags })
}

/// Decode a REQUEST_CONTROLLER_DATA response payload.
pub fn decode_controller(payload: &[u8], index: u32, ver: u32) -> Result<Controller> {
    let mut r = Reader::new(payload);
    let data_size = r.u32("data_size")? as usize;
    if data_size > payload.len() {
        return Err(Error::Truncated("controller data_size"));
    }
    let device_type = DeviceType::from(r.i32("device type")?);
    let name = r.string("name")?;
    let vendor = if ver >= 1 { r.string("vendor")? } else { String::new() };
    let description = r.string("description")?;
    let version = r.string("version")?;
    let serial = r.string("serial")?;
    let location = r.string("location")?;
    let num_modes = r.u16("num_modes")?;
    let active_mode = r.i32("active_mode")?;
    let modes = (0..num_modes).map(|_| decode_mode(&mut r, ver)).collect::<Result<Vec<_>>>()?;
    let num_zones = r.u16("num_zones")?;
    let zones = (0..num_zones).map(|_| decode_zone(&mut r, ver)).collect::<Result<Vec<_>>>()?;
    let num_leds = r.u16("num_leds")?;
    let leds = (0..num_leds)
        .map(|_| Ok(Led { name: r.string("led name")?, value: r.u32("led value")? }))
        .collect::<Result<Vec<_>>>()?;
    let colors = r.colors("colors")?;
    let mut led_alt_names = Vec::new();
    let mut flags = 0;
    if ver >= 5 {
        let n = r.u16("num led alt names")?;
        for _ in 0..n {
            led_alt_names.push(r.string("led alt name")?);
        }
        flags = r.u32("controller flags")?;
    }
    Ok(Controller {
        index,
        device_type,
        name,
        vendor,
        description,
        version,
        serial,
        location,
        active_mode,
        modes,
        zones,
        leds,
        colors,
        led_alt_names,
        flags,
    })
}

pub fn decode_profile_list(payload: &[u8]) -> Result<Vec<String>> {
    let mut r = Reader::new(payload);
    let _size = r.u32("profile data_size")?;
    let n = r.u16("num profiles")?;
    (0..n).map(|_| r.string("profile name")).collect()
}

pub fn encode_update_leds(colors: &[Color]) -> Vec<u8> {
    let mut w = Writer::new();
    w.colors(colors);
    w.finish_sized()
}

pub fn encode_update_zone_leds(zone: u32, colors: &[Color]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(zone).colors(colors);
    w.finish_sized()
}

pub fn encode_update_mode(mode_idx: i32, mode: &Mode, ver: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.i32(mode_idx);
    encode_mode(&mut w, mode, ver);
    w.finish_sized()
}

/// Encoder for a full controller block. Used by tests (fake server) and
/// kept public so integration tests of downstream crates can reuse it.
pub fn encode_controller(c: &Controller, ver: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.i32(c.device_type.to_wire());
    w.string(&c.name);
    if ver >= 1 {
        w.string(&c.vendor);
    }
    w.string(&c.description).string(&c.version).string(&c.serial).string(&c.location);
    w.u16(c.modes.len() as u16).i32(c.active_mode);
    for m in &c.modes {
        encode_mode(&mut w, m, ver);
    }
    w.u16(c.zones.len() as u16);
    for z in &c.zones {
        w.string(&z.name).i32(z.zone_type.to_wire()).u32(z.leds_min).u32(z.leds_max).u32(z.leds_count);
        match &z.matrix {
            Some(m) => {
                w.u16((8 + m.map.len() * 4) as u16).u32(m.height).u32(m.width);
                for v in &m.map {
                    w.u32(*v);
                }
            }
            None => {
                w.u16(0);
            }
        }
        if ver >= 4 {
            w.u16(z.segments.len() as u16);
            for s in &z.segments {
                w.string(&s.name).i32(s.segment_type).u32(s.start_idx).u32(s.leds_count);
            }
        }
        if ver >= 5 {
            w.u32(z.flags);
        }
    }
    w.u16(c.leds.len() as u16);
    for l in &c.leds {
        w.string(&l.name).u32(l.value);
    }
    w.colors(&c.colors);
    if ver >= 5 {
        w.u16(c.led_alt_names.len() as u16);
        for n in &c.led_alt_names {
            w.string(n);
        }
        w.u32(c.flags);
    }
    w.finish_sized()
}
