//! The panel stays the same logical size across monitors. Windows owns the
//! drag loop; snapping and width constraints only run in response to messages.

const PANEL_WIDTH: f64 = 360.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bounds { left: i32, top: i32, right: i32, bottom: i32 }

fn fit_x(work: Bounds, width: i32, margin: i32, left: Option<i32>) -> i32 {
    let slack = (work.right - work.left - width).max(0);
    let pad = margin.min(slack / 2);
    let min = work.left + pad;
    let max = work.left + slack - pad;
    left.unwrap_or(max).clamp(min, max)
}

fn dock_rect(work: Bounds, scale: f64, logical_height: f64, left: Option<i32>) -> Bounds {
    let width = (PANEL_WIDTH * scale).ceil().min(f64::from(work.right - work.left)) as i32;
    let bottom_gap = ((10.0 * scale).round() as i32).min((work.bottom - work.top - 1).max(0));
    let bottom = work.bottom - bottom_gap;
    let height = (logical_height * scale).ceil().min(f64::from(bottom - work.top)) as i32;
    let x = fit_x(work, width, (8.0 * scale).round() as i32, left);
    Bounds { left: x, top: bottom - height, right: x + width, bottom }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tauri::{Emitter, Position, WebviewWindow};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO,
        MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowRect, PostMessageW, SetWindowPos,
        SPI_SETWORKAREA, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, WM_APP, WM_DISPLAYCHANGE,
        WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_MOVING, WM_NCDESTROY,
        WM_SETTINGCHANGE, WM_WINDOWPOSCHANGED,
    };

    const SUBCLASS: usize = 0xA672;
    const REDOCK: u32 = WM_APP + 0x72;
    const POS_FLAGS: u32 = SWP_NOACTIVATE | SWP_NOZORDER;

    #[derive(Clone, Copy)]
    struct SavedPosition { monitor_point: POINT, logical_left: f64 }

    static DRAGGING: AtomicBool = AtomicBool::new(false);
    static LAST_MOVE_PING_MS: AtomicI64 = AtomicI64::new(0);
    static PLACEMENT: Mutex<Option<SavedPosition>> = Mutex::new(None);
    static HEIGHT: Mutex<f64> = Mutex::new(232.0);
    static WINDOW_REF: Mutex<Option<WebviewWindow>> = Mutex::new(None);

    fn now_ms() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn ping_backdrop(throttled: bool) {
        if throttled {
            let now = now_ms();
            let prev = LAST_MOVE_PING_MS.load(Ordering::Relaxed);
            if now - prev < 110 {
                return;
            }
            LAST_MOVE_PING_MS.store(now, Ordering::Relaxed);
        }
        if let Ok(guard) = WINDOW_REF.lock() {
            if let Some(win) = guard.as_ref() {
                let _ = win.emit("backdrop-dirty", ());
            }
        }
    }

    fn height() -> f64 {
        HEIGHT.lock().map(|h| *h).unwrap_or(232.0)
    }

    fn set_height(logical_height: f64) {
        if let Ok(mut h) = HEIGHT.lock() { *h = logical_height; }
    }

    fn window_scale(hwnd: HWND) -> f64 {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
    }

    fn work_area(monitor: HMONITOR) -> Option<Bounds> {
        if monitor.is_null() { return None; }
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 { return None; }
        let r = info.rcWork;
        Some(Bounds { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
    }

    fn window_bounds(hwnd: HWND) -> Option<RECT> {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        (unsafe { GetWindowRect(hwnd, &mut r) } != 0).then_some(r)
    }

    fn cursor() -> Option<POINT> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some(p)
    }

    fn monitor_at(point: POINT) -> HMONITOR {
        unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) }
    }

    fn monitor_of(hwnd: HWND) -> HMONITOR {
        unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
    }

    fn place(hwnd: HWND, monitor: HMONITOR, logical_height: f64, left: Option<i32>) -> Option<Bounds> {
        let work = work_area(monitor)?;
        let current = window_bounds(hwnd)?;
        // Move the still-hidden window to the target first, then read its real DPI.
        // Measuring the default monitor and later moving mixes two coordinate spaces.
        if monitor != monitor_of(hwnd) {
            unsafe {
                SetWindowPos(hwnd, ptr::null_mut(),
                    work.left + (work.right - work.left - (current.right - current.left)) / 2,
                    work.top + (work.bottom - work.top - (current.bottom - current.top)) / 2,
                    0, 0, POS_FLAGS | SWP_NOSIZE);
            }
        }
        let wanted = dock_rect(work, window_scale(hwnd), logical_height, left);
        let actual = window_bounds(hwnd)?;
        if (actual.left, actual.top, actual.right, actual.bottom) !=
            (wanted.left, wanted.top, wanted.right, wanted.bottom)
        {
            unsafe {
                SetWindowPos(hwnd, ptr::null_mut(), wanted.left, wanted.top,
                    wanted.right - wanted.left, wanted.bottom - wanted.top, POS_FLAGS);
            }
        }
        Some(wanted)
    }

    fn redock(hwnd: HWND, remember: bool) {
        let monitor = monitor_of(hwnd);
        let Some(left) = window_bounds(hwnd).map(|r| r.left) else { return };
        let Some(final_rect) = place(hwnd, monitor, height(), Some(left)) else { return };
        if remember {
            if let (Some(work), Ok(mut placement)) = (work_area(monitor), PLACEMENT.lock()) {
                *placement = Some(SavedPosition {
                    monitor_point: POINT { x: (work.left + work.right) / 2, y: (work.top + work.bottom) / 2 },
                    logical_left: f64::from(final_rect.left - work.left) / window_scale(hwnd),
                });
            }
        }
    }

    unsafe extern "system" fn window_hook(
        hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, _data: usize,
    ) -> LRESULT {
        match msg {
            WM_ENTERSIZEMOVE => DRAGGING.store(true, Ordering::Relaxed),
            WM_MOVING if l != 0 => {
                if let Some(work) = cursor().and_then(|point| work_area(monitor_at(point))) {
                    let rect = &mut *(l as *mut RECT);
                    let width = rect.right - rect.left;
                    rect.left = fit_x(work, width, 0, Some(rect.left));
                    rect.right = rect.left + width;
                    return 1;
                }
            }
            WM_EXITSIZEMOVE => {
                let result = DefSubclassProc(hwnd, msg, w, l);
                DRAGGING.store(false, Ordering::Relaxed);
                redock(hwnd, true);
                ping_backdrop(false);
                return result;
            }
            WM_WINDOWPOSCHANGED => {
                let result = DefSubclassProc(hwnd, msg, w, l);
                if dragging() {
                    ping_backdrop(true);
                }
                return result;
            }
            WM_DPICHANGED | WM_DISPLAYCHANGE => {
                // Let Tao finish DPI/WebView sizing before reapplying the bottom anchor.
                if !dragging() { PostMessageW(hwnd, REDOCK, 0, 0); }
            }
            WM_SETTINGCHANGE if w == SPI_SETWORKAREA as usize => {
                if !dragging() { PostMessageW(hwnd, REDOCK, 0, 0); }
            }
            REDOCK => {
                if !dragging() {
                    redock(hwnd, false);
                    ping_backdrop(false);
                }
                return 0;
            }
            WM_NCDESTROY => {
                DRAGGING.store(false, Ordering::Relaxed);
                if let Ok(mut guard) = WINDOW_REF.lock() {
                    *guard = None;
                }
                RemoveWindowSubclass(hwnd, Some(window_hook), id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }

    pub fn dragging() -> bool {
        DRAGGING.load(Ordering::Relaxed)
    }

    pub fn prepare(window: &WebviewWindow, anchor: Option<Position>, logical_height: f64) {
        let Ok(handle) = window.hwnd() else { return };
        let hwnd = handle.0;
        if let Ok(mut guard) = WINDOW_REF.lock() {
            *guard = Some(window.clone());
        }
        set_height(logical_height);
        unsafe { SetWindowSubclass(hwnd, Some(window_hook), SUBCLASS, 0); }

        let saved = PLACEMENT.lock().ok().and_then(|p| *p);
        let point = saved.map(|p| p.monitor_point).or_else(|| match anchor {
            Some(Position::Physical(p)) => Some(POINT { x: p.x, y: p.y }),
            _ => cursor(),
        });
        let monitor = point.map(monitor_at).unwrap_or_else(|| monitor_of(hwnd));
        // First pass establishes the destination DPI. Then restore the saved
        // offset, using the destination scale rather than the launch monitor's.
        if place(hwnd, monitor, logical_height, None).is_some() {
            if let (Some(saved), Some(work)) = (saved, work_area(monitor)) {
                let left = work.left + (saved.logical_left * window_scale(hwnd)).round() as i32;
                place(hwnd, monitor, logical_height, Some(left));
            }
        }
    }

    pub fn resize(window: &WebviewWindow, logical_height: f64) {
        set_height(logical_height);
        if !dragging() {
            if let Ok(hwnd) = window.hwnd() { redock(hwnd.0, false); }
        }
    }
}

#[cfg(windows)]
pub use platform::{dragging, prepare, resize};

#[cfg(not(windows))]
mod platform {
    use tauri::{LogicalSize, Position, WebviewWindow};
    pub fn dragging() -> bool { false }
    pub fn prepare(window: &WebviewWindow, _anchor: Option<Position>, h: f64) { resize(window, h); }
    pub fn resize(window: &WebviewWindow, h: f64) {
        let _ = window.set_size(LogicalSize::new(super::PANEL_WIDTH, h));
    }
}

#[cfg(not(windows))]
pub use platform::{dragging, prepare, resize};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_geometry_for_mixed_dpi_and_overflow() {
        let a = Bounds { left: 0, top: 0, right: 2560, bottom: 1380 };
        let b = Bounds { left: -2560, top: 1440, right: 0, bottom: 2968 };
        assert_eq!(dock_rect(a, 1.25, 232.0, None),
            Bounds { left: 2100, top: 1077, right: 2550, bottom: 1367 });
        assert_eq!(dock_rect(b, 1.5, 232.0, Some(-3000)),
            Bounds { left: -2548, top: 2605, right: -2008, bottom: 2953 });
        assert_eq!(dock_rect(b, 1.5, 232.0, Some(90)).right, -12);
    }
}
