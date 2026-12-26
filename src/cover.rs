//! Decides whether anyone could currently see the wallpaper.

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// Parts of `r` not covered by `c`.
fn subtract(r: RECT, c: RECT, out: &mut Vec<RECT>) {
    let i = RECT {
        left: r.left.max(c.left),
        top: r.top.max(c.top),
        right: r.right.min(c.right),
        bottom: r.bottom.min(c.bottom),
    };
    if i.left >= i.right || i.top >= i.bottom {
        out.push(r);
        return;
    }
    let parts = [
        RECT { bottom: i.top, ..r },
        RECT { top: i.bottom, ..r },
        RECT {
            right: i.left,
            top: i.top,
            bottom: i.bottom,
            ..r
        },
        RECT {
            left: i.right,
            top: i.top,
            bottom: i.bottom,
            ..r
        },
    ];
    out.extend(
        parts
            .into_iter()
            .filter(|p| p.left < p.right && p.top < p.bottom),
    );
}

fn area(r: &RECT) -> i64 {
    (r.right - r.left) as i64 * (r.bottom - r.top) as i64
}

/// True if `windows` hide all but 1% of `screen` (borders leave thin gaps).
fn hides(screen: RECT, windows: &[RECT]) -> bool {
    let mut free = vec![screen];
    for &w in windows {
        let mut next = Vec::new();
        for r in free {
            subtract(r, w, &mut next);
        }
        free = next;
    }
    free.iter().map(area).sum::<i64>() * 100 <= area(&screen)
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// Visible, opaque, and not part of the shell.
fn blocks_view(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if ex.contains(WS_EX_TRANSPARENT) || ex.contains(WS_EX_NOACTIVATE) {
            return false;
        }
        if ex.contains(WS_EX_LAYERED) {
            let (mut key, mut alpha, mut flags) =
                (COLORREF(0), 0u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            let known =
                GetLayeredWindowAttributes(h, Some(&mut key), Some(&mut alpha), Some(&mut flags))
                    .is_ok();
            // Per-pixel transparency is how overlays are drawn.
            if !known || flags.contains(LWA_COLORKEY) || (flags.contains(LWA_ALPHA) && alpha < 255)
            {
                return false;
            }
        }
        // Cloaked: on another virtual desktop, or a suspended store app.
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        cloaked == 0
            && !matches!(
                class_of(h).as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "XamlExplorerHostIslandWindow"
            )
    }
}

unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
    if blocks_view(h) {
        let mut r = RECT::default();
        let size = size_of::<RECT>() as u32;
        unsafe {
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size)
                .is_ok()
            {
                (*(lp.0 as *mut Vec<RECT>)).push(r);
            }
        }
    }
    true.into()
}

/// True if windows hide all of these areas, each a monitor without its taskbar.
pub fn desktop_hidden(mut areas: impl Iterator<Item = RECT>) -> bool {
    let mut list: Vec<RECT> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut list as isize)) };
    areas.all(|a| hides(a, &list))
}

/// True if the active window fills a whole monitor, as games and videos do.
pub fn fullscreen_app() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || !blocks_view(h) {
            return false;
        }
        // On a monitor without a taskbar an ordinary maximised window also fills it.
        let style = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
        if style.contains(WS_MAXIMIZE) && style.contains(WS_CAPTION) {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut r = RECT::default();
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info).as_bool()
            || GetWindowRect(h, &mut r).is_err()
        {
            return false;
        }
        let m = info.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn full_cover_and_split_screen_hide_the_desktop() {
        let s = r(0, 0, 1920, 1032);
        assert!(hides(s, &[r(-8, -8, 1928, 1040)]));
        assert!(hides(s, &[r(0, 0, 960, 1032), r(960, 0, 1920, 1032)]));
        assert!(hides(s, &[r(1, 0, 959, 1031), r(961, 0, 1919, 1031)]));
    }

    #[test]
    fn visible_parts_keep_it_playing() {
        let s = r(0, 0, 1920, 1032);
        assert!(!hides(s, &[]));
        assert!(!hides(s, &[r(0, 0, 960, 1032)]));
        assert!(!hides(s, &[r(100, 100, 1820, 932)]));
        // A maximised window on another monitor.
        assert!(!hides(s, &[r(-1920, 0, 0, 1080)]));
    }
}
