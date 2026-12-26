//! Gets the chosen file ready: pictures are given to Windows, videos may be shrunk.
//!
//! Makes a screen-sized copy of videos larger than the screen. Decoder memory
//! grows with the video's resolution, and the extra pixels are never visible.
//!
//! Everything here is done on the CPU, at low priority, once per video.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};

use windows::Win32::Foundation::{E_FAIL, RECT};
use windows::Win32::Media::MediaFoundation::*;
use windows::core::{Error, HSTRING, Result};

use crate::still;
use crate::video::{ALL, VIDEO};
use wallpaper_rs::config::{self, Fit, MONITOR_SPAN, Settings};
use wallpaper_rs::layout::{self, cover};

/// How to re-encode: first resize the whole frame, then keep only `region`.
#[derive(Clone, Debug, PartialEq)]
struct Plan {
    scaled: (u32, u32),
    region: RECT,
}

impl Plan {
    fn size(&self) -> (u32, u32) {
        let r = self.region;
        ((r.right - r.left) as u32, (r.bottom - r.top) as u32)
    }
}

/// The smallest version that still looks sharp, or `None` if it would save too
/// little to be worth it. `crop` allows removing parts that are never visible.
fn plan(src: (u32, u32), canvas: (u32, u32), crop: bool, fit: Fit) -> Option<Plan> {
    let x = canvas.0 as f64 / src.0 as f64;
    let y = canvas.1 as f64 / src.1 as f64;
    let scale = if fit == Fit::Whole {
        x.min(y)
    } else {
        x.max(y)
    }
    .min(1.0);
    // H.264 needs even dimensions.
    let even = |v: u32| ((v as f64 * scale / 2.0).round() as u32 * 2).max(2);
    let scaled = (even(src.0), even(src.1));
    let mut region = RECT {
        right: scaled.0 as i32,
        bottom: scaled.1 as i32,
        ..Default::default()
    };
    if crop && fit == Fit::Fill {
        let c = cover(scaled, canvas);
        region = RECT {
            left: c.left & !1,
            top: c.top & !1,
            right: (c.left & !1) + ((c.right - c.left) & !1),
            bottom: (c.top & !1) + ((c.bottom - c.top) & !1),
        };
    }
    let plan = Plan { scaled, region };
    let area = |s: (u32, u32)| s.0 as u64 * s.1 as u64;
    (area(plan.size()) * 10 <= area(src) * 8).then_some(plan)
}

/// Copies part of an NV12 frame: a full-size brightness plane, then colour
/// pairs at half the height.
fn crop_nv12(from: &[u8], size: (u32, u32), r: RECT, to: &mut [u8]) {
    let stride = size.0 as usize;
    let (x, y) = (r.left as usize, r.top as usize);
    let (w, h) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
    let rows = (y..y + h).chain((y / 2..(y + h) / 2).map(|c| size.1 as usize + c));
    for (line, row) in to.chunks_exact_mut(w).zip(rows) {
        line.copy_from_slice(&from[row * stride + x..][..w]);
    }
}

fn io(e: std::io::Error) -> Error {
    Error::new(E_FAIL, e.to_string())
}

pub fn run() -> Result<()> {
    let source = config::chosen().ok_or_else(|| Error::new(E_FAIL, "nothing chosen"))?;
    let meta = fs::metadata(&source).map_err(io)?;
    let settings = Settings::load();
    let targets = layout::targets(&settings.monitor);
    if config::kind(&source) == Some(config::Kind::Image) {
        let span = settings.monitor == MONITOR_SPAN;
        return still::apply(&source, &targets, span, settings.fit);
    }
    if !settings.shrink {
        return config::set_prepared(&source).map_err(io);
    }
    unsafe {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1)?;
        let attrs: IMFAttributes = attrs.unwrap();
        // Lets the reader resize frames.
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(&source), &attrs)?;
        reader.SetStreamSelection(ALL, false)?;
        reader.SetStreamSelection(VIDEO, true)?;
        let native = reader.GetNativeMediaType(VIDEO, 0)?;
        let packed = native.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let src = ((packed >> 32) as u32, packed as u32);
        // Monitors of different shapes hide different parts, so nothing can be cut.
        let canvas = targets
            .iter()
            .fold((1, 1), |a, t| (a.0.max(t.canvas.0), a.1.max(t.canvas.1)));
        let crop = targets.iter().all(|t| t.canvas == canvas);
        let Some(plan) = plan(src, canvas, crop, settings.fit) else {
            return config::set_prepared(&source).map_err(io);
        };

        let size = plan.size();
        let region = (plan.region.left, plan.region.top, size);
        let mut h = DefaultHasher::new();
        (
            &source,
            meta.len(),
            meta.modified().ok(),
            plan.scaled,
            region,
        )
            .hash(&mut h);
        let cache = config::cache_dir();
        fs::create_dir_all(&cache).map_err(io)?;
        let done = cache.join(format!("{:016x}.mp4", h.finish()));
        if !done.is_file() {
            let part = done.with_extension("part.mp4");
            let begin = std::time::Instant::now();
            let frames = convert(&reader, &native, &plan, &HSTRING::from(part.as_os_str()))?;
            fs::rename(&part, &done).map_err(io)?;
            config::log(&format!(
                "converted {}x{} -> {}x{}, {frames} frames in {:.1}s",
                src.0,
                src.1,
                size.0,
                size.1,
                begin.elapsed().as_secs_f64()
            ));
        }
        config::set_prepared(&done.to_string_lossy()).map_err(io)
    }
}

unsafe fn cropped(sample: &IMFSample, plan: &Plan) -> Result<IMFSample> {
    let bytes = |s: (u32, u32)| s.0 as usize * s.1 as usize * 3 / 2;
    let (from_len, to_len) = (bytes(plan.scaled), bytes(plan.size()));
    unsafe {
        let from = sample.ConvertToContiguousBuffer()?;
        let to = MFCreateMemoryBuffer(to_len as u32)?;
        let (mut a, mut b, mut len) = (std::ptr::null_mut(), std::ptr::null_mut(), 0);
        from.Lock(&mut a, None, Some(&mut len))?;
        if (len as usize) < from_len {
            let _ = from.Unlock();
            return Err(Error::new(E_FAIL, "unexpected frame layout"));
        }
        to.Lock(&mut b, None, None)?;
        crop_nv12(
            std::slice::from_raw_parts(a, from_len),
            plan.scaled,
            plan.region,
            std::slice::from_raw_parts_mut(b, to_len),
        );
        to.Unlock()?;
        from.Unlock()?;
        to.SetCurrentLength(to_len as u32)?;
        let out = MFCreateSample()?;
        out.AddBuffer(&to)?;
        out.SetSampleTime(sample.GetSampleTime()?)?;
        out.SetSampleDuration(sample.GetSampleDuration()?)?;
        Ok(out)
    }
}

unsafe fn convert(
    reader: &IMFSourceReader,
    native: &IMFMediaType,
    plan: &Plan,
    out: &HSTRING,
) -> Result<u64> {
    unsafe {
        let size = plan.size();
        let pack = |s: (u32, u32)| (s.0 as u64) << 32 | s.1 as u64;
        let rate = native.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(30 << 32 | 1);
        let fps = (rate >> 32) as f64 / (rate as u32).max(1) as f64;

        let raw = MFCreateMediaType()?;
        raw.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        raw.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        raw.SetUINT64(&MF_MT_FRAME_SIZE, pack(plan.scaled))?;
        raw.SetUINT64(&MF_MT_FRAME_RATE, rate)?;
        raw.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
        raw.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        reader.SetCurrentMediaType(VIDEO, None, &raw)?;
        raw.SetUINT64(&MF_MT_FRAME_SIZE, pack(size))?;

        let coded = MFCreateMediaType()?;
        raw.CopyAllItems(&coded)?;
        coded.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
        let bitrate = (size.0 as f64 * size.1 as f64 * fps * 0.08).clamp(1e6, 40e6);
        coded.SetUINT32(&MF_MT_AVG_BITRATE, bitrate as u32)?;
        coded.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;

        let writer = MFCreateSinkWriterFromURL(out, None, None)?;
        let stream = writer.AddStream(&coded)?;
        writer.SetInputMediaType(stream, &raw, None)?;
        writer.BeginWriting()?;
        let mut frames = 0;
        loop {
            let (mut flags, mut sample) = (0u32, None);
            reader.ReadSample(VIDEO, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if let Some(s) = sample {
                let s = if size == plan.scaled {
                    s
                } else {
                    cropped(&s, plan)?
                };
                writer.WriteSample(stream, &s)?;
                frames += 1;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        writer.Finalize()?;
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: (u32, u32) = (1920, 1080);

    fn run(src: (u32, u32), canvas: (u32, u32), fit: Fit) -> Option<((u32, u32), (u32, u32))> {
        plan(src, canvas, true, fit).map(|p| (p.scaled, p.size()))
    }

    #[test]
    fn shrinks_only_when_worthwhile() {
        assert_eq!(run((3840, 2160), FHD, Fit::Fill), Some((FHD, FHD)));
        assert_eq!(run(FHD, FHD, Fit::Fill), None);
        assert_eq!(run((1280, 720), FHD, Fit::Fill), None);
        // With black bars, the height is what limits it.
        let whole = Some(((608, 1080), (608, 1080)));
        assert_eq!(run((2160, 3840), FHD, Fit::Whole), whole);
    }

    #[test]
    fn cuts_what_is_never_visible() {
        assert_eq!(run((5120, 2160), FHD, Fit::Fill), Some(((2560, 1080), FHD)));
        // Across two monitors only the middle half of a 16:9 video is seen.
        let wide = (3840, 1080);
        assert_eq!(
            run((3840, 2160), wide, Fit::Fill),
            Some(((3840, 2160), wide))
        );
        assert_eq!(plan((3840, 2160), wide, false, Fit::Fill), None);
    }

    #[test]
    fn crops_both_planes() {
        // 4x4 frame: brightness 0..16, colour 100..108.
        let from: Vec<u8> = (0..16).chain(100..108).collect();
        let r = RECT {
            left: 2,
            top: 2,
            right: 4,
            bottom: 4,
        };
        let mut to = [0; 6];
        crop_nv12(&from, (4, 4), r, &mut to);
        assert_eq!(to, [10, 11, 14, 15, 106, 107]);
    }
}
