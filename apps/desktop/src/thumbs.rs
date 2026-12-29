//! Bounded thumbnail cache and download queue for virtualized media lists.

use std::collections::{HashMap, HashSet, VecDeque};

/// Decoded thumbnails kept in memory.
const MAX_READY: usize = 400;
/// Downloads in flight at once.
const MAX_IN_FLIGHT: usize = 3;
/// Queued requests (older ones are dropped: their tiles have scrolled away).
const MAX_QUEUED: usize = 64;

#[derive(Default)]
pub struct Thumbs {
    ready: HashMap<String, slint::Image>,
    order: VecDeque<String>,
    decoded_bytes: u64,
    failed: HashSet<String>,
    queued: VecDeque<String>,
    in_flight: HashSet<String>,
}

impl Thumbs {
    #[must_use]
    pub fn get(&self, id: &str) -> Option<slint::Image> {
        self.ready.get(id).cloned()
    }

    /// Queue `id` unless it is ready, failed, queued or downloading. Newest requests go first.
    pub fn want(&mut self, id: &str) {
        if self.ready.contains_key(id) || self.failed.contains(id) || self.in_flight.contains(id) {
            return;
        }
        if let Some(pos) = self.queued.iter().position(|q| q == id) {
            self.queued.remove(pos);
        }
        self.queued.push_front(id.to_string());
        self.queued.truncate(MAX_QUEUED);
    }

    pub fn retain_requests(&mut self, visible: &HashSet<&str>) {
        self.queued.retain(|id| visible.contains(id.as_str()));
        self.in_flight.retain(|id| visible.contains(id.as_str()));
    }

    pub fn retry(&mut self) {
        self.failed.clear();
    }

    /// The next download to start, if a slot is free.
    pub fn next(&mut self) -> Option<String> {
        if self.in_flight.len() >= MAX_IN_FLIGHT {
            return None;
        }
        let id = self.queued.pop_front()?;
        self.in_flight.insert(id.clone());
        Some(id)
    }

    pub fn cancel(&mut self, id: &str) {
        self.in_flight.remove(id);
    }

    pub fn failed(&self, id: &str) -> bool {
        self.failed.contains(id)
    }

    pub fn done(&mut self, id: &str, image: Option<slint::Image>) {
        self.finish(id, image, u64::MAX);
    }

    /// Return evicted IDs so callers can also release images held by their row model.
    pub fn finish(&mut self, id: &str, image: Option<slint::Image>, budget: u64) -> Vec<String> {
        self.in_flight.remove(id);
        let mut evicted = Vec::new();
        if let Some(image) = image {
            self.decoded_bytes += bytes(&image);
            if let Some(prev) = self.ready.insert(id.to_string(), image) {
                self.decoded_bytes -= bytes(&prev);
                self.order.retain(|key| key != id);
            }
            self.order.push_back(id.to_string());
            while self.order.len() > MAX_READY || self.decoded_bytes > budget {
                let Some(old) = self.order.pop_front() else {
                    break;
                };
                if let Some(prev) = self.ready.remove(&old) {
                    self.decoded_bytes -= bytes(&prev);
                    evicted.push(old);
                }
            }
        } else {
            if self.failed.len() >= MAX_READY {
                self.failed.clear();
            }
            self.failed.insert(id.to_string());
        }
        evicted
    }
}

fn bytes(image: &slint::Image) -> u64 {
    let size = image.size();
    u64::from(size.width) * u64::from(size.height) * 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_limits_and_failures() {
        let mut t = Thumbs::default();
        for i in 0..5 {
            t.want(&format!("f{i}"));
        }
        // Newest first, at most three at once.
        assert_eq!(t.next().as_deref(), Some("f4"));
        assert_eq!(t.next().as_deref(), Some("f3"));
        assert_eq!(t.next().as_deref(), Some("f2"));
        assert_eq!(t.next(), None);
        // In-flight and failed ids are not queued again.
        t.want("f4");
        t.done("f4", None);
        t.want("f4");
        assert_eq!(t.next().as_deref(), Some("f1"));
        t.done("f3", Some(slint::Image::default()));
        assert!(t.get("f3").is_some());
        t.want("f3");
        assert_eq!(t.next().as_deref(), Some("f0"));
        assert_eq!(t.next(), None);
    }

    #[test]
    fn evictions_account_for_decoded_rgba_and_return_row_keys() {
        let mut thumbs = Thumbs::default();
        let image = slint::Image::from_rgba8(slint::SharedPixelBuffer::new(4, 4));
        for key in ["a", "b"] {
            assert!(thumbs.finish(key, Some(image.clone()), 128).is_empty());
        }
        assert_eq!(thumbs.finish("c", Some(image), 128), ["a"]);
        assert_eq!(thumbs.decoded_bytes, 128);
        assert!(thumbs.get("a").is_none());
        assert!(thumbs.get("b").is_some());
        assert!(thumbs.get("c").is_some());
    }

    #[test]
    fn the_queue_is_bounded() {
        let mut t = Thumbs::default();
        for i in 0..(MAX_QUEUED + 10) {
            t.want(&format!("f{i}"));
        }
        assert_eq!(t.queued.len(), MAX_QUEUED);
    }
}
