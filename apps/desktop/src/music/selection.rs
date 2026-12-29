//! Picked rows of one Music window list: click picks one, Ctrl+click toggles, Shift+click picks
//! a range from the last plain or Ctrl click (pure, unit-tested).

use std::collections::HashSet;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Selection {
    /// List the rows belong to (only meaningful while something is picked).
    list: i32,
    picked: HashSet<i32>,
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
        self.list == list && self.picked.contains(&id)
    }

    pub fn clear(&mut self) {
        self.picked.clear();
        self.anchor = None;
    }

    /// Apply a click on row `id` of `list`; `rows` is the list as shown, in order.
    pub fn click(&mut self, list: i32, id: i32, ctrl: bool, shift: bool, rows: &[i32]) {
        if self.list != list {
            self.clear();
            self.list = list;
        }
        let place = |id: i32| rows.iter().position(|r| *r == id);
        let Some(at) = place(id) else {
            return;
        };
        if let (true, Some(from)) = (shift, self.anchor.and_then(place)) {
            if !ctrl {
                self.picked.clear();
            }
            self.picked.extend(&rows[from.min(at)..=from.max(at)]);
            return;
        }
        if ctrl {
            if !self.picked.remove(&id) {
                self.picked.insert(id);
            }
        } else {
            self.picked = HashSet::from([id]);
        }
        self.anchor = Some(id);
    }

    pub fn select_all(&mut self, list: i32, rows: &[i32]) {
        self.list = list;
        self.picked = rows.iter().copied().collect();
        self.anchor = rows.first().copied();
    }

    /// Drop picks of `list` whose row is gone.
    pub fn retain_shown(&mut self, list: i32, rows: impl Iterator<Item = i32>) {
        if self.list != list || self.picked.is_empty() {
            return;
        }
        self.picked = rows.filter(|id| self.picked.contains(id)).collect();
        if self.anchor.is_some_and(|a| !self.picked.contains(&a)) {
            self.anchor = None;
        }
    }

    /// The picked ids of `list` in the order `rows` shows them.
    #[must_use]
    pub fn ordered(&self, list: i32, rows: &[i32]) -> Vec<i32> {
        if self.list != list {
            return Vec::new();
        }
        rows.iter()
            .copied()
            .filter(|id| self.picked.contains(id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: i32) -> Vec<i32> {
        (0..n).map(|i| i * 10).collect()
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
        s.click(0, 50, false, false, &r);
        s.click(0, 0, true, false, &r);
        s.click(0, 20, true, true, &r);
        assert_eq!(s.ordered(0, &r), [0, 10, 20, 50]);
    }

    #[test]
    fn another_list_starts_over_and_rows_that_are_gone_drop_out() {
        let r = rows(3);
        let mut s = Selection::default();
        s.select_all(0, &r);
        assert_eq!(s.len(), 3);
        s.click(2, 10, true, false, &r);
        assert_eq!(s.list(), Some(2));
        assert_eq!(s.ordered(0, &r), Vec::<i32>::new());
        assert_eq!(s.ordered(2, &r), [10]);
        s.retain_shown(2, [0, 20].into_iter());
        assert_eq!((s.len(), s.list()), (0, None));
    }
}
