//! Low-resolution screen sampling for Ambient Lighting.
//!
//! Windows: GDI `StretchBlt` of the primary monitor into a 64x36 bitmap
//! (HALFTONE averaging). Runs only while an effect needs it.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chroma_effects::ScreenSample;

pub const WIDTH: usize = 64;
pub const HEIGHT: usize = 36;

#[derive(Clone, Default)]
pub struct ScreenHub {
    latest: Arc<Mutex<Option<ScreenSample>>>,
    running: Arc<std::sync::atomic::AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl ScreenHub {
    pub fn supported() -> bool {
        cfg!(windows)
    }

    pub fn latest(&self) -> Option<ScreenSample> {
        self.latest.lock().ok().and_then(|g| g.clone())
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    /// Start or stop sampling depending on demand.
    pub fn set_demand(&self, wanted: bool) {
        use std::sync::atomic::Ordering;
        if !wanted {
            self.running.store(false, Ordering::SeqCst);
            return;
        }
        if !Self::supported() {
            if let Ok(mut e) = self.last_error.lock() {
                *e = Some("Screen capture is only implemented on Windows.".into());
            }
            return;
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let hub = self.clone();
        std::thread::Builder::new()
            .name("chroma-screen".into())
            .spawn(move || {
                while hub.running.load(Ordering::SeqCst) {
                    match capture() {
                        Ok(s) => {
                            if let Ok(mut g) = hub.latest.lock() {
                                *g = Some(s);
                            }
                        }
                        Err(e) => {
                            if let Ok(mut g) = hub.last_error.lock() {
                                *g = Some(e);
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(33));
                }
                if let Ok(mut g) = hub.latest.lock() {
                    *g = None;
                }
            })
            .ok();
    }
}

#[cfg(windows)]
fn capture() -> Result<ScreenSample, String> {
    use chroma_effects::Rgb;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return Err("GetDC failed".into());
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, WIDTH as i32, HEIGHT as i32);
        let old = SelectObject(mem, bmp as HGDIOBJ);
        SetStretchBltMode(mem, HALFTONE);
        let ok = StretchBlt(mem, 0, 0, WIDTH as i32, HEIGHT as i32, screen, 0, 0, sw, sh, SRCCOPY);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = WIDTH as i32;
        info.bmiHeader.biHeight = -(HEIGHT as i32); // top-down
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut buf = vec![0u8; WIDTH * HEIGHT * 4];
        let lines = GetDIBits(mem, bmp, 0, HEIGHT as u32, buf.as_mut_ptr() as *mut _, &mut info, DIB_RGB_COLORS);
        SelectObject(mem, old);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
        if ok == 0 || lines == 0 {
            return Err("screen capture failed (StretchBlt/GetDIBits)".into());
        }
        let pixels = buf.chunks_exact(4).map(|p| Rgb::new(p[2], p[1], p[0])).collect();
        Ok(ScreenSample { width: WIDTH, height: HEIGHT, pixels })
    }
}

#[cfg(not(windows))]
fn capture() -> Result<ScreenSample, String> {
    Err("Screen capture is only implemented on Windows.".into())
}
