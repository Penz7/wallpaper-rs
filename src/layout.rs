//! Which part of a picture goes where, for one or several monitors.

use windows::Win32::Foundation::RECT;

use crate::config::{Fit, MONITOR_ALL, MONITOR_SPAN};
use crate::monitors::{self, Monitor};

type Size = (u32, u32);

/// One monitor's share of the picture.
#[derive(Clone, Debug)]
pub struct Target {
    pub monitor: Monitor,
    /// Size of the area the whole picture is placed on.
    pub canvas: Size,
    /// The part of that area this monitor shows.
    pub part: RECT,
}

fn all(s: Size) -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: s.0 as i32,
        bottom: s.1 as i32,
    }
}

/// Monitors to use for a `Settings::monitor` value.
pub fn targets(choice: &str) -> Vec<Target> {
    let monitors = match choice {
        MONITOR_ALL | MONITOR_SPAN => monitors::list(),
        name => vec![monitors::find(name)],
    };
    split(monitors, choice == MONITOR_SPAN)
}

fn split(monitors: Vec<Monitor>, span: bool) -> Vec<Target> {
    let left = monitors.iter().map(|m| m.rect.left).min().unwrap_or(0);
    let top = monitors.iter().map(|m| m.rect.top).min().unwrap_or(0);
    let right = monitors.iter().map(|m| m.rect.right).max().unwrap_or(0);
    let bottom = monitors.iter().map(|m| m.rect.bottom).max().unwrap_or(0);
    let place = |monitor: Monitor| {
        let r = monitor.rect;
        let (canvas, part) = if span {
            let part = RECT {
                left: r.left - left,
                top: r.top - top,
                right: r.right - left,
                bottom: r.bottom - top,
            };
            (((right - left) as u32, (bottom - top) as u32), part)
        } else {
            (monitor.size(), all(monitor.size()))
        };
        Target {
            monitor,
            canvas,
            part,
        }
    };
    monitors.into_iter().map(place).collect()
}

/// Largest centred part of `src` with the shape of `dst`.
pub fn cover(src: Size, dst: Size) -> RECT {
    let (sw, sh, dw, dh) = (src.0 as u64, src.1 as u64, dst.0 as u64, dst.1 as u64);
    let (w, h) = if sw * dh > sh * dw {
        (sh * dw / dh, sh)
    } else {
        (sw, sw * dh / dw)
    };
    let (x, y) = ((sw - w) / 2, (sh - h) / 2);
    RECT {
        left: x as i32,
        top: y as i32,
        right: (x + w) as i32,
        bottom: (y + h) as i32,
    }
}

/// The source area to draw and where to draw it on the target's own screen,
/// or `None` if this monitor only shows a black bar.
pub fn slice(src: Size, target: &Target, fit: Fit) -> Option<(RECT, RECT)> {
    let canvas = target.canvas;
    let (from, to) = match fit {
        Fit::Fill => (cover(src, canvas), all(canvas)),
        // The largest part of the canvas with the video's shape.
        Fit::Whole => (all(src), cover(canvas, src)),
        Fit::Stretch => (all(src), all(canvas)),
    };
    let p = target.part;
    let seen = RECT {
        left: to.left.max(p.left),
        top: to.top.max(p.top),
        right: to.right.min(p.right),
        bottom: to.bottom.min(p.bottom),
    };
    if seen.left >= seen.right || seen.top >= seen.bottom {
        return None;
    }
    let x = |v: i32| {
        let f = (v - to.left) as f64 / (to.right - to.left) as f64;
        from.left + (f * (from.right - from.left) as f64).round() as i32
    };
    let y = |v: i32| {
        let f = (v - to.top) as f64 / (to.bottom - to.top) as f64;
        from.top + (f * (from.bottom - from.top) as f64).round() as i32
    };
    Some((
        RECT {
            left: x(seen.left),
            top: y(seen.top),
            right: x(seen.right),
            bottom: y(seen.bottom),
        },
        RECT {
            left: seen.left - p.left,
            top: seen.top - p.top,
            right: seen.right - p.left,
            bottom: seen.bottom - p.top,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    fn monitor(r: RECT) -> Monitor {
        Monitor {
            rect: r,
            ..Default::default()
        }
    }

    /// A second monitor to the left of the primary one.
    fn pair(span: bool) -> Vec<Target> {
        let m = [rect(0, 0, 1920, 1080), rect(-1920, 0, 0, 1080)];
        split(m.map(monitor).to_vec(), span)
    }

    #[test]
    fn cover_crops_to_target_shape() {
        let fhd = (1920, 1080);
        assert_eq!(cover((3840, 2160), fhd), rect(0, 0, 3840, 2160));
        assert_eq!(cover((2560, 1080), fhd), rect(320, 0, 2240, 1080));
        assert_eq!(cover((1080, 1920), fhd), rect(0, 656, 1080, 1263));
    }

    #[test]
    fn same_picture_on_each_monitor() {
        let full = (rect(0, 0, 3840, 2160), rect(0, 0, 1920, 1080));
        for t in pair(false) {
            assert_eq!(slice((3840, 2160), &t, Fit::Fill), Some(full));
        }
    }

    #[test]
    fn one_picture_across_both() {
        let t = pair(true);
        let screen = rect(0, 0, 1920, 1080);
        // The primary monitor is on the right, so it shows the right half.
        let right = Some((rect(1920, 540, 3840, 1620), screen));
        let left = Some((rect(0, 540, 1920, 1620), screen));
        assert_eq!(slice((3840, 2160), &t[0], Fit::Fill), right);
        assert_eq!(slice((3840, 2160), &t[1], Fit::Fill), left);
    }

    #[test]
    fn bars_are_split_too() {
        // 16:9 inside 32:9 leaves 960 black pixels on each side.
        let t = pair(true);
        let right = Some((rect(960, 0, 1920, 1080), rect(0, 0, 960, 1080)));
        assert_eq!(slice((1920, 1080), &t[0], Fit::Whole), right);
        let mut far = t[0].clone();
        far.part = rect(0, 0, 900, 1080);
        assert_eq!(slice((1920, 1080), &far, Fit::Whole), None);
    }
}
