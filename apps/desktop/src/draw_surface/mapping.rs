use mumina_protocol::PasteTransform;
/// Pixel-exact nearest-neighbour inverse transform for both preview and replay.
pub(super) struct Mapping {
    pub width: usize,
    pub height: usize,
    w: usize,
    h: usize,
    t: PasteTransform,
}
impl Mapping {
    pub fn new(w: usize, h: usize, t: PasteTransform) -> Self {
        let (width, height) = t.size(
            w.try_into().expect("canvas width"),
            h.try_into().expect("canvas height"),
        );
        Self {
            w,
            h,
            t,
            width: width.into(),
            height: height.into(),
        }
    }
    pub fn source(&self, x: usize, y: usize) -> usize {
        let (rw, rh) = if self.t.quarter_turns % 2 == 1 {
            (self.h, self.w)
        } else {
            (self.w, self.h)
        };
        let x = if self.t.flip { self.width - 1 - x } else { x };
        let x = x * rw / self.width;
        let y = y * rh / self.height;
        let (x, y) = match self.t.quarter_turns % 4 {
            1 => (y, self.h - 1 - x),
            2 => (self.w - 1 - x, self.h - 1 - y),
            3 => (self.w - 1 - y, x),
            _ => (x, y),
        };
        y * self.w + x
    }
}
#[test]
fn clockwise_and_reflected() {
    let mut m = Mapping::new(
        3,
        2,
        PasteTransform {
            quarter_turns: 1,
            ..Default::default()
        },
    );
    assert_eq!((m.width, m.height), (2, 3));
    assert_eq!(m.source(0, 0), 3);
    assert_eq!(m.source(1, 2), 2);
    m.t.flip = true;
    assert_eq!(m.source(0, 0), 0);
}
