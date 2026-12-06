//! The camera on Windows, read through Media Foundation, as camera.rs reads
//! Video4Linux on Linux: the cameras by name, and one opened at the largest
//! size up to 1280 wide that it gives natively, its pictures converted to
//! NV12 by Media Foundation and then to I420 here. Media Foundation is
//! started on the thread that uses it, never on the window's.

use livekit::webrtc::native::yuv_helper;
use livekit::webrtc::video_frame::I420Buffer;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFAttributes, IMFMediaType, IMFSample, IMFSourceReader, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE,
    MF_MT_SUBTYPE, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFCreateAttributes, MFCreateDeviceSource,
    MFCreateMediaType, MFCreateSourceReaderFromMediaSource, MFEnumDeviceSources, MFMediaType_Video, MFSTARTUP_FULL,
    MFShutdown, MFStartup, MFVideoFormat_NV12,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::core::{HSTRING, PWSTR};

use crate::camera::CameraInfo;

/// The widest picture asked of the camera.
const MAX_WIDTH: u32 = 1280;

/// Media Foundation, started for this thread while it is alive.
struct Started;

impl Started {
    fn new() -> Option<Self> {
        // SAFETY: COM and Media Foundation are started for this thread
        // only, and Media Foundation is shut down when this is dropped.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).ok()?;
        }
        Some(Started)
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        // SAFETY: started in new().
        let _ = unsafe { MFShutdown() };
    }
}

fn attributes(count: u32) -> windows::core::Result<IMFAttributes> {
    let mut attrs: Option<IMFAttributes> = None;
    // SAFETY: attrs receives the new attribute store.
    unsafe { MFCreateAttributes(&mut attrs, count)? };
    attrs.ok_or_else(windows::core::Error::empty)
}

/// The cameras on this computer, in the system's order.
pub fn list() -> Vec<CameraInfo> {
    // On a thread of its own: COM is started there, not on the window's.
    std::thread::spawn(|| {
        let Some(_started) = Started::new() else { return Vec::new() };
        enumerate().unwrap_or_default()
    })
    .join()
    .unwrap_or_default()
}

fn enumerate() -> windows::core::Result<Vec<CameraInfo>> {
    let attrs = attributes(1)?;
    let (mut devices, mut count) = (std::ptr::null_mut::<Option<IMFActivate>>(), 0u32);
    // SAFETY: Media Foundation fills `devices` with `count` activations,
    // each released here, and the array is freed after.
    unsafe {
        attrs.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        MFEnumDeviceSources(&attrs, &mut devices, &mut count)?;
        let found = std::slice::from_raw_parts_mut(devices, count as usize)
            .iter_mut()
            .filter_map(|slot| {
                let device = slot.take()?;
                let id = string(&device, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK)?;
                let name = string(&device, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME).unwrap_or_else(|| "Camera".into());
                Some(CameraInfo { id, name })
            })
            .collect();
        CoTaskMemFree(Some(devices as *const _));
        Ok(found)
    }
}

/// # Safety
/// Media Foundation is started.
unsafe fn string(device: &IMFActivate, key: &windows::core::GUID) -> Option<String> {
    let (mut text, mut len) = (PWSTR::null(), 0u32);
    // SAFETY: the string is allocated by Media Foundation and freed here.
    unsafe {
        device.GetAllocatedString(key, &mut text, &mut len).ok()?;
        let found = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        found
    }
}

/// A camera opened for reading, on the thread that opened it.
pub struct Reader {
    reader: IMFSourceReader,
    width: u32,
    height: u32,
    stride: u32,
    _started: Started,
}

fn busy(_: windows::core::Error) -> String {
    "The camera is in use by another app, or can't be opened.".to_owned()
}

/// Opens the camera whose symbolic link is `id`.
pub fn open(id: &str) -> Result<Reader, String> {
    let started = Started::new().ok_or("Windows couldn't start its media services.")?;
    // SAFETY: Media Foundation is started; every interface is used while
    // it is alive.
    unsafe {
        let attrs = attributes(2).map_err(busy)?;
        attrs
            .SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)
            .map_err(busy)?;
        attrs.SetString(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, &HSTRING::from(id)).map_err(busy)?;
        let source = MFCreateDeviceSource(&attrs).map_err(busy)?;
        let options = attributes(1).map_err(busy)?;
        options.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).map_err(busy)?;
        let reader = MFCreateSourceReaderFromMediaSource(&source, &options).map_err(busy)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        if let Some(native) = best_native(&reader, stream) {
            reader.SetCurrentMediaType(stream, None, &native).map_err(busy)?;
        }
        let wanted = MFCreateMediaType().map_err(busy)?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(busy)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).map_err(busy)?;
        reader.SetCurrentMediaType(stream, None, &wanted).map_err(busy)?;
        let got = reader.GetCurrentMediaType(stream).map_err(busy)?;
        let (width, height) = size(&got).ok_or("The camera gives no picture size.")?;
        let stride = got.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(width, |s| (s as i32).unsigned_abs()).max(width);
        Ok(Reader { reader, width, height, stride, _started: started })
    }
}

/// # Safety
/// Media Foundation is started.
unsafe fn size(media: &IMFMediaType) -> Option<(u32, u32)> {
    // SAFETY: the caller's.
    let packed = unsafe { media.GetUINT64(&MF_MT_FRAME_SIZE).ok()? };
    Some(((packed >> 32) as u32, (packed & 0xffff_ffff) as u32))
}

/// The camera's own format with the most pixels up to MAX_WIDTH wide.
///
/// # Safety
/// Media Foundation is started.
unsafe fn best_native(reader: &IMFSourceReader, stream: u32) -> Option<IMFMediaType> {
    let mut best: Option<(u32, IMFMediaType)> = None;
    for index in 0.. {
        // SAFETY: the caller's; the list ends with an error.
        let Ok(native) = (unsafe { reader.GetNativeMediaType(stream, index) }) else { break };
        // SAFETY: as above.
        let Some((w, h)) = (unsafe { size(&native) }) else { continue };
        if w <= MAX_WIDTH && best.as_ref().is_none_or(|(pixels, _)| w * h > *pixels) {
            best = Some((w * h, native));
        }
    }
    best.map(|(_, native)| native)
}

impl Reader {
    /// The next picture, None when the camera has gone.
    pub fn next(&mut self) -> Option<I420Buffer> {
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        loop {
            let (mut flags, mut sample) = (0u32, None::<IMFSample>);
            // SAFETY: the reader is alive and Media Foundation started
            // (self owns both); the buffer is unlocked after it is read.
            unsafe {
                self.reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample)).ok()?;
                let gone = (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32;
                if flags & gone != 0 {
                    return None;
                }
                let Some(sample) = sample else { continue };
                let buffer = sample.ConvertToContiguousBuffer().ok()?;
                let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
                buffer.Lock(&mut ptr, None, Some(&mut len)).ok()?;
                let i420 = self.convert(std::slice::from_raw_parts(ptr, len as usize));
                let _ = buffer.Unlock();
                if i420.is_some() {
                    return i420;
                }
            }
        }
    }

    /// NV12: the Y rows, then U and V interleaved at half size.
    fn convert(&self, data: &[u8]) -> Option<I420Buffer> {
        let (w, h, stride) = (self.width & !1, self.height & !1, self.stride as usize);
        let y_len = stride * self.height as usize;
        if data.len() < y_len + stride * (self.height as usize / 2) {
            return None;
        }
        let mut i420 = I420Buffer::new(w, h);
        let (sy, su, sv) = i420.strides();
        let (y, u, v) = i420.data_mut();
        let (src_y, src_uv) = data.split_at(y_len);
        yuv_helper::nv12_to_i420(src_y, self.stride, src_uv, self.stride, y, sy, u, su, v, sv, w as i32, h as i32);
        Some(i420)
    }
}
