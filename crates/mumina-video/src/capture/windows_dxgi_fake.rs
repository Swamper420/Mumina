//! The capturer against a display that only exists here: COM objects that behave like
//! `IDXGIOutput1` and `IDXGIOutputDuplication` and complain when they are used wrongly. Everything
//! behind them is real, on the software rasteriser.
// Justification: implements COM interfaces by hand for tests.
#![allow(unsafe_code)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::*;
use crate::d3d11::{D3d11Texture, testing};

pub(super) const S_OK: i32 = 0;
pub(super) const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
pub(super) const WAIT_TIMEOUT: i32 = 0x887A_0027_u32 as i32;
pub(super) const ACCESS_LOST: i32 = 0x887A_0026_u32 as i32;
pub(super) const ACCESS_DENIED: i32 = 0x8007_0005_u32 as i32;

pub(super) const W: u32 = 48;
pub(super) const H: u32 = 32;
/// Time for things that should happen at once, on a slow machine.
pub(super) const SOON: Duration = Duration::from_secs(5);
/// Time in which nothing should happen.
pub(super) const QUIET: Duration = Duration::from_millis(30);

pub(super) type Method = *const c_void;

unsafe extern "C" {
    pub(super) fn mdx_open_on(
        output: *mut c_void,
        device: *mut c_void,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut c_void;
}

unsafe extern "system" {
    pub(super) fn QueryPerformanceCounter(ticks: *mut i64) -> i32;
}

#[derive(Default)]
pub(super) struct Change {
    pub(super) image: Option<D3d11Texture>,
    pub(super) pointer: Option<(bool, i32, i32)>,
    pub(super) shape: Option<(ShapeInfo, Vec<u8>)>,
}

pub(super) enum Step {
    Change(Change),
    Fail(i32),
}

#[derive(Default)]
pub(super) struct State {
    pub(super) steps: VecDeque<Step>,
    /// Results of the next calls to DuplicateOutput. Afterwards it works.
    pub(super) duplicate: VecDeque<i32>,
    pub(super) rotation: i32,
    pub(super) shape: Option<(ShapeInfo, Vec<u8>)>,
    pub(super) holding: bool,
    /// Duplications in existence. Windows allows one.
    pub(super) alive: u32,
    pub(super) started: u32,
}

#[derive(Clone, Default)]
pub(super) struct Desktop(pub(super) Arc<Mutex<State>>);

impl Desktop {
    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("state")
    }
}

/// A COM object: the vtable pointer comes first.
#[repr(C)]
pub(super) struct Object {
    vtable: *const Method,
    refs: AtomicU32,
    desktop: Desktop,
    is_duplication: bool,
}

impl Object {
    pub(super) fn create(
        vtable: Vec<Method>,
        desktop: &Desktop,
        is_duplication: bool,
    ) -> *mut c_void {
        Box::into_raw(Box::new(Self {
            vtable: vtable.leak().as_ptr(),
            refs: AtomicU32::new(1),
            desktop: desktop.clone(),
            is_duplication,
        }))
        .cast()
    }
}

pub(super) unsafe fn object<'a>(this: *mut c_void) -> &'a Object {
    unsafe { &*this.cast::<Object>() }
}

/// Answers for every interface. The shim only asks for the one it needs.
pub(super) unsafe extern "system" fn query(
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

pub(super) unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    unsafe { object(this) }.refs.fetch_add(1, Ordering::AcqRel) + 1
}

pub(super) unsafe extern "system" fn release(this: *mut c_void) -> u32 {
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

pub(super) unsafe extern "system" fn unexpected() -> i32 {
    E_NOTIMPL
}

/// `IUnknown`, then `count` methods in all, that fail unless they are replaced.
pub(super) fn vtable(count: usize, methods: &[(usize, Method)]) -> Vec<Method> {
    let mut table = vec![unexpected as Method; count];
    table[..3].copy_from_slice(&[query as Method, add_ref as Method, release as Method]);
    for (slot, method) in methods {
        table[*slot] = *method;
    }
    table
}

pub(super) unsafe extern "system" fn duplicate_output(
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
pub(super) struct Desc {
    width: u32,
    height: u32,
    refresh: [u32; 2],
    format: u32,
    scanline: u32,
    scaling: u32,
    rotation: i32,
    in_system_memory: i32,
}

pub(super) unsafe extern "system" fn get_desc(this: *mut c_void, out: *mut Desc) {
    let state = unsafe { object(this) }.desktop.state();
    let desc = unsafe { &mut *out };
    // What it says about the size is deliberately wrong: the texture is what counts.
    (desc.width, desc.height) = (1, 1);
    desc.rotation = state.rotation;
}

/// `DXGI_OUTDUPL_FRAME_INFO`
#[repr(C)]
pub(super) struct FrameInfo {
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

pub(super) unsafe extern "system" fn acquire_next_frame(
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

pub(super) unsafe fn as_dxgi_resource(texture: *mut c_void) -> *mut c_void {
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

pub(super) unsafe extern "system" fn get_frame_pointer_shape(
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

pub(super) unsafe extern "system" fn release_frame(this: *mut c_void) -> i32 {
    let mut state = unsafe { object(this) }.desktop.state();
    assert!(state.holding);
    state.holding = false;
    S_OK
}

pub(super) struct Fixture {
    pub(super) device: ComRef,
    pub(super) desktop: Desktop,
    pub(super) capturer: DxgiScreenCapturer,
}

impl Fixture {
    pub(super) fn new(gpu: bool) -> Self {
        Self::rotated(gpu, 1)
    }

    pub(super) fn rotated(gpu: bool, rotation: i32) -> Self {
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

    pub(super) fn push(&self, change: Change) {
        self.desktop.state().steps.push_back(Step::Change(change));
    }

    pub(super) fn fail(&self, hr: i32) {
        self.desktop.state().steps.push_back(Step::Fail(hr));
    }

    pub(super) fn image(&self, width: u32, height: u32, pixels: &[u8]) -> Option<D3d11Texture> {
        Some(testing::picture(&self.device, width, height, pixels))
    }

    pub(super) fn next(&mut self, timeout: Duration) -> Option<CapturedFrame> {
        self.capturer.next_frame(timeout).expect("capture works")
    }
}
