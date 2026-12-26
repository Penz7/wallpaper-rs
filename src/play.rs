//! The player process: decodes one video in a loop onto the desktop.

use std::time::{Duration, Instant};

use wallpaper_rs::config::Settings;
use wallpaper_rs::{ipc, layout};
use windows::Win32::Foundation::{E_FAIL, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result};

use crate::{desktop, video};

pub struct Args {
    pub path: String,
    pub seconds: Option<u64>,
    pub adapter: Option<String>,
}

/// Handles pending messages; returns false once the window is gone.
fn pump() -> bool {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                return false;
            }
            DispatchMessageW(&msg);
        }
    }
    true
}

/// Sleeps until `due` while still answering window messages.
fn wait_until(timer: HANDLE, due: Instant) -> Result<bool> {
    let left = due.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Ok(pump());
    }
    let ticks = -((left.as_nanos() / 100).max(1) as i64);
    unsafe { SetWaitableTimer(timer, &ticks, 0, None, None, false)? };
    loop {
        let r = unsafe {
            MsgWaitForMultipleObjectsEx(Some(&[timer]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
        };
        if !pump() {
            return Ok(false);
        }
        if r == WAIT_OBJECT_0 {
            return Ok(true);
        }
    }
}

pub fn run(args: &Args) -> Result<()> {
    let adapters = video::adapters()?;
    for (name, _) in &adapters {
        eprintln!("adapter: {name}");
    }
    let settings = Settings::load();
    let wanted = args.adapter.as_ref().map(|w| w.to_lowercase());
    let picked = match &wanted {
        Some(w) => adapters.iter().find(|(n, _)| n.to_lowercase().contains(w)),
        None if settings.fast_gpu => adapters.last(),
        None => adapters.first(),
    };
    let (name, adapter) = picked
        .or(adapters.first())
        .ok_or_else(|| Error::new(E_FAIL, "no usable GPU"))?;
    eprintln!("using: {name}");

    let mut screens = Vec::new();
    for target in layout::targets(&settings.monitor) {
        screens.push((desktop::create_window(target.monitor.rect)?, target));
    }
    let set_fps = |v: f64| screens.iter().for_each(|(h, _)| ipc::set_fps(*h, v));
    let player = video::Player::new(&args.path, &screens, adapter, settings.fit)?;
    // Slightly short, so rounding never skips a frame that is due.
    let gap = match settings.fps {
        0 => Duration::ZERO,
        n => Duration::from_secs_f64(1.0 / n as f64).saturating_sub(Duration::from_millis(2)),
    };
    let mut last_due: Option<Instant> = None;
    let (mut second, mut in_second) = (Instant::now(), 0u32);
    let timer = unsafe {
        CreateWaitableTimerExW(
            None,
            None,
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS.0,
        )?
    };

    let begin = Instant::now();
    let stop = args.seconds.map(|s| begin + Duration::from_secs(s));
    let (mut shown, mut dropped, mut loops) = (0u64, 0u64, 0u64);
    let mut base: Option<Instant> = None;
    let mut last_time = 0i64;
    let mut step = 0i64;
    while stop.is_none_or(|s| Instant::now() < s) {
        if desktop::paused() {
            set_fps(0.0);
            // Blocks without any wake-ups until the tray process sends a message.
            unsafe { WaitMessage()? };
            if !pump() {
                break;
            }
            base = None;
            last_due = None;
            (second, in_second) = (Instant::now(), 0);
            continue;
        }
        let Some(frame) = player.next()? else {
            if step == 0 {
                break; // Fewer than two frames: nothing to animate.
            }
            // Continue the timeline so the loop point has no pause.
            base = base.map(|b| b + Duration::from_nanos(((last_time + step) * 100) as u64));
            player.rewind()?;
            loops += 1;
            last_time = 0;
            continue;
        };
        if frame.time > last_time {
            step = frame.time - last_time;
        }
        last_time = frame.time;
        let offset = Duration::from_nanos((frame.time.max(0) * 100) as u64);
        let start = *base.get_or_insert_with(|| Instant::now() - offset);
        let due = start + offset;
        let late = Instant::now().saturating_duration_since(due);
        if late > Duration::from_millis(500) {
            base = Some(Instant::now() - offset); // E.g. after sleep: do not race to catch up.
        } else if step > 0 && late > Duration::from_nanos(step as u64 * 100) {
            dropped += 1;
            if !pump() {
                break;
            }
            continue;
        }
        if last_due.is_some_and(|l| due < l + gap) {
            continue; // Over the frame rate limit.
        }
        last_due = Some(due);
        if !wait_until(timer, due)? {
            break;
        }
        player.show(&frame)?;
        shown += 1;
        in_second += 1;
        let t = second.elapsed();
        if t >= Duration::from_secs(1) {
            set_fps(in_second as f64 / t.as_secs_f64());
            (second, in_second) = (Instant::now(), 0);
        }
    }
    let t = begin.elapsed().as_secs_f64();
    eprintln!(
        "shown {shown} dropped {dropped} loops {loops} in {t:.1}s = {:.1} fps",
        shown as f64 / t
    );
    drop(player);
    for (hwnd, _) in screens {
        let _ = unsafe { DestroyWindow(hwnd) };
    }
    Ok(())
}
