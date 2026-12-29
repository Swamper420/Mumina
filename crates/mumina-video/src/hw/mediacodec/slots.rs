//! Who gets the device's few codec sessions when several shares are on screen.

/// Decoders ranked by how large their picture is shown, so the focused share comes first.
#[derive(Debug, Default)]
pub struct Slots {
    entries: Vec<Entry>,
    next_id: u64,
}

#[derive(Debug)]
struct Entry {
    id: u64,
    /// Shown area in pixels.
    priority: u32,
    holds: bool,
}

impl Slots {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 0,
        }
    }

    pub fn join(&mut self, priority: u32) -> u64 {
        self.next_id += 1;
        self.entries.push(Entry {
            id: self.next_id,
            priority,
            holds: false,
        });
        self.next_id
    }

    pub fn leave(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
    }

    /// Sessions in use now.
    #[must_use]
    pub fn held(&self) -> usize {
        self.entries.iter().filter(|e| e.holds).count()
    }

    /// Whether decoder `id` belongs to the `limit` most visible ones. A decoder that holds a
    /// session wins a tie, so equal tiles don't take turns.
    pub fn entitled(&mut self, id: u64, priority: u32, limit: usize) -> bool {
        let key = |e: &Entry| (e.priority, e.holds, std::cmp::Reverse(e.id));
        let Some(me) = self.entries.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        me.priority = priority;
        let mine = key(me);
        self.entries.iter().filter(|e| key(e) > mine).count() < limit
    }

    /// Take a session. Fails while a decoder that has to give one up still holds it.
    pub fn take(&mut self, id: u64, priority: u32, limit: usize) -> bool {
        if !self.entitled(id, priority, limit) {
            return false;
        }
        let held = self.held();
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.holds |= held < limit;
                e.holds
            }
            None => false,
        }
    }

    pub fn release(&mut self, id: u64) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.holds = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focused_share_takes_the_session_once_it_is_free() {
        let mut slots = Slots::new();
        let a = slots.join(100);
        let b = slots.join(100);
        assert!(slots.take(a, 100, 1));
        assert!(
            !slots.take(b, 100, 1),
            "equal tiles don't push out a holder"
        );
        // The user focuses b.
        assert!(slots.entitled(b, 900, 1));
        assert!(!slots.take(b, 900, 1), "a has not let go yet");
        assert!(!slots.entitled(a, 100, 1));
        slots.release(a);
        assert!(slots.take(b, 900, 1));
        assert_eq!(slots.held(), 1);
        // Closing b gives the session back to a.
        slots.leave(b);
        assert!(slots.take(a, 100, 1));
    }
}
