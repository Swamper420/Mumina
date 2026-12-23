//! Undo and redo for the editor. A step keeps only the ground cells it changed, so sixty
//! strokes on a huge circuit cost kilobytes instead of sixty copies of the map.
use super::{Area, GRID_REACH, Repaint, extent};
use mumina_protocol::racing::*;
use std::collections::VecDeque;

const STEPS: usize = 60;
/// Flooding a whole huge circuit is about a megabyte, so only a run of those meets this.
const BYTES: usize = 24 << 20;
/// Unchanged cells worth keeping to save starting another span.
const GAP: usize = 8;

/// One edit, held as whatever the track must swap back in.
struct Step {
    /// Everything but the terrain.
    rest: Track,
    cells: Cells,
}

enum Cells {
    /// Start and length of each span, never crossing a row, and all their cells in order.
    Spans(Vec<(u32, u32)>, Vec<u8>),
    /// Another layout: nothing to compare.
    Whole(Vec<u8>),
}

#[derive(Default)]
pub(super) struct History {
    past: VecDeque<Step>,
    future: Vec<Step>,
}

impl History {
    pub(super) fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub(super) fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub(super) fn drop_future(&mut self) {
        self.future.clear();
    }

    /// Record the way back from `now` to `before`, unless nothing changed.
    pub(super) fn push(&mut self, before: Track, now: &Track) {
        if before == *now {
            return;
        }
        self.past.push_back(Step::back(before, now));
        while self.past.len() > STEPS || (self.past.len() > 1 && self.bytes() > BYTES) {
            self.past.pop_front();
        }
    }

    pub(super) fn bytes(&self) -> usize {
        self.past.iter().map(Step::bytes).sum()
    }

    pub(super) fn undo(&mut self, t: &mut Track) -> Repaint {
        let Some(mut step) = self.past.pop_back() else {
            return Repaint::None;
        };
        let damage = step.swap(t);
        self.future.push(step);
        damage
    }

    pub(super) fn redo(&mut self, t: &mut Track) -> Repaint {
        let Some(mut step) = self.future.pop() else {
            return Repaint::None;
        };
        let damage = step.swap(t);
        self.past.push_back(step);
        damage
    }
}

impl Step {
    fn back(mut before: Track, now: &Track) -> Self {
        let old = std::mem::take(&mut before.terrain);
        let cells = if before.layout == now.layout {
            spans(&old, &now.terrain, now.layout.columns())
        } else {
            Cells::Whole(old)
        };
        Self {
            rest: before,
            cells,
        }
    }

    fn bytes(&self) -> usize {
        let cells = match &self.cells {
            Cells::Spans(spans, old) => std::mem::size_of_val(spans.as_slice()) + old.len(),
            Cells::Whole(old) => old.len(),
        };
        cells
            + self.rest.hills.len()
            + std::mem::size_of_val(self.rest.objects.as_slice())
            + std::mem::size_of_val(self.rest.gates.as_slice())
    }

    /// Exchange the track with this step, which then leads the other way.
    fn swap(&mut self, t: &mut Track) -> Repaint {
        let damage = match &mut self.cells {
            Cells::Whole(old) => {
                std::mem::swap(old, &mut t.terrain);
                Repaint::Full
            }
            Cells::Spans(spans, old) => {
                let mut damage = Repaint::None;
                let (columns, m) = (t.layout.columns(), t.layout.pitch() as f32);
                let mut rest = old.as_mut_slice();
                for (start, len) in spans.iter().map(|&(s, n)| (s as usize, n as usize)) {
                    let (cells, after) = rest.split_at_mut(len);
                    rest = after;
                    t.terrain[start..start + len].swap_with_slice(cells);
                    let (i, j) = ((start % columns) as f32, (start / columns) as f32);
                    damage.add(
                        Area {
                            x0: i * m,
                            y0: j * m,
                            x1: (i + len as f32) * m,
                            y1: (j + 1.) * m,
                        }
                        .grow(super::ground::SHADE),
                    );
                }
                damage.join(moved(&self.rest, t))
            }
        };
        let terrain = std::mem::take(&mut t.terrain);
        std::mem::swap(&mut self.rest, t);
        t.terrain = terrain;
        damage
    }
}

fn spans(old: &[u8], now: &[u8], columns: usize) -> Cells {
    let mut spans = Vec::new();
    let mut cells = Vec::new();
    for (j, (a, b)) in old.chunks(columns).zip(now.chunks(columns)).enumerate() {
        if a == b {
            continue;
        }
        let mut open: Option<(usize, usize)> = None;
        let mut close = |(from, to): (usize, usize)| {
            spans.push(((j * columns + from) as u32, (to - from) as u32));
            cells.extend_from_slice(&a[from..to]);
        };
        for i in (0..a.len()).filter(|&i| a[i] != b[i]) {
            open = Some(match open {
                Some((from, to)) if i - to <= GAP => (from, i + 1),
                last => {
                    if let Some(span) = last {
                        close(span);
                    }
                    (i, i + 1)
                }
            });
        }
        if let Some(span) = open {
            close(span);
        }
    }
    Cells::Spans(spans, cells)
}

/// Where the hills, scenery or start line of two tracks with one layout differ.
fn moved(a: &Track, b: &Track) -> Repaint {
    let mut damage = super::ground::hill_damage(a.layout, &a.hills, &b.hills);
    let same = |(p, q): &(&Object, &Object)| p == q;
    let head = a.objects.iter().zip(&b.objects).take_while(same).count();
    let (p, q) = (&a.objects[head..], &b.objects[head..]);
    let tail = p.iter().rev().zip(q.iter().rev()).take_while(same).count();
    for o in p[..p.len() - tail].iter().chain(&q[..q.len() - tail]) {
        damage.add(Area::around(o.at.x as f32, o.at.y as f32, extent(o.kind)));
    }
    if (a.start, a.direction) != (b.start, b.direction) {
        for p in [a.start, b.start] {
            damage.add(Area::around(p.x as f32, p.y as f32, GRID_REACH));
        }
    }
    damage
}
