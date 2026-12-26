//! Lightweight video wallpaper for Windows 11.
//!
//! One executable, several roles. The tray process stays resident and tiny;
//! everything that loads heavy system libraries runs in a short-lived child.
#![windows_subsystem = "windows"]

mod cover;
mod desktop;
mod play;
mod prepare;
mod still;
mod tray;
mod video;

use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_LITE, MFShutdown, MFStartup};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

use wallpaper_rs::config;

const USAGE: &str =
    "usage: wallpaper-rs [FILE | --tray | --quit | --play VIDEO [--adapter NAME] [--seconds N]]";

fn with_media(f: impl FnOnce() -> Result<()>) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
        let r = f();
        let _ = MFShutdown();
        r
    }
}

fn parse_play(mut it: impl Iterator<Item = String>) -> Option<play::Args> {
    let mut args = play::Args {
        path: it.next()?,
        seconds: None,
        adapter: None,
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seconds" => args.seconds = Some(it.next()?.parse().ok()?),
            "--adapter" => args.adapter = Some(it.next()?),
            _ => return None,
        }
    }
    Some(args)
}

fn main() {
    let mut it = std::env::args().skip(1);
    let first = it.next();
    let result = match first.as_deref() {
        None => tray::run(true),
        // Started by Windows at sign-in: no window.
        Some("--tray") => tray::run(false),
        Some("--quit") => {
            tray::quit_running();
            Ok(())
        }
        Some("--prepare") => with_media(prepare::run),
        Some("--play") => match parse_play(it) {
            Some(args) => with_media(|| play::run(&args)),
            None => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        },
        Some(a) if a.starts_with("--") => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
        Some(path) => match std::path::absolute(path) {
            Ok(p) if p.is_file() => {
                config::set_chosen(&p.to_string_lossy());
                tray::run(false)
            }
            _ => {
                eprintln!("not a file: {path}");
                std::process::exit(2);
            }
        },
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        config::log(&format!(
            "{} failed: {e}",
            first.as_deref().unwrap_or("tray")
        ));
        std::process::exit(1);
    }
}
