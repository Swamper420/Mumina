//! The capturer against a display that only exists here: COM objects that behave like
//! `IDXGIOutput1` and `IDXGIOutputDuplication` and complain when they are used wrongly. Everything
//! behind them is real, on the software rasteriser.
// Justification: implements COM interfaces by hand for tests.
#![allow(unsafe_code)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::*;
use crate::GpuSurface;
use crate::capture::cursor::CursorImage;
use crate::d3d11::{D3d11Texture, testing};

const S_OK: i32 = 0;
const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
const WAIT_TIMEOUT: i32 = 0x887A_0027_u32 as i32;
const ACCESS_LOST: i32 = 0x887A_0026_u32 as i32;
const ACCESS_DENIED: i32 = 0x8007_0005_u32 as i32;

const W: u32 = 48;
const H: u32 = 32;
/// Time for things that should happen at once, on a slow machine.
const SOON: Duration = Duration::from_secs(5);
/// Time in which nothing should happen.
const QUIET: Duration = Duration::from_millis(30);

type Method = *const c_void;

unsafe extern "C" {
    fn mdx_open_on(
        output: *mut c_void,
        device: *mut c_void,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut c_void;
}

unsafe extern "system" {
    fn QueryPerformanceCounter(ticks: *mut i64) -> i32;
}

#[derive(Default)]
struct Change {
    image: Option<D3d11Texture>,
    pointer: Option<(bool, i32, i32)>,
    shape: Option<(ShapeInfo, Vec<u8>)>,
}

enum Step {
    Change(Change),
    Fail(i32),
}

#[derive(Default)]
struct State {
    steps: VecDeque<Step>,
    /// Results of the next calls to DuplicateOutput. Afterwards it works.
    duplicate: VecDeque<i32>,
    rotation: i32,
    shape: Option<(ShapeInfo, Vec<u8>)>,
    holding: bool,
    /// Duplications in existence. Windows allows one.
    alive: u32,
    started: u32,
}

#[derive(Clone, Default)]
struct Desktop(Arc<Mutex<State>>);

impl Desktop {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("state")
    }
}

/// A COM object: the vtable pointer comes first.
#[repr(C)]
struct Object {
    vtable: *const Method,
    refs: AtomicU32,
    desktop: Desktop,
    is_duplication: bool,
}

impl Object {
    fn create(vtable: Vec<Method>, desktop: &Desktop, is_duplication: bool) -> *mut c_void {
        Box::into_raw(Box::new(Self {
            vtable: vtable.leak().as_ptr(),
            refs: AtomicU32::new(1),
            desktop: desktop.clone(),
            is_duplication,
        }))
        .cast()
    }
}

unsafe fn object<'a>(this: *mut c_void) -> &'a Object {
    unsafe { &*this.cast::<Object>() }
}

/// Answers for every interface. The shim only asks for the one it needs.
unsafe extern "system" fn query(
    this: *mut c_void,
    _iid: *const c_void,
    out: *mut *mut c_void,
) -> i32 {
    unsafe {
        add_ref(this);
        *out = this;
    }
    S_OK
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    unsafe { object(this) }.refs.fetch_add(1, Ordering::AcqRel) + 1
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    let left = unsafe { object(this) }.refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        let gone = unsafe { Box::from_raw(this.cast::<Object>()) };
        if gone.is_duplication {
            let mut state = gone.desktop.state();
            assert!(!state.holding, "duplication ended with a frame still held");
            state.alive -= 1;
        }
    }
    left
}

unsafe extern "system" fn unexpected() -> i32 {
    E_NOTIMPL
}

/// `IUnknown`, then `count` methods in all, that fail unless they are replaced.
fn vtable(count: usize, methods: &[(usize, Method)]) -> Vec<Method> {
    let mut table = vec![unexpected as Method; count];
    table[..3].copy_from_slice(&[query as Method, add_ref as Method, release as Method]);
    for (slot, method) in methods {
        table[*slot] = *method;
    }
    table
}

unsafe extern "system" fn duplicate_output(
    this: *mut c_void,
    device: *mut c_void,
    out: *mut *mut c_void,
) -> i32 {
    assert!(!device.is_null());
    let desktop = &unsafe { object(this) }.desktop;
    let mut state = desktop.state();
    assert_eq!(state.alive, 0, "the old duplication must be released first");
    let result = state.duplicate.pop_front().unwrap_or(S_OK);
    if result != S_OK {
        return result;
    }
    state.alive += 1;
    state.started += 1;
    let methods = [
        (7, get_desc as Method),
        (8, acquire_next_frame as Method),
        (11, get_frame_pointer_shape as Method),
        (14, release_frame as Method),
    ];
    unsafe { *out = Object::create(vtable(15, &methods), desktop, true) };
    S_OK
}

/// `DXGI_OUTDUPL_DESC`
#[repr(C)]
struct Desc {
    width: u32,
    height: u32,
    refresh: [u32; 2],
    format: u32,
    scanline: u32,
    scaling: u32,
    rotation: i32,
    in_system_memory: i32,
}

unsafe extern "system" fn get_desc(this: *mut c_void, out: *mut Desc) {
    let state = unsafe { object(this) }.desktop.state();
    let desc = unsafe { &mut *out };
    // What it says about the size is deliberately wrong: the texture is what counts.
    (desc.width, desc.height) = (1, 1);
    desc.rotation = state.rotation;
}

/// `DXGI_OUTDUPL_FRAME_INFO`
#[repr(C)]
struct FrameInfo {
    present_time: i64,
    mouse_time: i64,
    accumulated: u32,
    coalesced: i32,
    protected: i32,
    pointer: [i32; 2],
    visible: i32,
    metadata_bytes: u32,
    shape_bytes: u32,
}

unsafe extern "system" fn acquire_next_frame(
    this: *mut c_void,
    timeout_ms: u32,
    info: *mut FrameInfo,
    resource: *mut *mut c_void,
) -> i32 {
    let desktop = &unsafe { object(this) }.desktop;
    let mut state = desktop.state();
    assert!(
        !state.holding,
        "the last frame must be released before the next"
    );
    let change = match state.steps.pop_front() {
        Some(Step::Change(change)) => change,
        Some(Step::Fail(hr)) => return hr,
        None => {
            drop(state);
            std::thread::sleep(Duration::from_millis(u64::from(timeout_ms)));
            return WAIT_TIMEOUT;
        }
    };
    let mut now = 0;
    unsafe { QueryPerformanceCounter(&mut now) };
    let (visible, x, y) = change.pointer.unwrap_or_default();
    unsafe {
        *info = FrameInfo {
            present_time: if change.image.is_some() { now } else { 0 },
            mouse_time: if change.pointer.is_some() { now } else { 0 },
            accumulated: u32::from(change.image.is_some()),
            coalesced: 0,
            protected: 0,
            pointer: [x, y],
            visible: i32::from(visible),
            metadata_bytes: 0,
            shape_bytes: change.shape.as_ref().map_or(0, |(_, d)| d.len() as u32),
        };
        *resource = match &change.image {
            Some(texture) => as_dxgi_resource(texture.raw_texture()),
            None => std::ptr::null_mut(),
        };
    }
    state.shape = change.shape;
    state.holding = true;
    S_OK
}

unsafe fn as_dxgi_resource(texture: *mut c_void) -> *mut c_void {
    // IID_IDXGIResource, 035f3ab4-482e-4e50-b41f-8a7f8bd8960b
    let iid: [u8; 16] = [
        0xb4, 0x3a, 0x5f, 0x03, 0x2e, 0x48, 0x50, 0x4e, 0xb4, 0x1f, 0x8a, 0x7f, 0x8b, 0xd8, 0x96,
        0x0b,
    ];
    type Query = unsafe extern "system" fn(*mut c_void, *const u8, *mut *mut c_void) -> i32;
    let mut out = std::ptr::null_mut();
    unsafe {
        let vtable = *texture.cast::<*const Query>();
        assert_eq!((*vtable)(texture, iid.as_ptr(), &mut out), S_OK);
    }
    out
}

unsafe extern "system" fn get_frame_pointer_shape(
    this: *mut c_void,
    size: u32,
    out: *mut u8,
    needed: *mut u32,
    info: *mut [u32; 6],
) -> i32 {
    let state = unsafe { object(this) }.desktop.state();
    assert!(state.holding, "the shape belongs to the frame being held");
    let (shape, data) = state.shape.as_ref().expect("a shape was announced");
    assert_eq!(size as usize, data.len());
    unsafe {
        *needed = size;
        std::ptr::copy_nonoverlapping(data.as_ptr(), out, data.len());
        *info = [
            shape.kind as u32,
            shape.width as u32,
            shape.height as u32,
            shape.pitch as u32,
            0,
            0,
        ];
    }
    S_OK
}

unsafe extern "system" fn release_frame(this: *mut c_void) -> i32 {
    let mut state = unsafe { object(this) }.desktop.state();
    assert!(state.holding);
    state.holding = false;
    S_OK
}

struct Fixture {
    device: ComRef,
    desktop: Desktop,
    capturer: DxgiScreenCapturer,
}

impl Fixture {
    fn new(gpu: bool) -> Self {
        Self::rotated(gpu, 1)
    }

    fn rotated(gpu: bool, rotation: i32) -> Self {
        let device = testing::device();
        let desktop = Desktop::default();
        desktop.state().rotation = rotation;
        let output = Object::create(
            vtable(23, &[(22, duplicate_output as Method)]),
            &desktop,
            false,
        );
        let mut err = ErrText::new();
        let handle = unsafe { mdx_open_on(output, device.as_ptr(), err.ptr(), ErrText::LEN) };
        unsafe { release(output) };
        assert!(!handle.is_null(), "{}", err.text());
        assert_eq!(unsafe { mdx_can_compose(handle) }, 1, "{}", err.text());
        let monitor = WinMonitor {
            id: "test".into(),
            name: "Test".into(),
            x: -1920,
            y: 0,
            width: W,
            height: H,
            is_primary: false,
            refresh_hz: Some(144),
            device: Vec::new(),
        };
        let config = CaptureConfig {
            fps: 120,
            allow_gpu: gpu,
            ..CaptureConfig::default()
        };
        let capturer =
            DxgiScreenCapturer::start(Duplicator(handle), monitor, &config).expect("capturer");
        Self {
            device,
            desktop,
            capturer,
        }
    }

    fn push(&self, change: Change) {
        self.desktop.state().steps.push_back(Step::Change(change));
    }

    fn fail(&self, hr: i32) {
        self.desktop.state().steps.push_back(Step::Fail(hr));
    }

    fn image(&self, width: u32, height: u32, pixels: &[u8]) -> Option<D3d11Texture> {
        Some(testing::picture(&self.device, width, height, pixels))
    }

    fn next(&mut self, timeout: Duration) -> Option<CapturedFrame> {
        self.capturer.next_frame(timeout).expect("capture works")
    }
}

/// Colour of a frame, wherever it lies. Alpha has no meaning.
fn pixels(frame: &CapturedFrame) -> Vec<u8> {
    let mut data = frame.data.clone();
    if let Some(GpuSurface::D3d11(texture)) = &frame.surface {
        assert_eq!((texture.width, texture.height), (frame.width, frame.height));
        texture.read_bgra(&mut data).expect("readback");
    }
    assert_eq!(data.len(), (frame.width * frame.height * 4) as usize);
    opaque(data)
}

fn opaque(mut data: Vec<u8>) -> Vec<u8> {
    for px in data.chunks_mut(4) {
        px[3] = 255;
    }
    data
}

/// A picture in which no two neighbours are alike.
fn pattern(width: u32, height: u32, seed: u32) -> Vec<u8> {
    (0..width * height)
        .flat_map(|i| {
            let v = i.wrapping_mul(2_654_435_761).wrapping_add(seed * 977);
            [(v >> 8) as u8, (v >> 16) as u8, (v >> 24) as u8, 255]
        })
        .collect()
}

fn with_pointer(mut picture: Vec<u8>, image: &CursorImage, x: i32, y: i32) -> Vec<u8> {
    cursor::blend(&mut picture, W as usize * 4, W, H, x, y, image);
    opaque(picture)
}

/// 8 x 8 pixels of every kind: opaque, half clear, clear.
fn colour_shape() -> (ShapeInfo, Vec<u8>) {
    let data = (0..64u32)
        .flat_map(|i| [(i * 3) as u8, (i * 5) as u8, 200, (i * 4) as u8])
        .collect();
    let info = ShapeInfo {
        kind: 2,
        width: 8,
        height: 8,
        pitch: 32,
    };
    (info, data)
}

fn masked_shape() -> (ShapeInfo, Vec<u8>) {
    let (info, mut data) = colour_shape();
    for (i, px) in data.chunks_mut(4).enumerate() {
        px[3] = if i % 3 == 0 { 0 } else { 255 };
    }
    (ShapeInfo { kind: 4, ..info }, data)
}

fn text_beam() -> (ShapeInfo, Vec<u8>) {
    let info = ShapeInfo {
        kind: 1,
        width: 8,
        height: 16,
        pitch: 1,
    };
    let mut data = vec![0b1010_1010; 8];
    data.extend([0b1100_1100; 8]);
    (info, data)
}

#[test]
fn every_pointer_kind_looks_the_same_on_the_gpu_and_the_cpu() {
    let picture = pattern(W, H, 1);
    for (gpu, shape) in [colour_shape(), masked_shape(), text_beam()]
        .into_iter()
        .flat_map(|shape| [(true, shape.clone()), (false, shape)])
    {
        let image = decode_shape(shape.0, &shape.1).expect("shape");
        // Inside, and cut off at each corner.
        for (x, y) in [(10, 9), (-3, -5), (W as i32 - 2, H as i32 - 6), (-7, 28)] {
            let mut fixture = Fixture::new(gpu);
            fixture.push(Change {
                image: fixture.image(W, H, &picture),
                pointer: Some((true, x, y)),
                shape: Some(shape.clone()),
            });
            let frame = fixture.next(SOON).expect("frame");
            assert_eq!(frame.surface.is_some(), gpu);
            assert!(
                pixels(&frame) == with_pointer(picture.clone(), &image, x, y),
                "gpu {gpu}, kind {}, at {x},{y}",
                shape.0.kind
            );
        }
    }
}

#[test]
fn moving_the_pointer_over_a_still_desktop_leaves_no_trail() {
    for gpu in [true, false] {
        let mut fixture = Fixture::new(gpu);
        let picture = pattern(W, H, 2);
        let shape = colour_shape();
        let image = decode_shape(shape.0, &shape.1).expect("shape");
        fixture.push(Change {
            image: fixture.image(W, H, &picture),
            pointer: Some((true, 5, 5)),
            shape: Some(shape),
        });
        let mut last = fixture.next(SOON).expect("first frame").captured_at;
        for (x, y) in [(6, 5), (20, 11), (-2, 3)] {
            fixture.push(Change {
                pointer: Some((true, x, y)),
                ..Change::default()
            });
            let frame = fixture.next(SOON).expect("frame for a moved pointer");
            assert!(pixels(&frame) == with_pointer(picture.clone(), &image, x, y));
            assert!(frame.captured_at > last);
            last = frame.captured_at;
        }
        // Hidden, or drawn into the desktop by Windows: either way not by us.
        fixture.push(Change {
            pointer: Some((false, 20, 11)),
            ..Change::default()
        });
        let frame = fixture.next(SOON).expect("frame without pointer");
        assert!(pixels(&frame) == picture);
    }
}

#[test]
fn nothing_visible_changed_means_no_frame() {
    let mut fixture = Fixture::new(true);
    assert!(fixture.next(QUIET).is_none(), "no image yet");
    fixture.push(Change {
        image: fixture.image(W, H, &pattern(W, H, 3)),
        pointer: Some((true, 4, 4)),
        shape: Some(colour_shape()),
    });
    assert!(fixture.next(SOON).is_some());
    assert!(fixture.next(QUIET).is_none(), "still");
    fixture.push(Change {
        pointer: Some((true, 4, 4)),
        ..Change::default()
    });
    assert!(fixture.next(QUIET).is_none(), "reported, but did not move");
    fixture.push(Change {
        pointer: Some((false, 0, 0)),
        ..Change::default()
    });
    assert!(fixture.next(SOON).is_some(), "went to another monitor");
    for x in 0..5 {
        fixture.push(Change {
            pointer: Some((false, x, x)),
            ..Change::default()
        });
    }
    assert!(fixture.next(QUIET).is_none(), "moves on another monitor");
}

#[test]
fn rotated_displays_come_out_upright_with_the_pointer_in_place() {
    let shape = text_beam();
    let image = decode_shape(shape.0, &shape.1).expect("shape");
    for (code, rotation) in [
        (2, Rotation::Quarter),
        (3, Rotation::Half),
        (4, Rotation::ThreeQuarters),
    ] {
        for gpu in [true, false] {
            let mut fixture = Fixture::rotated(gpu, code);
            let (raw_w, raw_h) = if rotation == Rotation::Half {
                (W, H)
            } else {
                (H, W)
            };
            let raw = pattern(raw_w, raw_h, 4);
            fixture.push(Change {
                image: fixture.image(raw_w, raw_h, &raw),
                pointer: Some((true, 30, 2)),
                shape: Some(shape.clone()),
            });
            let frame = fixture.next(SOON).expect("frame");
            assert_eq!((frame.width, frame.height), (W, H));
            let mut expected = vec![0; raw.len()];
            upright(&raw, &mut expected, W, H, rotation);
            assert!(
                pixels(&frame) == with_pointer(expected, &image, 30, 2),
                "{rotation:?}, gpu {gpu}"
            );
        }
    }
}

#[test]
fn a_consumer_that_keeps_all_frames_does_not_block_capture() {
    let mut fixture = Fixture::new(true);
    let mut held = Vec::new();
    for seed in 0..POOL_SIZE as u32 {
        fixture.push(Change {
            image: fixture.image(W, H, &pattern(W, H, seed)),
            ..Change::default()
        });
        held.push(fixture.next(SOON).expect("frame"));
    }
    let newest = pattern(W, H, 99);
    fixture.push(Change {
        image: fixture.image(W, H, &newest),
        ..Change::default()
    });
    let start = Instant::now();
    assert!(fixture.next(QUIET).is_none());
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "waited for a texture"
    );
    // What they hold has not been drawn over.
    for (seed, frame) in held.iter().enumerate() {
        assert!(pixels(frame) == pattern(W, H, seed as u32), "frame {seed}");
    }
    // The newest picture is not lost, although nothing changes any more.
    held.remove(2);
    let frame = fixture.next(SOON).expect("the frame that had to wait");
    assert!(pixels(&frame) == newest);
}

#[test]
fn comes_back_after_a_mode_change_in_the_new_size() {
    for gpu in [true, false] {
        let mut fixture = Fixture::new(gpu);
        fixture.push(Change {
            image: fixture.image(W, H, &pattern(W, H, 5)),
            pointer: Some((true, 4, 4)),
            shape: Some(colour_shape()),
        });
        let old = fixture.next(SOON).expect("frame");
        fixture.fail(ACCESS_LOST);
        let picture = pattern(64, 20, 6);
        fixture.push(Change {
            image: fixture.image(64, 20, &picture),
            ..Change::default()
        });
        let new = fixture.next(SOON).expect("frame after the change");
        assert_eq!((new.width, new.height), (64, 20));
        // Where the pointer is now has not been reported yet.
        assert!(pixels(&new) == picture);
        assert_eq!(fixture.capturer.source_info().width, 64);
        assert_eq!(fixture.desktop.state().started, 2);
        assert_eq!((old.width, old.height), (W, H));
        assert_eq!(pixels(&old).len(), (W * H * 4) as usize);
    }
}

#[test]
fn waits_quietly_while_the_desktop_is_locked() {
    let mut fixture = Fixture::new(true);
    fixture.push(Change {
        image: fixture.image(W, H, &pattern(W, H, 7)),
        ..Change::default()
    });
    assert!(fixture.next(SOON).is_some());
    fixture.fail(ACCESS_LOST);
    fixture
        .desktop
        .state()
        .duplicate
        .extend([ACCESS_DENIED, ACCESS_DENIED]);
    assert!(fixture.next(QUIET).is_none());
    assert_eq!(fixture.desktop.state().started, 1);
    let picture = pattern(W, H, 8);
    fixture.push(Change {
        image: fixture.image(W, H, &picture),
        ..Change::default()
    });
    let frame = fixture.next(SOON).expect("frame after unlocking");
    assert!(pixels(&frame) == picture);
}

#[test]
fn switches_to_cpu_frames_without_starting_over() {
    let mut fixture = Fixture::new(true);
    assert_eq!(fixture.capturer.max_fps(), Some(120));
    let picture = pattern(W, H, 9);
    fixture.push(Change {
        image: fixture.image(W, H, &picture),
        ..Change::default()
    });
    assert!(fixture.next(SOON).expect("frame").surface.is_some());
    fixture.capturer.set_gpu_frames(false);
    let shape = masked_shape();
    let image = decode_shape(shape.0, &shape.1).expect("shape");
    fixture.push(Change {
        pointer: Some((true, 1, 2)),
        shape: Some(shape),
        ..Change::default()
    });
    let frame = fixture.next(SOON).expect("frame");
    assert!(frame.surface.is_none());
    assert!(pixels(&frame) == with_pointer(picture, &image, 1, 2));
    assert_eq!(fixture.desktop.state().started, 1);
}

#[test]
fn closing_gives_everything_back() {
    let fixture = Fixture::new(true);
    let desktop = fixture.desktop.clone();
    drop(fixture);
    // The output and the duplication each hold a clone, so both are gone.
    assert_eq!(Arc::strong_count(&desktop.0), 1);
    assert_eq!(desktop.state().alive, 0);
}
