//! What the photo and the video editor share.

use slint::{ModelRc, VecModel};

use crate::KeyRow;

/// For the list of keyboard shortcuts.
pub fn key_rows(rows: &[(&str, &str)]) -> ModelRc<KeyRow> {
    let rows = rows.iter().map(|&(keys, what)| KeyRow {
        keys: keys.into(),
        what: what.into(),
    });
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

/// Choices with undo.
pub struct History<T> {
    first: T,
    now: T,
    undo: Vec<T>,
    redo: Vec<T>,
}

impl<T: Clone + PartialEq> History<T> {
    pub fn new(now: T) -> Self {
        Self {
            first: now.clone(),
            now,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// The choices as they are after a change. The same as before is no step.
    pub fn record(&mut self, now: T) {
        if now != self.now {
            self.undo.push(std::mem::replace(&mut self.now, now));
            self.redo.clear();
        }
    }

    pub fn undo(&mut self) -> Option<T> {
        let before = self.undo.pop()?;
        self.redo
            .push(std::mem::replace(&mut self.now, before.clone()));
        Some(before)
    }

    pub fn redo(&mut self) -> Option<T> {
        let after = self.redo.pop()?;
        self.undo
            .push(std::mem::replace(&mut self.now, after.clone()));
        Some(after)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Whether `now` is different from the beginning.
    pub fn is_changed_to(&self, now: &T) -> bool {
        *now != self.first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_taken_back_and_made_again() {
        let mut h = History::new(1);
        h.record(1);
        assert!(!h.can_undo() && !h.is_changed_to(&1));
        h.record(2);
        h.record(3);
        assert_eq!((h.undo(), h.undo(), h.undo()), (Some(2), Some(1), None));
        assert!(h.can_redo());
        assert_eq!(h.redo(), Some(2));
        h.record(5);
        assert!(!h.can_redo() && h.is_changed_to(&5));
        assert_eq!(h.undo(), Some(2));
    }
}
