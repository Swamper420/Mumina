//! The Select and magic Lasso tools on the board: pointer handling, the clipboard keys, and
//! the selection overlays mirrored into `DrawState`.

use std::fmt::Write as _;
use std::rc::Rc;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use super::DrawUi;
use crate::app::App;

/// Highlight colour of a magic lasso selection (the kit's selection blue), and its opacity.
const HIGHLIGHT: [u8; 3] = [0x3c, 0x8c, 0xff];
const HIGHLIGHT_ALPHA: u32 = 110;

impl DrawUi {
    /// A pointer event (0 down, 1 move, 2 up) for the Select or Lasso tool.
    pub(super) fn select_pointer(
        self: &Rc<Self>,
        app: &Rc<App>,
        kind: i32,
        x: f64,
        y: f64,
        lasso: bool,
    ) {
        let dropped = {
            let l = &mut *self.local.borrow_mut();
            match kind {
                0 => l.select.down(x, y, lasso),
                1 => {
                    l.select.moved(x, y);
                    None
                }
                _ => {
                    let surface = &l.surface;
                    l.select.up(x, y, |polygon| surface.lasso_bounds(polygon));
                    None
                }
            }
        };
        if let Some(op) = dropped {
            self.emit(app, op);
        }
        self.render_selection();
    }

    /// Ctrl+C: remember the selection.
    pub(super) fn copy_selection(&self) {
        self.local.borrow_mut().select.copy();
        self.render_selection();
    }

    /// Ctrl+V: float a copy of the remembered selection (dropping an earlier copy).
    pub(super) fn paste_selection(self: &Rc<Self>, app: &Rc<App>) {
        if !self.can_draw() {
            return;
        }
        let mut l = self.local.borrow_mut();
        let masks = l.state.as_ref().is_some_and(|s| s.paste_mask_enabled);
        let dropped = l.select.paste(masks);
        drop(l);
        if let Some(op) = dropped {
            self.emit(app, op);
        }
        self.render_selection();
    }

    /// Enter: drop the floating copy where it is.
    pub(super) fn commit_selection(self: &Rc<Self>, app: &Rc<App>) {
        let dropped = self.local.borrow_mut().select.commit();
        if let Some(op) = dropped
            && self.can_draw()
        {
            self.emit(app, op);
        }
        self.render_selection();
    }

    /// Esc (and undo/redo/clear): forget the loop being drawn, else the floating copy, else
    /// the selection.
    pub(super) fn cancel_selection(&self) {
        self.local.borrow_mut().select.cancel();
        self.render_selection();
    }

    /// Mirror the select tools into `DrawState` (images only when their source changes).
    pub(super) fn render_selection(&self) {
        let ds = self.state();
        let l = &mut *self.local.borrow_mut();
        ds.set_lasso_path(lasso_commands(l.select.lasso_path()).into());
        let sel = l.select.selection.clone();
        ds.set_has_selection(sel.is_some());
        ds.set_sel_lasso(sel.as_ref().is_some_and(|s| s.is_lasso()));
        if let Some(s) = &sel {
            ds.set_sel_x(f32::from(s.rect.x));
            ds.set_sel_y(f32::from(s.rect.y));
            ds.set_sel_w(f32::from(s.rect.w));
            ds.set_sel_h(f32::from(s.rect.h));
        }
        match sel.filter(|s| s.is_lasso()) {
            Some(s) if l.sel_image_for.as_ref() != Some(&s) => {
                let r = s.rect;
                let (x, y, w, h) = (
                    usize::from(r.x),
                    usize::from(r.y),
                    usize::from(r.w),
                    usize::from(r.h),
                );
                let see = l.surface.see_through(x, y, w, h, &s.mask);
                ds.set_sel_image(image(&highlight(&see), w, h));
                l.sel_image_for = Some(s);
            }
            Some(_) => {}
            None => {
                if l.sel_image_for.take().is_some() {
                    ds.set_sel_image(Image::default());
                }
            }
        }

        ds.set_has_clipboard(l.select.clipboard.is_some());
        let floating = l.select.floating.clone();
        ds.set_floating(floating.is_some());
        let Some(f) = floating else {
            if l.float_image_for.take().is_some() {
                ds.set_float_image(Image::default());
            }
            return;
        };
        #[allow(clippy::cast_possible_truncation)] // Canvas coordinates.
        {
            ds.set_float_x(f.x as f32);
            ds.set_float_y(f.y as f32);
        }
        ds.set_float_w(f32::from(f.src.rect.w));
        ds.set_float_h(f32::from(f.src.rect.h));
        if l.float_image_for.as_ref() != Some(&f.src) {
            let r = f.src.rect;
            let (px, w, h) = l.surface.crop(
                usize::from(r.x),
                usize::from(r.y),
                usize::from(r.w),
                usize::from(r.h),
                &f.src.mask,
            );
            ds.set_float_image(image(&px, w, h));
            l.float_image_for = Some(f.src);
        }
    }
}

fn image(rgba: &[u8], w: usize, h: usize) -> Image {
    #[allow(clippy::cast_possible_truncation)] // At most 1200x900.
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba, w as u32, h as u32);
    Image::from_rgba8(buf)
}

/// Straight-alpha highlight of the pixels a lasso selection pastes (`see` from
/// `PasteMask::see_through`): the more of a pixel is pasted, the bluer it shows.
fn highlight(see: &[u8]) -> Vec<u8> {
    see.iter()
        .flat_map(|&k| {
            let a = (255 - u32::from(k)) * HIGHLIGHT_ALPHA / 255;
            #[allow(clippy::cast_possible_truncation)] // At most `HIGHLIGHT_ALPHA`.
            [HIGHLIGHT[0], HIGHLIGHT[1], HIGHLIGHT[2], a as u8]
        })
        .collect()
}

/// SVG path commands (1200x900 viewbox) for the lasso loop being drawn, closed back to its
/// start; empty when there is none.
fn lasso_commands(path: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (i, (x, y)) in path.iter().enumerate() {
        let _ = write!(out, "{} {x:.1} {y:.1} ", if i == 0 { 'M' } else { 'L' });
    }
    if path.len() > 1 {
        out.push('Z');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lasso_loop_closes_and_highlight_follows_the_mask() {
        assert_eq!(lasso_commands(&[]), "");
        assert_eq!(
            lasso_commands(&[(1.0, 2.0), (3.5, 4.3)]),
            "M 1.0 2.0 L 3.5 4.3 Z"
        );
        let px = highlight(&[255, 0, 128]);
        assert_eq!(px[3], 0);
        assert_eq!(px[7], 110);
        assert_eq!(px[11], 54);
    }
}
