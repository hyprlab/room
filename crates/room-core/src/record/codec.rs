//! The recording's encoders: VP8 for the picture and Opus for the sound,
//! the codecs a browser's recording of a meeting uses. Both are the ones
//! WebRTC itself carries (libvpx and libopus are linked into LiveKit's
//! libwebrtc), so they are called here directly rather than built twice.
//! The structures are libvpx's as of its encoder ABI 39, the one LiveKit's
//! WebRTC build carries; libvpx refuses a different ABI at start rather
//! than misreading one.

use std::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

const ENCODER_ABI: c_int = 39;
const IMG_FMT_I420: c_int = 0x102;
const CX_FRAME_PKT: c_int = 0;
const CPUUSED: c_int = 13;
const DEADLINE_REALTIME: c_ulong = 1;
const FORCE_KEYFRAME: c_long = 1;
const OPUS_APPLICATION_AUDIO: c_int = 2049;
const OPUS_SET_BITRATE: c_int = 4002;
const OPUS_GET_LOOKAHEAD: c_int = 4027;

// Sizes and offsets from libvpx's headers (vpx_encoder.h, vpx_image.h).
const CTX_SIZE: usize = 56;
const IMAGE_SIZE: usize = 136;
const CFG_SIZE: usize = 504;
const CFG_THREADS: usize = 4;
const CFG_W: usize = 12;
const CFG_H: usize = 16;
const CFG_TIMEBASE: usize = 28;
const CFG_LAG: usize = 44;
const CFG_END_USAGE: usize = 72;
const CFG_BITRATE: usize = 112;
const CFG_KF_MAX: usize = 168;
const PKT_BUF: usize = 8;
const PKT_SIZE: usize = 16;

#[repr(C, align(8))]
struct Raw<const N: usize>([u8; N]);

unsafe extern "C" {
    fn vpx_codec_vp8_cx() -> *const c_void;
    fn vpx_codec_enc_config_default(iface: *const c_void, cfg: *mut c_void, usage: c_uint) -> c_int;
    fn vpx_codec_enc_init_ver(
        ctx: *mut c_void,
        iface: *const c_void,
        cfg: *const c_void,
        flags: c_long,
        ver: c_int,
    ) -> c_int;
    fn vpx_codec_control_(ctx: *mut c_void, id: c_int, ...) -> c_int;
    fn vpx_img_wrap(img: *mut c_void, fmt: c_int, w: c_uint, h: c_uint, align: c_uint, data: *mut u8) -> *mut c_void;
    fn vpx_codec_encode(
        ctx: *mut c_void,
        img: *const c_void,
        pts: i64,
        duration: c_ulong,
        flags: c_long,
        deadline: c_ulong,
    ) -> c_int;
    fn vpx_codec_get_cx_data(ctx: *mut c_void, iter: *mut *const c_void) -> *const u8;
    fn vpx_codec_destroy(ctx: *mut c_void) -> c_int;

    fn opus_encoder_create(rate: i32, channels: c_int, application: c_int, error: *mut c_int) -> *mut c_void;
    fn opus_encoder_ctl(st: *mut c_void, request: c_int, ...) -> c_int;
    fn opus_encode(st: *mut c_void, pcm: *const i16, frame_size: c_int, data: *mut u8, max: i32) -> i32;
    fn opus_encoder_destroy(st: *mut c_void);
}

fn put(cfg: &mut Raw<CFG_SIZE>, at: usize, value: u32) {
    cfg.0[at..at + 4].copy_from_slice(&value.to_ne_bytes());
}

/// One encoded picture: its bytes, and whether it starts a group a player
/// can begin from.
pub struct Picture {
    pub data: Vec<u8>,
    pub key: bool,
}

pub struct Vp8 {
    ctx: Box<Raw<CTX_SIZE>>,
    width: u32,
    height: u32,
}

// The encoder is used from one thread at a time.
unsafe impl Send for Vp8 {}

impl Vp8 {
    /// An encoder for `width` by `height` pictures at `fps`, aiming at
    /// `kbps`, with a picture to start from at least every `key_every`.
    pub fn new(width: u32, height: u32, fps: u32, kbps: u32, key_every: u32) -> Result<Self, String> {
        let mut cfg = Box::new(Raw([0u8; CFG_SIZE]));
        let mut ctx = Box::new(Raw([0u8; CTX_SIZE]));
        unsafe {
            let iface = vpx_codec_vp8_cx();
            if vpx_codec_enc_config_default(iface, cfg.0.as_mut_ptr().cast(), 0) != 0 {
                return Err("The video encoder couldn't start.".into());
            }
            put(&mut cfg, CFG_THREADS, std::thread::available_parallelism().map_or(2, |n| n.get().min(4)) as u32);
            put(&mut cfg, CFG_W, width);
            put(&mut cfg, CFG_H, height);
            put(&mut cfg, CFG_TIMEBASE, 1);
            put(&mut cfg, CFG_TIMEBASE + 4, fps);
            put(&mut cfg, CFG_LAG, 0);
            put(&mut cfg, CFG_END_USAGE, 0);
            put(&mut cfg, CFG_BITRATE, kbps);
            put(&mut cfg, CFG_KF_MAX, key_every);
            if vpx_codec_enc_init_ver(ctx.0.as_mut_ptr().cast(), iface, cfg.0.as_ptr().cast(), 0, ENCODER_ABI) != 0 {
                return Err("The video encoder couldn't start.".into());
            }
            vpx_codec_control_(ctx.0.as_mut_ptr().cast(), CPUUSED, 8 as c_int);
        }
        Ok(Vp8 { ctx, width, height })
    }

    /// Encodes one I420 picture (Y, then U, then V, tightly packed) shown
    /// at `pts` in frames.
    pub fn encode(&mut self, i420: &mut [u8], pts: i64, key: bool) -> Vec<Picture> {
        let mut img = Raw([0u8; IMAGE_SIZE]);
        let ctx = self.ctx.0.as_mut_ptr().cast();
        let mut out = Vec::new();
        unsafe {
            if vpx_img_wrap(img.0.as_mut_ptr().cast(), IMG_FMT_I420, self.width, self.height, 1, i420.as_mut_ptr())
                .is_null()
            {
                return out;
            }
            let flags = if key { FORCE_KEYFRAME } else { 0 };
            if vpx_codec_encode(ctx, img.0.as_ptr().cast(), pts, 1, flags, DEADLINE_REALTIME) != 0 {
                return out;
            }
            let mut iter: *const c_void = std::ptr::null();
            loop {
                let pkt = vpx_codec_get_cx_data(ctx, &mut iter);
                if pkt.is_null() {
                    break;
                }
                if *(pkt as *const c_int) != CX_FRAME_PKT {
                    continue;
                }
                let buf = *(pkt.add(PKT_BUF) as *const *const u8);
                let size = *(pkt.add(PKT_SIZE) as *const usize);
                let data = std::slice::from_raw_parts(buf, size).to_vec();
                // A VP8 key frame has the lowest bit of its first byte clear.
                let key = data.first().is_some_and(|b| b & 1 == 0);
                out.push(Picture { data, key });
            }
        }
        out
    }
}

impl Drop for Vp8 {
    fn drop(&mut self) {
        unsafe {
            vpx_codec_destroy(self.ctx.0.as_mut_ptr().cast());
        }
    }
}

/// Opus at 48 kHz, stereo, in 20 ms frames.
pub struct Opus(*mut c_void);

unsafe impl Send for Opus {}

pub const OPUS_RATE: u32 = 48_000;
pub const OPUS_FRAME: usize = 960;

impl Opus {
    pub fn new(bitrate: i32) -> Result<Self, String> {
        let mut err = 0;
        let st = unsafe { opus_encoder_create(OPUS_RATE as i32, 2, OPUS_APPLICATION_AUDIO, &mut err) };
        if st.is_null() || err != 0 {
            return Err("The audio encoder couldn't start.".into());
        }
        unsafe {
            opus_encoder_ctl(st, OPUS_SET_BITRATE, bitrate as c_int);
        }
        Ok(Opus(st))
    }

    /// The samples the encoder holds back, which a player skips at the start.
    pub fn lookahead(&self) -> u16 {
        let mut n: i32 = 0;
        unsafe {
            opus_encoder_ctl(self.0, OPUS_GET_LOOKAHEAD, &mut n as *mut i32);
        }
        n.clamp(0, u16::MAX as i32) as u16
    }

    /// Encodes 20 ms of interleaved stereo.
    pub fn encode(&mut self, pcm: &[i16]) -> Option<Vec<u8>> {
        if pcm.len() < OPUS_FRAME * 2 {
            return None;
        }
        let mut data = vec![0u8; 4000];
        let n = unsafe { opus_encode(self.0, pcm.as_ptr(), OPUS_FRAME as c_int, data.as_mut_ptr(), data.len() as i32) };
        (n > 0).then(|| {
            data.truncate(n as usize);
            data
        })
    }
}

impl Drop for Opus {
    fn drop(&mut self) {
        unsafe { opus_encoder_destroy(self.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vp8_makes_a_key_picture_then_more() {
        let mut vp8 = Vp8::new(320, 180, 25, 500, 125).expect("the encoder starts");
        let mut i420 = vec![128u8; 320 * 180 * 3 / 2];
        let first = vp8.encode(&mut i420, 0, true);
        assert!(first.first().is_some_and(|p| p.key && !p.data.is_empty()));
        i420[..320 * 90].fill(30);
        let next = vp8.encode(&mut i420, 1, false);
        assert!(next.first().is_some_and(|p| !p.key));
    }

    #[test]
    fn opus_encodes_twenty_milliseconds() {
        let mut opus = Opus::new(64_000).expect("the encoder starts");
        assert!(opus.lookahead() > 0);
        assert!(opus.encode(&[0i16; OPUS_FRAME * 2]).is_some());
    }
}
