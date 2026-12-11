//! Picked rows of one Music window list: click picks one, Ctrl+click toggles, Shift+click picks
//! a range from the last plain or Ctrl click (pure, unit-tested).

/// A row as the selection knows it: its id in the list, and the song key that guards against
/// ids that now point at another song (queue indices shift when the queue changes).
pub type RowRef = (i32, String);

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Selection {
    /// List the rows belong to (`-1` when nothing is picked).
    list: i32,
    picked: Vec<RowRef>,
    anchor: Option<i32>,
}

impl Selection {
    #[must_use]
    pub fn len(&self) -> usize {
        self.picked.len()
    }

    #[must_use]
    pub fn list(&self) -> Option<i32> {
        (!self.picked.is_empty()).then_some(self.list)
    }

    #[must_use]
    pub fn contains(&self, list: i32, id: i32) -> bool {
        self.list == list && self.picked.iter().any(|(p, _)| *p == id)
    }

    pub fn clear(&mut self) {
        self.picked.clear();
        self.anchor = None;
    }

    /// Apply a click on row `id` of `list`; `rows` is the list as shown, in order.
    pub fn click(&mut self, list: i32, id: i32, ctrl: bool, shift: bool, rows: &[RowRef]) {
        if self.list != list {
            self.clear();
            self.list = list;
        }
        let Some(key) = rows.iter().find(|(r, _)| *r == id).map(|(_, k)| k.clone()) else {
            return;
        };
        let anchor_at = self
            .anchor
            .and_then(|a| rows.iter().position(|(r, _)| *r == a));
        let at = rows.iter().position(|(r, _)| *r == id);
        if let (true, Some(from), Some(to)) = (shift, anchor_at, at) {
            let range = &rows[from.min(to)..=from.max(to)];
            if !ctrl {
                self.picked.clear();
            }
            for row in range {
                if !self.picked.contains(row) {
                    self.picked.push(row.clone());
                }
            }
            return;
        }
        if ctrl {
            if let Some(i) = self.picked.iter().position(|(p, _)| *p == id) {
                self.picked.remove(i);
            } else {
                self.picked.push((id, key));
            }
        } else {
            self.picked = vec![(id, key)];
        }
        self.anchor = Some(id);
    }

    pub fn select_all(&mut self, list: i32, rows: &[RowRef]) {
        self.list = list;
        self.picked = rows.to_vec();
        self.anchor = rows.first().map(|(id, _)| *id);
    }

    /// Drop picks of `list` whose row is gone or now holds another song.
    pub fn retain_shown(&mut self, list: i32, rows: &[RowRef]) {
        if self.list != list {
            return;
        }
        self.picked.retain(|p| rows.contains(p));
        if self
            .anchor
            .is_some_and(|a| !self.picked.iter().any(|(p, _)| *p == a))
        {
            self.anchor = None;
        }
    }

    /// The picked ids of `list` in the order `rows` shows them.
    #[must_use]
    pub fn ordered(&self, list: i32, rows: &[RowRef]) -> Vec<i32> {
        if self.list != list {
            return Vec::new();
        }
        rows.iter()
            .filter(|r| self.picked.contains(r))
            .map(|(id, _)| *id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: i32) -> Vec<RowRef> {
        (0..n).map(|i| (i * 10, format!("k{i}"))).collect()
    }

    #[test]
    fn click_picks_one_and_ctrl_click_toggles() {
        let r = rows(5);
        let mut s = Selection::default();
        s.click(1, 10, false, false, &r);
        assert_eq!(s.ordered(1, &r), [10]);
        s.click(1, 30, true, false, &r);
        s.click(1, 0, true, false, &r);
        assert_eq!(s.ordered(1, &r), [0, 10, 30], "list order, not click order");
        s.click(1, 10, true, false, &r);
        assert_eq!(s.ordered(1, &r), [0, 30]);
        s.click(1, 20, false, false, &r);
        assert_eq!(s.ordered(1, &r), [20]);
        assert!(s.contains(1, 20) && !s.contains(2, 20));
    }

    #[test]
    fn shift_click_picks_a_range_from_the_anchor() {
        let r = rows(6);
        let mut s = Selection::default();
        s.click(0, 40, false, false, &r);
        s.click(0, 10, false, true, &r);
        assert_eq!(s.ordered(0, &r), [10, 20, 30, 40]);
        // Ctrl+Shift adds a range to what is picked.
        s.click(0, 0, true, false, &r);
        s.click(0, 50, false, false, &r);
        s.click(0, 0, true, false, &r);
        s.click(0, 20, true, true, &r);
        assert_eq!(s.ordered(0, &r), [0, 10, 20, 50]);
    }

    #[test]
    fn another_list_starts_over_and_stale_rows_drop_out() {
        let r = rows(3);
        let mut s = Selection::default();
        s.select_all(0, &r);
        assert_eq!(s.len(), 3);
        s.click(2, 10, true, false, &r);
        assert_eq!(s.list(), Some(2));
        assert_eq!(s.ordered(0, &r), Vec::<i32>::new());
        assert_eq!(s.ordered(2, &r), [10]);
        // Row 10 now holds another song (a queue index that shifted).
        let shifted = vec![(0, "k0".to_string()), (10, "k2".to_string())];
        s.retain_shown(2, &shifted);
        assert_eq!(s.len(), 0);
        assert_eq!(s.list(), None);
    }
}
