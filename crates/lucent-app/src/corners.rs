//! « Coins d'écran arrondis » (`screenCorners`, off by default): every screen looks rounded. Each corner of each
//! monitor gets a tiny layered window, `radius` px square, that paints black outside a quarter circle (anti-aliased,
//! per-pixel alpha through `UpdateLayeredWindow`). The windows are click-through (`WS_EX_TRANSPARENT`), never take
//! focus, stay topmost, and are left out of screen captures (`WDA_EXCLUDEFROMCAPTURE`), so screenshots, recordings and
//! the live glass's own desktop capture never see them.
//!
//! Plain Win32 on the event loop's thread (no GPU, no winit window): winit's message pump dispatches their messages,
//! and `DefWindowProcW` is all they need. `update` runs on the watcher's ticks: it rebuilds the windows when the
//! setting, the radius or the screens change, and hides a screen's corners while a fullscreen app or a game covers
//! it (`screenCornersHideFullscreen`), with the dock's own rule (`should_hide_for`).

use lucent_core::storage::settings::Settings;
use lucent_core::win32::dock::{d3d_fullscreen, foreground_info, should_hide_for};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, EnumDisplayMonitors, GetDC, GetMonitorInfoW, HDC, HGDIOBJ, HMONITOR, MONITORINFO, ReleaseDC, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, GW_HWNDPREV, GetForegroundWindow, GetWindow, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST,
    IsWindowVisible, PostMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, WM_CLOSE,
    SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowDisplayAffinity, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
    WDA_EXCLUDEFROMCAPTURE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{BOOL, w};

const CLASS: windows::core::PCWSTR = w!("LucentScreenCorner");
/// Samples per pixel side for the arc's anti-aliasing (4 x 4 = 16 coverage levels).
const SS: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// The corners the user asked for (none while the setting is off).
fn chosen(s: &Settings) -> Vec<Corner> {
    [
        (Corner::TopLeft, s.screen_corner_top_left),
        (Corner::TopRight, s.screen_corner_top_right),
        (Corner::BottomLeft, s.screen_corner_bottom_left),
        (Corner::BottomRight, s.screen_corner_bottom_right),
    ]
    .into_iter()
    .filter(|c| s.screen_corners && c.1)
    .map(|c| c.0)
    .collect()
}

/// One screen as the corners see it: its rectangle (physical px) and its scale.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Screen {
    rect: (i32, i32, i32, i32),
    scale: f64,
}

impl Screen {
    fn rect(&self) -> RECT {
        RECT { left: self.rect.0, top: self.rect.1, right: self.rect.2, bottom: self.rect.3 }
    }
}

struct Window {
    hwnd: HWND,
    screen: usize,
    shown: bool,
}

/// What the windows were built for; a change rebuilds them.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    radius: f64,
    corners: Vec<Corner>,
    screens: Vec<Screen>,
}

#[derive(Default)]
pub struct Corners {
    windows: Vec<Window>,
    built: Option<Key>,
    screens: Vec<Screen>,
}

impl Corners {
    /// Bring the corners in line with `settings` and the screens, then show or hide each screen's set.
    pub fn update(&mut self, settings: &Settings) {
        let corners = chosen(settings);
        if corners.is_empty() {
            return self.clear();
        }
        let key = Key { radius: settings.screen_corner_radius, corners, screens: screens() };
        if self.built.as_ref() != Some(&key) {
            self.rebuild(&key);
        }
        self.visibility(settings.screen_corners_hide_fullscreen);
    }

    /// Every corner window goes (the setting was turned off, or Lucent quits).
    pub fn clear(&mut self) {
        for w in self.windows.drain(..) {
            unsafe {
                let _ = DestroyWindow(w.hwnd);
            }
        }
        self.built = None;
        self.screens.clear();
    }

    fn rebuild(&mut self, key: &Key) {
        self.clear();
        register_class();
        for (i, screen) in key.screens.iter().enumerate() {
            let size = side(key.radius, screen.scale);
            let r = screen.rect();
            for &corner in &key.corners {
                let (x, y) = match corner {
                    Corner::TopLeft => (r.left, r.top),
                    Corner::TopRight => (r.right - size, r.top),
                    Corner::BottomLeft => (r.left, r.bottom - size),
                    Corner::BottomRight => (r.right - size, r.bottom - size),
                };
                match create(x, y, size, corner, true) {
                    Some(hwnd) => self.windows.push(Window { hwnd, screen: i, shown: false }),
                    None => eprintln!("lucent-obsidian: screen corner window could not be made"),
                }
            }
        }
        self.screens = key.screens.clone();
        self.built = Some(key.clone());
    }

    fn visibility(&mut self, hide_fullscreen: bool) {
        let fg = foreground_info(unsafe { GetForegroundWindow() });
        let d3d = hide_fullscreen && d3d_fullscreen();
        let own: Vec<HWND> = self.windows.iter().map(|w| w.hwnd).collect();
        for w in &mut self.windows {
            let Some(screen) = self.screens.get(w.screen) else { continue };
            let monitor = screen.rect();
            let covered = hide_fullscreen
                && (should_hide_for(fg.as_ref(), monitor, d3d) || fg.as_ref().is_some_and(|f| f.game && !f.own_process && f.monitor == monitor));
            unsafe {
                if covered {
                    if w.shown {
                        let _ = ShowWindow(w.hwnd, SW_HIDE);
                        w.shown = false;
                    }
                } else {
                    if !w.shown {
                        let _ = ShowWindow(w.hwnd, SW_SHOWNOACTIVATE);
                        w.shown = true;
                    }
                    // Another topmost window (a game launcher, a tooltip) may have come over it; otherwise it is left alone:
                    // putting a window on top makes Windows compose the screen again.
                    if !covered_by_another(w.hwnd, &own) {
                        continue;
                    }
                    let _ = SetWindowPos(w.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
            }
        }
    }
}

/// Does a visible window that is not a corner lie over this one?
fn covered_by_another(hwnd: HWND, own: &[HWND]) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return false;
        }
        let mut above = hwnd;
        // Windows above a topmost one are few; the bound only guards against the list changing under the walk.
        for _ in 0..256 {
            let Ok(next) = GetWindow(above, GW_HWNDPREV) else { return false };
            above = next;
            let mut o = RECT::default();
            if !own.contains(&above) && IsWindowVisible(above).as_bool() && GetWindowRect(above, &mut o).is_ok() && o.left < r.right && o.right > r.left && o.top < r.bottom && o.bottom > r.top {
                return true;
            }
        }
        false
    }
}

impl Drop for Corners {
    fn drop(&mut self) {
        self.clear();
    }
}

/// The window's side in physical px: the radius in logical px times the screen's scale.
fn side(radius: f64, scale: f64) -> i32 {
    (radius * scale).round().max(1.0) as i32
}

/// Opacity (0 .. 255) of pixel (x, y) of a `size` px corner: the share of the pixel outside the quarter circle whose
/// center is the corner's inner point and whose radius is `size`.
fn coverage(corner: Corner, size: u32, x: u32, y: u32) -> u8 {
    let n = size as f64;
    let (cx, cy) = match corner {
        Corner::TopLeft => (n, n),
        Corner::TopRight => (0.0, n),
        Corner::BottomLeft => (n, 0.0),
        Corner::BottomRight => (0.0, 0.0),
    };
    let mut outside = 0u32;
    for sy in 0..SS {
        for sx in 0..SS {
            let px = x as f64 + (sx as f64 + 0.5) / SS as f64;
            let py = y as f64 + (sy as f64 + 0.5) / SS as f64;
            if (px - cx).powi(2) + (py - cy).powi(2) > n * n {
                outside += 1;
            }
        }
    }
    (outside * 255 / (SS * SS)) as u8
}

/// Premultiplied BGRA, top-down: black, its alpha the coverage outside the arc.
fn pixels(corner: Corner, size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            out[((y * size + x) * 4 + 3) as usize] = coverage(corner, size, x, y);
        }
    }
    out
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // A graceful `taskkill` may pick a corner (they are the topmost windows): the sentinel answers for the app.
    if msg == WM_CLOSE {
        close_app();
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Pass a close request on to this process's sentinel, which restores the taskbar and quits.
fn close_app() {
    let mut prev: Option<HWND> = None;
    unsafe {
        while let Ok(hwnd) = FindWindowExW(None, prev, w!("LucentSentinelWindow"), None) {
            prev = Some(hwnd);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
        }
    }
}

fn register_class() {
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(proc),hInstance: module.into(), lpszClassName: CLASS, ..Default::default() };
        // A second registration fails with "class already exists": harmless.
        RegisterClassW(&class);
    }
}

/// `exclude`: left out of screen captures (always, but for the on-screen test that reads the pixels back).
fn create(x: i32, y: i32, size: i32, corner: Corner, exclude: bool) -> Option<HWND> {
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        // No title: screen sharing (browsers, Discord) lists every visible window that has one.
        let hwnd = CreateWindowExW(ex, CLASS, w!(""), WS_POPUP, x, y, size, size, None, None, Some(module.into()), None).ok()?;
        // Windows 10 2004+; older builds keep the corners capturable, which is only cosmetic.
        if exclude {
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
        if !paint(hwnd, x, y, size, corner) {
            let _ = DestroyWindow(hwnd);
            return None;
        }
        Some(hwnd)
    }
}

/// Hand the corner's bitmap to the layered window (once: it never changes until the next rebuild).
fn paint(hwnd: HWND, x: i32, y: i32, size: i32, corner: Corner) -> bool {
    let n = size as u32;
    let bgra = pixels(corner, n);
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let ok = match CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) if !bits.is_null() => {
                std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
                let old = SelectObject(mem, HGDIOBJ(bitmap.0));
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                let dst = POINT { x, y };
                let src = POINT { x: 0, y: 0 };
                let dim = SIZE { cx: size, cy: size };
                let done = UpdateLayeredWindow(hwnd, Some(screen), Some(&dst), Some(&dim), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok();
                SelectObject(mem, old);
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                done
            }
            _ => false,
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        ok
    }
}

/// Every monitor's rectangle and scale, in the order Windows lists them.
fn screens() -> Vec<Screen> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let list = unsafe { &mut *(out.0 as *mut Vec<Screen>) };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            let r = info.rcMonitor;
            list.push(Screen { rect: (r.left, r.top, r.right, r.bottom), scale: dx.max(96) as f64 / 96.0 });
        }
        BOOL(1)
    }
    let mut list: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outer_point_is_black_and_the_inner_point_clear() {
        let n = 16;
        assert_eq!(coverage(Corner::TopLeft, n, 0, 0), 255, "the screen's own corner is masked");
        assert_eq!(coverage(Corner::TopLeft, n, n - 1, n - 1), 0, "next to the arc's center the screen shows");
        assert_eq!(coverage(Corner::BottomRight, n, n - 1, n - 1), 255);
        assert_eq!(coverage(Corner::BottomRight, n, 0, 0), 0);
        assert_eq!(coverage(Corner::TopRight, n, n - 1, 0), 255);
        assert_eq!(coverage(Corner::BottomLeft, n, 0, n - 1), 255);
    }

    #[test]
    fn the_arc_is_anti_aliased_and_mirrored() {
        let n = 24;
        let edge: Vec<u8> = (0..n).map(|x| coverage(Corner::TopLeft, n, x, 7)).collect();
        assert!(edge.iter().any(|&a| a > 0 && a < 255), "some pixel is partly covered: {edge:?}");
        for y in 0..n {
            for x in 0..n {
                let tl = coverage(Corner::TopLeft, n, x, y);
                assert_eq!(tl, coverage(Corner::TopRight, n, n - 1 - x, y));
                assert_eq!(tl, coverage(Corner::BottomLeft, n, x, n - 1 - y));
                assert_eq!(tl, coverage(Corner::BottomRight, n, n - 1 - x, n - 1 - y));
            }
        }
    }

    /// A real corner window on the main screen's top-left corner, read back from the screen: black at the corner,
    /// untouched inside the arc. Shows a 48 px corner for a moment: `cargo test -p lucent-app corners -- --ignored`.
    #[test]
    #[ignore]
    fn a_corner_window_paints_black_on_screen() {
        use windows::Win32::Graphics::Gdi::GetPixel;
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};
        let pixel = |x: i32, y: i32| unsafe {
            let dc = GetDC(None);
            let c = GetPixel(dc, x, y).0;
            ReleaseDC(None, dc);
            c
        };
        let pump = || unsafe {
            let mut msg = MSG::default();
            for _ in 0..50 {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        let inside_before = pixel(44, 44);
        register_class();
        let hwnd = create(0, 0, 48, Corner::TopLeft, false).expect("corner window");
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        pump();
        let (corner, inside) = (pixel(1, 1), pixel(44, 44));
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        assert_eq!(corner & 0x00FF_FFFF, 0, "the screen's corner pixel is black (got {corner:#08x})");
        assert_eq!(inside, inside_before, "inside the arc the screen is untouched");
    }

    #[test]
    fn only_the_chosen_corners_are_made() {
        let mut s = Settings { screen_corners: true, ..Settings::default() };
        assert_eq!(chosen(&s).len(), 4, "all four until the user picks");
        (s.screen_corner_bottom_left, s.screen_corner_bottom_right) = (false, false);
        assert_eq!(chosen(&s), [Corner::TopLeft, Corner::TopRight]);
        s.screen_corner_top_left = false;
        assert_eq!(chosen(&s), [Corner::TopRight]);
        s.screen_corners = false;
        assert!(chosen(&s).is_empty(), "the main switch wins");
    }

    /// Browsers and Discord offer every visible window that has a title when a window is shared.
    #[test]
    fn a_corner_is_not_offered_for_screen_sharing() {
        use windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW;
        register_class();
        let hwnd = create(0, 0, 8, Corner::TopLeft, true).expect("corner window");
        let title = unsafe { GetWindowTextLengthW(hwnd) };
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        assert_eq!(title, 0, "a title would list the corner among the windows to share");
    }

    #[test]
    fn a_close_request_does_not_take_a_corner_away() {
        use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SendMessageW, WM_CLOSE};
        register_class();
        let hwnd = create(0, 0, 8, Corner::TopLeft, true).expect("corner window");
        let alive = unsafe {
            SendMessageW(hwnd, WM_CLOSE, None, None);
            IsWindow(Some(hwnd)).as_bool()
        };
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        assert!(alive, "closing is the app's to answer, not one corner's");
    }

    #[test]
    fn the_side_follows_the_screen_scale() {
        assert_eq!(side(14.0, 1.0), 14);
        assert_eq!(side(14.0, 1.5), 21);
        assert_eq!(side(0.1, 1.0), 1);
    }
}
