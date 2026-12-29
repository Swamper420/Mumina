//! X11 screen capture: pictures through shared memory, the pointer from XFixes, and XDamage to
//! know when nothing changed. Speaks the protocol itself, so no X libraries are needed.

mod monitors;
mod shm;

use std::sync::Arc;
use std::time::Duration;

use tracing::{debug, warn};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::damage::{ConnectionExt as _, ReportLevel};
use x11rb::protocol::shm::ConnectionExt as _;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat, Visualtype};
use x11rb::rust_connection::RustConnection;

use crate::capture::ScreenCapturer;
use crate::capture::cursor::{self, CursorImage};
use crate::capture::pace::FramePacer;
use crate::{CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError};
use monitors::Region;
use shm::Segment;

type X11Error = Box<dyn std::error::Error + Send + Sync>;

/// How often to look for changes while there are none.
const IDLE_POLL: Duration = Duration::from_millis(8);

fn capture_failed(err: impl std::fmt::Display) -> VideoError {
    VideoError::CaptureFailed(format!("X11: {err}"))
}

pub(super) fn list_x11_monitors() -> Vec<ScreenSource> {
    let found = x11rb::connect(None)
        .map_err(X11Error::from)
        .and_then(|(conn, screen)| monitors::regions(&conn, screen));
    match found {
        Ok(regions) => regions.iter().map(source).collect(),
        Err(err) => {
            warn!(error = %err, "can't list X11 monitors");
            Vec::new()
        }
    }
}

/// See [`monitors::matching_refresh`].
#[cfg(mumina_pipewire)]
pub(super) fn monitor_refresh(
    position: Option<(i32, i32)>,
    size: Option<(i32, i32)>,
) -> Option<u16> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let found = monitors::monitors(&conn, conn.setup().roots[screen].root).ok()?;
    monitors::matching_refresh(&found, position, size)
}

fn source(region: &Region) -> ScreenSource {
    ScreenSource {
        id: region.id.clone(),
        name: region.name.clone(),
        width: region.width,
        height: region.height,
        is_primary: region.is_primary,
        kind: ScreenSourceKind::Monitor,
        refresh_hz: region.refresh_hz,
    }
}

/// How the server lays out pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Layout {
    bytes_per_pixel: usize,
    /// Rows are padded to this many bytes.
    row_align: usize,
    red: u32,
    green: u32,
    blue: u32,
}

impl Layout {
    fn of_root(conn: &RustConnection, screen: usize) -> Result<Self, VideoError> {
        let setup = conn.setup();
        let screen = &setup.roots[screen];
        let format = setup
            .pixmap_formats
            .iter()
            .find(|f| f.depth == screen.root_depth);
        let visual: Option<&Visualtype> = screen
            .allowed_depths
            .iter()
            .flat_map(|d| &d.visuals)
            .find(|v| v.visual_id == screen.root_visual);
        match (format, visual) {
            (Some(format), Some(visual)) if matches!(format.bits_per_pixel, 16 | 24 | 32) => {
                Ok(Self {
                    bytes_per_pixel: usize::from(format.bits_per_pixel / 8),
                    row_align: usize::from(format.scanline_pad / 8).max(1),
                    red: visual.red_mask,
                    green: visual.green_mask,
                    blue: visual.blue_mask,
                })
            }
            _ => Err(capture_failed("the screen has an unusual colour depth")),
        }
    }

    const fn stride(&self, width: u32) -> usize {
        (width as usize * self.bytes_per_pixel).next_multiple_of(self.row_align)
    }

    /// `src` as tightly packed BGRX.
    fn convert(&self, src: &[u8], width: u32, out: &mut Vec<u8>) {
        out.clear();
        let row = width as usize * self.bytes_per_pixel;
        let plain = (self.bytes_per_pixel, self.red, self.green, self.blue)
            == (4, 0x00FF_0000, 0x0000_FF00, 0x0000_00FF);
        for line in src.chunks_exact(self.stride(width)) {
            if plain {
                out.extend_from_slice(&line[..row]);
                continue;
            }
            out.extend(
                line[..row]
                    .chunks_exact(self.bytes_per_pixel)
                    .flat_map(|px| {
                        let mut word = [0; 4];
                        word[..px.len()].copy_from_slice(px);
                        let word = u32::from_le_bytes(word);
                        let channel = |mask: u32| {
                            let max = u64::from(mask >> mask.trailing_zeros().min(31)).max(1);
                            let value = u64::from((word & mask) >> mask.trailing_zeros().min(31));
                            ((value * 255 + max / 2) / max) as u8
                        };
                        [
                            channel(self.blue),
                            channel(self.green),
                            channel(self.red),
                            255,
                        ]
                    }),
            );
        }
    }
}

/// The pointer as the X server shows it. Applications hide it with an empty image.
#[derive(Clone, PartialEq, Eq)]
struct Pointer {
    serial: u32,
    /// Top left corner of the image, relative to the captured part.
    x: i32,
    y: i32,
}

pub(super) struct X11ScreenCapturer {
    conn: RustConnection,
    screen: usize,
    region: Region,
    layout: Layout,
    segment: Option<Segment>,
    /// The damage object, where the server can tell what changed.
    damage: Option<u32>,
    has_xfixes: bool,
    pacer: FramePacer,
    changed: bool,
    pointer: Option<Pointer>,
    cursor: Option<(u32, Arc<CursorImage>)>,
}

impl X11ScreenCapturer {
    pub(super) fn open(source_id: Option<&str>, fps: u8) -> Result<Self, VideoError> {
        let (conn, screen) = x11rb::connect(None)
            .map_err(|e| VideoError::CaptureUnavailable(format!("no X11 display: {e}")))?;
        let regions = monitors::regions(&conn, screen).map_err(capture_failed)?;
        let region = match source_id {
            Some(id) => regions.into_iter().find(|r| r.id == id),
            None => {
                let primary = regions.iter().position(|r| r.is_primary).unwrap_or(0);
                regions.into_iter().nth(primary)
            }
        }
        .ok_or_else(|| VideoError::SourceNotFound(source_id.unwrap_or_default().to_string()))?;
        let layout = Layout::of_root(&conn, screen)?;
        let has_xfixes = match conn
            .xfixes_query_version(4, 0)
            .map_err(X11Error::from)
            .and_then(|c| Ok(c.reply()?))
        {
            Ok(_) => true,
            Err(err) => {
                warn!(error = %err, "no XFixes: the pointer will not be visible");
                false
            }
        };
        let damage = watch(&conn, conn.setup().roots[screen].root)
            .inspect_err(|err| debug!(error = %err, "no XDamage: sending every picture"))
            .ok();
        let mut this = Self {
            conn,
            screen,
            region,
            layout,
            segment: None,
            damage,
            has_xfixes,
            pacer: FramePacer::new(fps),
            changed: true,
            pointer: None,
            cursor: None,
        };
        this.allocate();
        Ok(this)
    }

    fn root(&self) -> u32 {
        self.conn.setup().roots[self.screen].root
    }

    fn allocate(&mut self) {
        if let Some(old) = self.segment.take() {
            let _ = self.conn.shm_detach(old.id);
        }
        let len = self.layout.stride(self.region.width) * self.region.height as usize;
        self.segment = Segment::new(&self.conn, len);
        if self.segment.is_none() {
            warn!("no X11 shared memory: capturing will be slow");
        }
    }

    /// Note what happened on the screen since the last call.
    fn look(&mut self) -> Result<(), X11Error> {
        while let Some(event) = self.conn.poll_for_event()? {
            if let Event::DamageNotify(damage) = event {
                let (area, r) = (damage.area, &self.region);
                let overlaps = |pos: i16, len: u16, start: i32, size: u32| {
                    i32::from(pos) < start + size as i32 && start < i32::from(pos) + i32::from(len)
                };
                self.changed |= overlaps(area.x, area.width, r.x, r.width)
                    && overlaps(area.y, area.height, r.y, r.height);
            }
        }
        self.changed |= self.damage.is_none();

        if !self.has_xfixes {
            return Ok(());
        }
        let shown = self.conn.xfixes_get_cursor_image()?.reply()?;
        if self.cursor.as_ref().map(|(serial, _)| *serial) != Some(shown.cursor_serial) {
            let image = CursorImage::from_argb_words(
                u32::from(shown.width),
                u32::from(shown.height),
                (i32::from(shown.xhot), i32::from(shown.yhot)),
                &shown.cursor_image,
            );
            self.cursor = image.map(|image| (shown.cursor_serial, Arc::new(image)));
        }
        let x = i32::from(shown.x) - i32::from(shown.xhot) - self.region.x;
        let y = i32::from(shown.y) - i32::from(shown.yhot) - self.region.y;
        let visible = self.cursor.is_some()
            && x < self.region.width as i32
            && y < self.region.height as i32
            && x + i32::from(shown.width) > 0
            && y + i32::from(shown.height) > 0;
        let pointer = visible.then_some(Pointer {
            serial: shown.cursor_serial,
            x,
            y,
        });
        self.changed |= pointer != self.pointer;
        self.pointer = pointer;
        Ok(())
    }

    fn grab(&mut self, out: &mut Vec<u8>) -> Result<(), X11Error> {
        if let Some(damage) = self.damage {
            // Before the picture is taken: what changes during that is reported again.
            self.conn
                .damage_subtract(damage, x11rb::NONE, x11rb::NONE)?;
        }
        let (x, y) = (self.region.x as i16, self.region.y as i16);
        let (w, h) = (self.region.width as u16, self.region.height as u16);
        match &self.segment {
            Some(segment) => {
                self.conn
                    .shm_get_image(
                        self.root(),
                        x,
                        y,
                        w,
                        h,
                        !0,
                        u8::from(ImageFormat::Z_PIXMAP),
                        segment.id,
                        0,
                    )?
                    .reply()?;
                self.layout.convert(segment.bytes(), self.region.width, out);
            }
            None => {
                let image = self
                    .conn
                    .get_image(ImageFormat::Z_PIXMAP, self.root(), x, y, w, h, !0)?
                    .reply()?;
                self.layout.convert(&image.data, self.region.width, out);
            }
        }
        if out.len() != self.region.width as usize * self.region.height as usize * 4 {
            return Err("the server sent an incomplete picture".into());
        }
        if let (Some(at), Some((_, image))) = (&self.pointer, &self.cursor) {
            let (w, h) = (self.region.width, self.region.height);
            cursor::blend(out, w as usize * 4, w, h, at.x, at.y, image);
        }
        self.changed = false;
        Ok(())
    }

    /// The monitor may have another size or place now. `false` if that is not the case.
    fn follow_monitor(&mut self) -> bool {
        let Ok(regions) = monitors::regions(&self.conn, self.screen) else {
            return false;
        };
        match regions.into_iter().find(|r| r.id == self.region.id) {
            Some(region) if region != self.region => {
                self.region = region;
                self.changed = true;
                self.allocate();
                true
            }
            _ => false,
        }
    }
}

/// Have the server report changes on the screen.
fn watch(conn: &RustConnection, root: u32) -> Result<u32, X11Error> {
    conn.damage_query_version(1, 1)?.reply()?;
    let damage = conn.generate_id()?;
    conn.damage_create(damage, root, ReportLevel::DELTA_RECTANGLES)?
        .check()?;
    Ok(damage)
}

impl ScreenCapturer for X11ScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        source(&self.region)
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }

    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        let deadline = std::time::Instant::now() + timeout;
        if !self.pacer.wait_for_push(timeout) {
            return Ok(None);
        }
        loop {
            self.look().map_err(capture_failed)?;
            if self.changed {
                break;
            }
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            std::thread::sleep(left.min(IDLE_POLL).min(self.pacer.period()));
        }
        let taken = std::time::Instant::now();
        if let Err(err) = self.grab(storage) {
            if self.follow_monitor() {
                return Ok(None);
            }
            return Err(capture_failed(format!(
                "reading the screen failed ({err}); it may have changed or not be readable"
            )));
        }
        self.pacer.took();
        Ok(Some(CapturedFrame {
            captured_at: taken,
            ..CapturedFrame::cpu(
                self.region.width,
                self.region.height,
                self.region.width as usize * 4,
                PixelFormat::Bgra,
                std::mem::take(storage),
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::has_x11_display;
    use super::*;

    const XRGB: Layout = Layout {
        bytes_per_pixel: 4,
        row_align: 4,
        red: 0x00FF_0000,
        green: 0x0000_FF00,
        blue: 0x0000_00FF,
    };

    #[test]
    fn every_colour_depth_becomes_bgrx() {
        let mut out = Vec::new();
        XRGB.convert(&[1, 2, 3, 0, 4, 5, 6, 0], 1, &mut out);
        assert_eq!(out, [1, 2, 3, 0, 4, 5, 6, 0]);

        let ten_bit = Layout {
            red: 0x3FF0_0000,
            green: 0x000F_FC00,
            blue: 0x0000_03FF,
            ..XRGB
        };
        let px = (1023u32 << 20 | 512 << 10).to_le_bytes();
        ten_bit.convert(&px, 1, &mut out);
        assert_eq!(out, [0, 128, 255, 255]);

        let rgb565 = Layout {
            bytes_per_pixel: 2,
            red: 0xF800,
            green: 0x07E0,
            blue: 0x001F,
            ..XRGB
        };
        // One pixel per row, padded to four bytes.
        rgb565.convert(&[0x1F, 0xF8, 9, 9, 0xE0, 0x07, 9, 9], 1, &mut out);
        assert_eq!(out, [255, 0, 255, 255, 0, 255, 0, 255]);
    }

    /// Regression: an X protocol error used to end the app. Reading an off-screen region always
    /// fails with BadMatch.
    #[test]
    fn x11_protocol_error_is_reported_not_fatal() {
        if !has_x11_display() {
            return; // No X server (e.g. CI): nothing to exercise.
        }
        let Ok(mut cap) = X11ScreenCapturer::open(None, 30) else {
            return;
        };
        cap.region.id = "gone".into();
        cap.region.x = 1 << 14;
        cap.region.y = 1 << 14;
        cap.damage = None;
        for _ in 0..2 {
            let err = cap.next_frame(Duration::from_millis(50));
            assert!(matches!(err, Err(VideoError::CaptureFailed(_))), "{err:?}");
        }
    }
}
