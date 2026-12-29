//! Pictures from the phone's own decoder, drawn with a real OpenGL ES context. They run on a
//! device or emulator, as an executable started from `/data/local/tmp`.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Once;
use std::time::Duration;

use glow::HasContext;
use mumina_video::{
    CapturedFrame, DecodeTarget, DecodedPixelFormat, H264Decoder, H264Encoder, H264EncoderConfig,
    PixelFormat, hw,
};

use super::*;

type Ptr = *mut c_void;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(native: Ptr) -> Ptr;
    fn eglInitialize(display: Ptr, major: *mut c_int, minor: *mut c_int) -> u32;
    fn eglChooseConfig(d: Ptr, want: *const c_int, out: *mut Ptr, max: c_int, n: *mut c_int)
    -> u32;
    fn eglCreatePbufferSurface(display: Ptr, config: Ptr, attributes: *const c_int) -> Ptr;
    fn eglCreateContext(display: Ptr, config: Ptr, share: Ptr, attributes: *const c_int) -> Ptr;
    fn eglMakeCurrent(display: Ptr, draw: Ptr, read: Ptr, context: Ptr) -> u32;
    fn eglDestroyContext(display: Ptr, context: Ptr) -> u32;
    fn eglGetProcAddress(name: *const c_char) -> Ptr;
}

fn load(name: &CStr) -> *const c_void {
    // SAFETY: a lookup by name.
    unsafe { eglGetProcAddress(name.as_ptr()) }
}

struct Context {
    display: Ptr,
    context: Ptr,
}

impl Context {
    fn new() -> Self {
        const NONE: c_int = 0x3038;
        // SAFETY: the calls and attribute lists of the EGL manual, in its order.
        unsafe {
            let none = std::ptr::null_mut();
            let display = eglGetDisplay(none);
            assert_ne!(
                eglInitialize(display, &raw mut *&mut 0, &raw mut *&mut 0),
                0
            );
            // Pbuffer, OpenGL ES 3, RGBA8.
            let want = [
                0x3033, 1, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, NONE,
            ];
            let (mut config, mut found) = (none, 0);
            eglChooseConfig(display, want.as_ptr(), &raw mut config, 1, &raw mut found);
            assert!(found > 0, "no OpenGL ES 3");
            let surface =
                eglCreatePbufferSurface(display, config, [0x3057, 16, 0x3056, 16, NONE].as_ptr());
            let context = eglCreateContext(display, config, none, [0x3098, 3, NONE].as_ptr());
            assert_ne!(eglMakeCurrent(display, surface, surface, context), 0);
            Self { display, context }
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        let none = std::ptr::null_mut();
        // SAFETY: made by `new`, freed once.
        unsafe {
            eglMakeCurrent(self.display, none, none, none);
            eglDestroyContext(self.display, self.context);
        }
    }
}

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> Ptr;
    fn dlsym(library: Ptr, name: *const c_char) -> Ptr;
}

/// Codecs answer through binder threads. Every app has them, a plain executable doesn't.
fn start_binder() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: the function is part of libbinder_ndk with this signature.
        unsafe {
            let library = dlopen(c"libbinder_ndk.so".as_ptr(), 2);
            let start = dlsym(library, c"ABinderProcess_startThreadPool".as_ptr());
            assert!(!start.is_null());
            std::mem::transmute::<Ptr, extern "C" fn()>(start)();
        }
    });
}

const COLOURS: [[u8; 3]; 4] = [[200, 40, 40], [40, 180, 60], [50, 60, 210], [128, 128, 128]];

/// Red, green, blue and grey quarters, and a decoder's GPU buffers with them.
fn decoded(w: u16, h: u16, frames: u64, mut show: impl FnMut(GpuSurface)) {
    start_binder();
    let config = H264EncoderConfig {
        width: w,
        height: h,
        fps: 30,
        bitrate_kbps: 3_000,
        max_bitrate_kbps: 3_000,
        keyframe_interval: 300,
        low_latency: true,
    };
    let name = hw::encoder_candidates(hw::EncoderPreference::Auto, None).remove(0);
    let mut encoder = H264Encoder::open(&name, &config).unwrap();
    let mut decoder = H264Decoder::open(true).unwrap();
    let target = DecodeTarget {
        max_width: w,
        max_height: h,
        format: DecodedPixelFormat::Rgba,
        allow_gpu: true,
    };
    let (wide, high) = (u32::from(w), u32::from(h));
    let pixels: Vec<u8> = (0..high)
        .flat_map(|y| (0..wide).map(move |x| (x, y)))
        .flat_map(|(x, y)| COLOURS[usize::from(x >= wide / 2) + 2 * usize::from(y >= high / 2)])
        .collect();
    for i in 0..frames {
        let row = usize::from(w) * 3;
        let frame = CapturedFrame::cpu(wide, high, row, PixelFormat::Rgb24, pixels.clone());
        let mut pictures = Vec::new();
        for packet in encoder.encode(&frame, i == 0).unwrap() {
            pictures.extend(
                decoder
                    .decode_at(&packet.data, i * 33_333, &target)
                    .unwrap(),
            );
        }
        std::thread::sleep(Duration::from_millis(15));
        pictures.extend(decoder.poll(&target).unwrap());
        for picture in pictures {
            show(picture.surface.expect("a GPU buffer"));
        }
    }
}

fn assert_quarters(video: &VideoGl, size: (u32, u32)) {
    let output = video.viewers[&FeedKey::Share(1)].output.unwrap();
    let gl = &video.live.as_ref().unwrap().gl;
    let (w, h) = output.size();
    assert_eq!((w, h), size);
    let mut out = vec![0; (w * h * 4) as usize];
    output.bind(gl);
    // SAFETY: `out` holds the whole target.
    unsafe {
        let into = glow::PixelPackData::Slice(Some(&mut out));
        let (w, h) = (w.cast_signed(), h.cast_signed());
        gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, into);
    }
    gl.check("reading").unwrap();
    // The middles, and the outer corners, where padding would show.
    for (at, want) in [
        ((w / 4, h / 4), 0),
        ((w * 3 / 4, h / 4), 1),
        ((w / 4, h * 3 / 4), 2),
        ((w * 3 / 4, h * 3 / 4), 3),
        ((1, 1), 0),
        ((w - 2, 1), 1),
        ((1, h - 2), 2),
        ((w - 2, h - 2), 3),
    ] {
        let got = &out[((at.1 * w + at.0) * 4) as usize..][..4];
        let want = COLOURS[want];
        println!("{at:?}: {got:?} for {want:?}");
        assert!(
            got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 14),
            "{got:?} instead of {want:?} at {at:?} of {w} × {h}"
        );
    }
}

fn feed() -> Arc<Feed> {
    Arc::new(Feed::new(|| ()))
}

fn shown(counter: u64, width: u16, height: u16) -> Shown {
    Shown {
        counter,
        width,
        height,
    }
}

#[test]
fn hardware_buffers_are_drawn_and_reused_and_outlive_the_context() {
    let context = Context::new();
    let mut video = VideoGl::default();
    video.setup(&load);
    assert_eq!(video.support().best(), Route::Surface);
    let feed = feed();
    video.add(FeedKey::Share(1), Arc::clone(&feed));
    feed.set_tile((321, 400));
    let (mut count, mut last) = (0, None);
    // Far more pictures than there are buffers.
    decoded(642, 362, 60, |surface| {
        count += 1;
        last = Some(surface.clone());
        feed.put_surface(shown(count, 642, 362), surface);
        assert_eq!(video.render().len(), 1, "picture {count} was not drawn");
    });
    println!("{count} pictures, {last:?}");
    assert!(count >= 50, "only {count} pictures");
    assert_quarters(&video, (321, 181));

    // What a trip to the background does: the picture is still there in a new context.
    video.teardown();
    drop(context);
    let _context = Context::new();
    video.setup(&load);
    assert_eq!(feed.route(&video.support()), Route::Surface);
    feed.put_surface(shown(count, 642, 362), last.unwrap());
    assert_eq!(video.render().len(), 1);
    assert_quarters(&video, (321, 181));
    video.teardown();
}
