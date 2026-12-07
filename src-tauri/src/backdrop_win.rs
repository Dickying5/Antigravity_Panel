use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::WebviewWindow;

const MAX_LOGICAL_WIDTH: u32 = 360;
const BEZEL_LOGICAL_PX: u32 = 14;
const TOAST_LANE_LOGICAL_H: f64 = 58.0;

#[derive(Debug, Clone, Serialize)]
pub struct BackdropCapture {
    pub data_url: String,
    pub phys_height: u32,
    pub scale_factor: f64,
    pub revision: u32,
    pub includes_toast: bool,
    pub edge_luma: f32,
}

struct CachedFrame {
    sparse_hash: u64,
    rgb_hash: u64,
    geom: (i32, i32, i32, i32),
    includes_toast: bool,
    capture: BackdropCapture,
}

pub struct BackdropSession {
    #[cfg(windows)]
    gdi: Mutex<win::GdiCapturer>,
    cache: Mutex<Option<CachedFrame>>,
}

impl BackdropSession {
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            gdi: Mutex::new(win::GdiCapturer::new()),
            cache: Mutex::new(None),
        }
    }

    pub fn latest(&self) -> Option<BackdropCapture> {
        self.cache
            .lock()
            .ok()?
            .as_ref()
            .map(|entry| entry.capture.clone())
    }
}

/// Downsamples HiDPI captures cleanly to 1x logical width (<= 360px) so curved rim refraction
/// keeps crisp text edges while cutting PNG size & decode cost by up to 4x on 200% displays.
fn encode_bgra_png(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    src_pitch: usize,
    scale: f64,
    revision: u32,
    includes_toast: bool,
    prev_rgb_hash: Option<u64>,
) -> Option<(Option<BackdropCapture>, u64)> {
    if src_w == 0 || src_h == 0 || src_pitch < (src_w as usize) * 4 {
        return None;
    }
    if src.len() < (src_h as usize - 1) * src_pitch + (src_w as usize) * 4 {
        return None;
    }

    let safe_scale = if scale.is_finite() && scale > 0.25 { scale } else { 1.0 };
    let logical_h = src_h as f64 / safe_scale;
    let dst_w = ((src_w as f64 / safe_scale).round() as u32)
        .clamp(1, MAX_LOGICAL_WIDTH)
        .min(src_w);
    let dst_h = ((src_h as f64 * (dst_w as f64 / src_w as f64)).round() as u32)
        .max(1)
        .min(src_h);

    let panel_y0 = if includes_toast && logical_h > TOAST_LANE_LOGICAL_H {
        ((TOAST_LANE_LOGICAL_H / logical_h) * f64::from(dst_h)).round() as u32
    } else {
        0
    };
    let panel_h = dst_h.saturating_sub(panel_y0).max(1);
    let bezel_x = ((BEZEL_LOGICAL_PX as f64) * (dst_w as f64 / MAX_LOGICAL_WIDTH as f64))
        .round()
        .max(4.0) as u32;
    let bezel_y = ((BEZEL_LOGICAL_PX as f64) * (dst_h as f64 / logical_h.max(1.0)))
        .round()
        .max(4.0) as u32;

    let mut rgb = vec![0u8; (dst_w as usize) * (dst_h as usize) * 3];
    let mut bezel_sum: u64 = 0;
    let mut bezel_cnt: u64 = 0;
    let mut total_sum: u64 = 0;
    let mut total_cnt: u64 = 0;
    let mut hash: u64 = 0xcbf29ce484222325;

    if dst_w == src_w && dst_h == src_h {
        for y in 0..dst_h {
            let src_row = &src[(y as usize) * src_pitch..];
            let dst_row = &mut rgb[(y as usize) * (dst_w as usize) * 3..];
            let in_panel = y >= panel_y0;
            let py = y.saturating_sub(panel_y0);
            let y_bezel = in_panel && (py < bezel_y || py + bezel_y >= panel_h);
            for x in 0..dst_w {
                let s = (x as usize) * 4;
                let d = (x as usize) * 3;
                let b = src_row[s];
                let g = src_row[s + 1];
                let r = src_row[s + 2];
                dst_row[d] = r;
                dst_row[d + 1] = g;
                dst_row[d + 2] = b;

                let q = ((r >> 2) as u64) | (((g >> 2) as u64) << 8) | (((b >> 2) as u64) << 16);
                hash ^= q;
                hash = hash.wrapping_mul(0x100000001b3);

                if in_panel {
                    let luma = (54u64 * r as u64 + 183u64 * g as u64 + 19u64 * b as u64) >> 8;
                    total_sum += luma;
                    total_cnt += 1;
                    if y_bezel || x < bezel_x || x + bezel_x >= dst_w {
                        bezel_sum += luma;
                        bezel_cnt += 1;
                    }
                }
            }
        }
    } else {
        for dy in 0..dst_h {
            let sy0 = ((dy as u64 * src_h as u64) / dst_h as u64) as u32;
            let sy1 = ((((dy + 1) as u64 * src_h as u64) / dst_h as u64) as u32)
                .max(sy0 + 1)
                .min(src_h);
            let dst_row = &mut rgb[(dy as usize) * (dst_w as usize) * 3..];
            let in_panel = dy >= panel_y0;
            let py = dy.saturating_sub(panel_y0);
            let y_bezel = in_panel && (py < bezel_y || py + bezel_y >= panel_h);
            for dx in 0..dst_w {
                let sx0 = ((dx as u64 * src_w as u64) / dst_w as u64) as u32;
                let sx1 = ((((dx + 1) as u64 * src_w as u64) / dst_w as u64) as u32)
                    .max(sx0 + 1)
                    .min(src_w);
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                let count = (sx1 - sx0) * (sy1 - sy0);
                for sy in sy0..sy1 {
                    let row_base = (sy as usize) * src_pitch;
                    for sx in sx0..sx1 {
                        let off = row_base + (sx as usize) * 4;
                        sb += src[off] as u32;
                        sg += src[off + 1] as u32;
                        sr += src[off + 2] as u32;
                    }
                }
                let r = (sr / count) as u8;
                let g = (sg / count) as u8;
                let b = (sb / count) as u8;
                let d = (dx as usize) * 3;
                dst_row[d] = r;
                dst_row[d + 1] = g;
                dst_row[d + 2] = b;

                let q = ((r >> 2) as u64) | (((g >> 2) as u64) << 8) | (((b >> 2) as u64) << 16);
                hash ^= q;
                hash = hash.wrapping_mul(0x100000001b3);

                if in_panel {
                    let luma = (54u64 * r as u64 + 183u64 * g as u64 + 19u64 * b as u64) >> 8;
                    total_sum += luma;
                    total_cnt += 1;
                    if y_bezel || dx < bezel_x || dx + bezel_x >= dst_w {
                        bezel_sum += luma;
                        bezel_cnt += 1;
                    }
                }
            }
        }
    }

    if prev_rgb_hash == Some(hash) {
        return Some((None, hash));
    }

    let total_mean = if total_cnt > 0 {
        total_sum as f32 / (total_cnt as f32 * 255.0)
    } else {
        0.0
    };
    let bezel_mean = if bezel_cnt > 0 {
        bezel_sum as f32 / (bezel_cnt as f32 * 255.0)
    } else {
        total_mean
    };
    let edge_luma = (0.72 * bezel_mean + 0.28 * total_mean).clamp(0.0, 1.0);

    let mut png_bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut png_bytes, dst_w, dst_h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header().ok()?.write_image_data(&rgb).ok()?;

    let capture = BackdropCapture {
        data_url: format!("data:image/png;base64,{}", B64.encode(&png_bytes)),
        phys_height: src_h,
        scale_factor: safe_scale,
        revision,
        includes_toast,
        edge_luma,
    };
    Some((Some(capture), hash))
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::mem;
    use std::ptr;
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HBITMAP,
        HDC, HGDIOBJ, SRCCOPY,
    };
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowDisplayAffinity, GetWindowRect, IsWindow, SetWindowDisplayAffinity,
        WDA_EXCLUDEFROMCAPTURE,
    };

    static CAPTURE_EXCLUDED: AtomicBool = AtomicBool::new(false);

    /// Sets `WDA_EXCLUDEFROMCAPTURE` once per window lifetime so desktop sampling needs
    /// zero `DwmFlush()` stalls and zero attribute toggling.
    pub fn exclude_panel_window(hwnd: HWND) -> bool {
        if windows_version::OsVersion::current().build < 19041 {
            CAPTURE_EXCLUDED.store(false, Ordering::Relaxed);
            return false;
        }
        unsafe {
            let mut current = 0u32;
            if GetWindowDisplayAffinity(hwnd, &mut current) != 0
                && current == WDA_EXCLUDEFROMCAPTURE
            {
                CAPTURE_EXCLUDED.store(true, Ordering::Relaxed);
                return true;
            }
            let ok = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0;
            CAPTURE_EXCLUDED.store(ok, Ordering::Relaxed);
            ok
        }
    }

    pub fn is_excluded(hwnd: HWND) -> bool {
        CAPTURE_EXCLUDED.load(Ordering::Relaxed) || exclude_panel_window(hwnd)
    }

    pub fn query_rect(hwnd: HWND, include_toast: bool) -> Option<((i32, i32, i32, i32), f64)> {
        unsafe {
            if IsWindow(hwnd) == 0 {
                return None;
            }
            let mut r: RECT = mem::zeroed();
            if GetWindowRect(hwnd, &mut r) == 0 {
                return None;
            }
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 };
            let top_px = if include_toast {
                0
            } else {
                (TOAST_LANE_LOGICAL_H * scale).round() as i32
            };
            let w = r.right - r.left;
            let h = (r.bottom - r.top) - top_px;
            if w <= 0 || h <= 0 {
                return None;
            }
            Some(((r.left, r.top + top_px, w, h), scale))
        }
    }

    /// Persistent DIBSection surface: `BitBlt` writes straight into mapped memory
    /// with zero per-frame bitmap allocation and zero `GetDIBits` copy.
    pub struct GdiCapturer {
        mem_dc: HDC,
        bmp: HBITMAP,
        old_obj: HGDIOBJ,
        bits: *const u8,
        width: i32,
        height: i32,
    }

    // GDI handles here are strictly guarded by a `Mutex` and only accessed one thread at a time.
    unsafe impl Send for GdiCapturer {}

    impl GdiCapturer {
        pub fn new() -> Self {
            Self {
                mem_dc: ptr::null_mut(),
                bmp: ptr::null_mut(),
                old_obj: ptr::null_mut(),
                bits: ptr::null(),
                width: 0,
                height: 0,
            }
        }

        fn release(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() && !self.old_obj.is_null() {
                    SelectObject(self.mem_dc, self.old_obj);
                    self.old_obj = ptr::null_mut();
                }
                if !self.bmp.is_null() {
                    DeleteObject(self.bmp);
                    self.bmp = ptr::null_mut();
                }
                if !self.mem_dc.is_null() {
                    DeleteDC(self.mem_dc);
                    self.mem_dc = ptr::null_mut();
                }
            }
            self.bits = ptr::null();
            self.width = 0;
            self.height = 0;
        }

        fn ensure(&mut self, screen_dc: HDC, width: i32, height: i32) -> bool {
            if !self.mem_dc.is_null()
                && !self.bmp.is_null()
                && !self.bits.is_null()
                && self.width == width
                && self.height == height
            {
                return true;
            }
            self.release();
            unsafe {
                let mem_dc = CreateCompatibleDC(screen_dc);
                if mem_dc.is_null() {
                    return false;
                }
                let mut bmi: BITMAPINFO = mem::zeroed();
                bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = width;
                bmi.bmiHeader.biHeight = -height;
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB;

                let mut bits: *mut c_void = ptr::null_mut();
                let bmp = CreateDIBSection(
                    screen_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits,
                    ptr::null_mut(),
                    0,
                );
                if bmp.is_null() || bits.is_null() {
                    if !bmp.is_null() {
                        DeleteObject(bmp);
                    }
                    DeleteDC(mem_dc);
                    return false;
                }
                let old_obj = SelectObject(mem_dc, bmp);
                if old_obj.is_null() {
                    DeleteObject(bmp);
                    DeleteDC(mem_dc);
                    return false;
                }
                self.mem_dc = mem_dc;
                self.bmp = bmp;
                self.old_obj = old_obj;
                self.bits = bits as *const u8;
                self.width = width;
                self.height = height;
                true
            }
        }

        pub fn bitblt(&mut self, rect: (i32, i32, i32, i32)) -> Option<(&[u8], u64)> {
            let (x, y, width, height) = rect;
            if width <= 0 || height <= 0 {
                return None;
            }
            unsafe {
                let screen_dc = GetDC(ptr::null_mut());
                if screen_dc.is_null() {
                    return None;
                }
                if !self.ensure(screen_dc, width, height) {
                    ReleaseDC(ptr::null_mut(), screen_dc);
                    return None;
                }
                let ok = BitBlt(
                    self.mem_dc,
                    0,
                    0,
                    width,
                    height,
                    screen_dc,
                    x,
                    y,
                    SRCCOPY | CAPTUREBLT,
                ) != 0;
                ReleaseDC(ptr::null_mut(), screen_dc);
                if !ok {
                    return None;
                }
                let pitch = (width as usize) * 4;
                let slice = std::slice::from_raw_parts(self.bits, pitch * (height as usize));

                // Fast sparse quantized fingerprint (<0.02ms): skips PNG encoding & IPC when unchanged.
                let mut sparse: u64 = 0xcbf29ce484222325;
                let mut sy = 0usize;
                while sy < height as usize {
                    let row = sy * pitch;
                    let mut sx = 0usize;
                    while sx < width as usize {
                        let off = row + sx * 4;
                        let q = ((slice[off] >> 2) as u64)
                            | (((slice[off + 1] >> 2) as u64) << 8)
                            | (((slice[off + 2] >> 2) as u64) << 16);
                        sparse ^= q;
                        sparse = sparse.wrapping_mul(0x100000001b3);
                        sx += 4;
                    }
                    sy += 4;
                }
                Some((slice, sparse))
            }
        }
    }

    impl Drop for GdiCapturer {
        fn drop(&mut self) {
            self.release();
        }
    }
}

#[cfg(windows)]
pub fn prepare_panel_exclusion(window: &WebviewWindow) -> bool {
    window
        .hwnd()
        .ok()
        .is_some_and(|h| win::exclude_panel_window(h.0))
}

#[cfg(windows)]
pub fn sample_backdrop(
    session: &BackdropSession,
    window: &WebviewWindow,
    visible: bool,
    applied_revision: Option<u32>,
    include_toast: bool,
) -> Option<BackdropCapture> {
    let hwnd = window.hwnd().ok()?.0;
    if visible && !win::is_excluded(hwnd) {
        return None;
    }
    let (rect, scale) = win::query_rect(hwnd, include_toast)?;
    let mut gdi = session.gdi.lock().ok()?;
    let (bgra, sparse_hash) = gdi.bitblt(rect)?;

    let mut cache = session.cache.lock().ok()?;
    if let Some(prev) = cache.as_ref() {
        if prev.includes_toast == include_toast
            && prev.geom == rect
            && prev.sparse_hash == sparse_hash
        {
            return (applied_revision != Some(prev.capture.revision))
                .then(|| prev.capture.clone());
        }
    }

    let prev_rgb_hash = cache
        .as_ref()
        .filter(|prev| prev.includes_toast == include_toast && prev.geom == rect)
        .map(|prev| prev.rgb_hash);
    let next_rev = cache
        .as_ref()
        .map_or(1, |prev| prev.capture.revision.wrapping_add(1).max(1));
    let (maybe_capture, rgb_hash) = encode_bgra_png(
        bgra,
        rect.2 as u32,
        rect.3 as u32,
        (rect.2 as usize) * 4,
        scale,
        next_rev,
        include_toast,
        prev_rgb_hash,
    )?;

    let Some(capture) = maybe_capture else {
        let prev = cache.as_mut()?;
        prev.sparse_hash = sparse_hash;
        return (applied_revision != Some(prev.capture.revision)).then(|| prev.capture.clone());
    };

    *cache = Some(CachedFrame {
        sparse_hash,
        rgb_hash,
        geom: rect,
        includes_toast: include_toast,
        capture: capture.clone(),
    });
    Some(capture)
}

#[cfg(not(windows))]
pub fn prepare_panel_exclusion(_window: &WebviewWindow) -> bool {
    false
}

#[cfg(not(windows))]
pub fn sample_backdrop(
    _session: &BackdropSession,
    _window: &WebviewWindow,
    _visible: bool,
    _applied_revision: Option<u32>,
    _include_toast: bool,
) -> Option<BackdropCapture> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_bgra_png_downsamples_hidpi_and_computes_luma() {
        let w = 720u32;
        let h = 560u32;
        let white = vec![255u8; (w * h * 4) as usize];
        let (cap_white, hash_white) =
            encode_bgra_png(&white, w, h, (w * 4) as usize, 2.0, 1, false, None).unwrap();
        let cap_white = cap_white.unwrap();
        assert!(cap_white.data_url.starts_with("data:image/png;base64,"));
        assert_eq!(cap_white.phys_height, 560);
        assert!(cap_white.edge_luma > 0.99);

        // Identical hash skips PNG encoding completely.
        let (skipped, _) =
            encode_bgra_png(&white, w, h, (w * 4) as usize, 2.0, 2, false, Some(hash_white))
                .unwrap();
        assert!(skipped.is_none());

        let black = vec![0u8; (360 * 280 * 4) as usize];
        let (cap_dark, hash_dark) =
            encode_bgra_png(&black, 360, 280, 360 * 4, 1.0, 2, true, None).unwrap();
        let cap_dark = cap_dark.unwrap();
        assert!(cap_dark.includes_toast);
        assert!(cap_dark.edge_luma < 0.01);
        assert_ne!(hash_white, hash_dark);
    }
}
