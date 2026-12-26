//! Hardware video decoding (Media Foundation) into D3D11 swap chains.
//! Frames stay in GPU memory from the decoder to the screen.

use std::mem::ManuallyDrop;

use wallpaper_rs::config::Fit;
use wallpaper_rs::layout::{Target, slice};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::{Error, GUID, HSTRING, Interface, Result};

pub const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
pub const ALL: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;

pub struct Frame {
    /// Presentation time in 100 ns units.
    pub time: i64,
    sample: IMFSample,
}

pub struct Player {
    reader: IMFSourceReader,
    context: ID3D11DeviceContext,
    video_device: ID3D11VideoDevice,
    video_context: ID3D11VideoContext1,
    enumerator: ID3D11VideoProcessorEnumerator,
    screens: Vec<Screen>,
}

struct Screen {
    processor: ID3D11VideoProcessor,
    output: ID3D11VideoProcessorOutputView,
    swapchain: IDXGISwapChain1,
    /// False if this screen is only a black bar.
    draws: bool,
}

/// Lists adapters with the most power-efficient first.
pub fn adapters() -> Result<Vec<(String, IDXGIAdapter1)>> {
    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let mut list = Vec::new();
        while let Ok(a) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
            list.len() as u32,
            DXGI_GPU_PREFERENCE_MINIMUM_POWER,
        ) {
            let d = a.GetDesc1()?;
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                break; // Always last, and it cannot decode.
            }
            let name = String::from_utf16_lossy(&d.Description);
            list.push((name.trim_end_matches('\0').to_owned(), a));
        }
        Ok(list)
    }
}

impl Player {
    pub fn new(
        path: &str,
        screens: &[(HWND, Target)],
        adapter: &IDXGIAdapter1,
        fit: Fit,
    ) -> Result<Self> {
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device: ID3D11Device = device.unwrap();
            let context: ID3D11DeviceContext = context.unwrap();
            // The decoder uses the device from its own threads.
            let _ = device
                .cast::<ID3D11Multithread>()?
                .SetMultithreadProtected(true);

            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager: IMFDXGIDeviceManager = manager.unwrap();
            manager.ResetDevice(&device, token)?;

            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 2)?;
            let attrs: IMFAttributes = attrs.unwrap();
            attrs.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &manager)?;
            attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path), &attrs)?;
            // Audio is never decoded.
            reader.SetStreamSelection(ALL, false)?;
            reader.SetStreamSelection(VIDEO, true)?;
            let native = reader.GetNativeMediaType(VIDEO, 0)?;
            let packed = native.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let src = ((packed >> 32) as u32, packed as u32);
            let ty = MFCreateMediaType()?;
            ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            ty.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            reader.SetCurrentMediaType(VIDEO, None, &ty)?;

            let factory: IDXGIFactory2 = adapter.GetParent()?;
            let video_device: ID3D11VideoDevice = device.cast()?;
            let video_context: ID3D11VideoContext1 = context.cast()?;
            let largest = screens.iter().map(|(_, t)| t.monitor.size());
            let (width, height) = largest.fold((1, 1), |a, b| (a.0.max(b.0), a.1.max(b.1)));
            let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputWidth: src.0,
                InputHeight: src.1,
                OutputWidth: width,
                OutputHeight: height,
                Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                ..Default::default()
            };
            let enumerator = video_device.CreateVideoProcessorEnumerator(&content)?;

            let mut screens_out = Vec::with_capacity(screens.len());
            for (hwnd, target) in screens {
                let size = target.monitor.size();
                let desc = DXGI_SWAP_CHAIN_DESC1 {
                    Width: size.0,
                    Height: size.1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_STRETCH,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                    ..Default::default()
                };
                let swapchain =
                    factory.CreateSwapChainForHwnd(&device, *hwnd, &desc, None, None)?;
                factory.MakeWindowAssociation(*hwnd, DXGI_MWA_NO_ALT_ENTER)?;

                let processor = video_device.CreateVideoProcessor(&enumerator, 0)?;
                let share = slice(src, target, fit);
                if let Some((from, to)) = &share {
                    video_context.VideoProcessorSetStreamSourceRect(
                        &processor,
                        0,
                        true,
                        Some(from),
                    );
                    video_context.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(to));
                }
                video_context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
                video_context.VideoProcessorSetStreamColorSpace1(
                    &processor,
                    0,
                    DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
                );
                video_context.VideoProcessorSetOutputColorSpace1(
                    &processor,
                    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
                );

                // In D3D11 flip mode, buffer 0 always refers to the current back buffer.
                let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
                let out_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                };
                let mut output = None;
                video_device.CreateVideoProcessorOutputView(
                    &back,
                    &enumerator,
                    &out_desc,
                    Some(&mut output),
                )?;
                screens_out.push(Screen {
                    processor,
                    output: output.unwrap(),
                    swapchain,
                    draws: share.is_some(),
                });
            }
            eprintln!("video {}x{} on {} screen(s)", src.0, src.1, screens.len());
            Ok(Self {
                reader,
                context,
                video_device,
                video_context,
                enumerator,
                screens: screens_out,
            })
        }
    }

    /// Decodes the next frame, or returns `None` at the end of the file.
    pub fn next(&self) -> Result<Option<Frame>> {
        loop {
            let (mut flags, mut time, mut sample) = (0u32, 0i64, None);
            unsafe {
                self.reader.ReadSample(
                    VIDEO,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut time),
                    Some(&mut sample),
                )?;
            }
            if let Some(sample) = sample {
                return Ok(Some(Frame { time, sample }));
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(None);
            }
        }
    }

    pub fn rewind(&self) -> Result<()> {
        unsafe {
            self.reader
                .SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(0i64))
        }
    }

    pub fn show(&self, frame: &Frame) -> Result<()> {
        unsafe {
            let buffer: IMFDXGIBuffer = frame.sample.GetBufferByIndex(0)?.cast().map_err(|e| {
                Error::new(
                    e.code(),
                    "decoder returned a CPU frame: no hardware decoding",
                )
            })?;
            let mut raw = std::ptr::null_mut();
            buffer.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
            let texture = ID3D11Texture2D::from_raw(raw);
            let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPIV {
                        MipSlice: 0,
                        ArraySlice: buffer.GetSubresourceIndex()?,
                    },
                },
            };
            let mut view = None;
            self.video_device.CreateVideoProcessorInputView(
                &texture,
                &self.enumerator,
                &desc,
                Some(&mut view),
            )?;
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                pInputSurface: ManuallyDrop::new(view),
                ..Default::default()
            };
            // One decoded frame serves every screen.
            let mut draw = || -> Result<()> {
                for s in &self.screens {
                    stream.Enable = s.draws.into();
                    self.video_context.VideoProcessorBlt(
                        &s.processor,
                        &s.output,
                        0,
                        std::slice::from_ref(&stream),
                    )?;
                    s.swapchain.Present(0, DXGI_PRESENT(0)).ok()?;
                }
                Ok(())
            };
            let result = draw();
            ManuallyDrop::drop(&mut stream.pInputSurface);
            result
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            self.context.ClearState();
            self.context.Flush();
        }
    }
}
