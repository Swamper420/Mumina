//! What the store keeps decrypted in RAM, each cache within its own byte limit.
//!
//! Entries are only an extra copy: everything is on disk too, so a limit of 0 switches a cache off.

use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use bytes::Bytes;
use mumina_protocol::{CacheKind, CacheStats, MemorySettings};

/// Map entry, order entry and allocation overhead of one item, roughly.
const ENTRY_OVERHEAD: u64 = 160;
const MIB: u64 = 1024 * 1024;
/// A file larger than this part of its cache would push everything else out.
const LARGEST_FILE_SHARE: u64 = 4;

/// Least-recently-used cache limited by the bytes of its values.
pub(crate) struct ByteCache<K, V> {
    entries: Mutex<Entries<K, V>>,
    limit: AtomicU64,
    hits: AtomicU64,
    misses: AtomicU64,
}

struct Entries<K, V> {
    map: HashMap<K, (V, u64, u64)>,
    /// Keys by when they were last used.
    order: BTreeMap<u64, K>,
    clock: u64,
    used: u64,
}

impl<K: Hash + Eq + Clone, V: Clone> ByteCache<K, V> {
    fn new(limit: u64) -> Self {
        Self {
            entries: Mutex::new(Entries {
                map: HashMap::new(),
                order: BTreeMap::new(),
                clock: 0,
                used: 0,
            }),
            limit: AtomicU64::new(limit),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Entries<K, V>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn get<Q>(&self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let mut entries = self.lock();
        let entries = &mut *entries;
        entries.clock += 1;
        let Some((value, _, used_at)) = entries.map.get_mut(key) else {
            self.misses.fetch_add(1, Ordering::Relaxed);
            return None;
        };
        if let Some(key) = entries.order.remove(used_at) {
            entries.order.insert(entries.clock, key);
        }
        *used_at = entries.clock;
        self.hits.fetch_add(1, Ordering::Relaxed);
        Some(value.clone())
    }

    /// Keep `value`, which holds `bytes` bytes, unless it alone is over the limit.
    pub(crate) fn insert(&self, key: K, value: V, bytes: usize) {
        let limit = self.limit.load(Ordering::Relaxed);
        let size = bytes as u64 + ENTRY_OVERHEAD;
        let mut entries = self.lock();
        entries.remove(&key);
        if size > limit {
            return;
        }
        entries.shrink_to(limit - size);
        entries.clock += 1;
        let now = entries.clock;
        entries.order.insert(now, key.clone());
        entries.map.insert(key, (value, size, now));
        entries.used += size;
    }

    pub(crate) fn remove<Q>(&self, key: &Q)
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.lock().remove(key);
    }

    fn remove_where(&self, unwanted: impl Fn(&K) -> bool) {
        let mut entries = self.lock();
        let keys: Vec<K> = entries
            .map
            .keys()
            .filter(|k| unwanted(k))
            .cloned()
            .collect();
        for key in keys {
            entries.remove(&key);
        }
    }

    fn limit(&self) -> u64 {
        self.limit.load(Ordering::Relaxed)
    }

    fn set_limit(&self, limit: u64) {
        self.limit.store(limit, Ordering::Relaxed);
        let mut entries = self.lock();
        entries.shrink_to(limit);
        if entries.map.len() < entries.map.capacity() / 2 {
            entries.map.shrink_to_fit();
        }
    }

    fn stats(&self, kind: CacheKind) -> CacheStats {
        CacheStats {
            kind,
            used_bytes: self.lock().used,
            limit_bytes: self.limit(),
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
        }
    }
}

impl<K: Hash + Eq + Clone, V> Entries<K, V> {
    fn remove<Q>(&mut self, key: &Q)
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        if let Some((_, size, used_at)) = self.map.remove(key) {
            self.order.remove(&used_at);
            self.used -= size;
        }
    }

    fn shrink_to(&mut self, limit: u64) {
        while self.used > limit {
            let Some((_, key)) = self.order.pop_first() else {
                break;
            };
            if let Some((_, size, _)) = self.map.remove(&key) {
                self.used -= size;
            }
        }
    }
}

/// Where a piece of a stored file is: its blob and the number of its 64 KiB block.
type BlockKey = (std::sync::Arc<str>, u64);

pub(crate) struct Caches {
    /// Message texts by message ID, with the nonce they were encrypted with. An edit has another
    /// nonce, so an outdated text is never taken for the current one.
    pub(crate) messages: ByteCache<i64, ([u8; 24], std::sync::Arc<str>)>,
    pub(crate) blocks: ByteCache<BlockKey, Bytes>,
    /// `None`: this file has no thumbnail.
    pub(crate) thumbnails: ByteCache<String, Option<Bytes>>,
    database_limit: AtomicU64,
}

impl Caches {
    pub(crate) fn new(memory: &MemorySettings) -> Self {
        let [messages, files, thumbnails, database] =
            memory.limits_mb().map(|mb| u64::from(mb) * MIB);
        Self {
            messages: ByteCache::new(messages),
            blocks: ByteCache::new(files),
            thumbnails: ByteCache::new(thumbnails),
            database_limit: AtomicU64::new(database),
        }
    }

    /// Returns the new limit of SQLite's cache in KiB, which the caller applies.
    pub(crate) fn set_limits(&self, memory: &MemorySettings) -> i64 {
        let [messages, files, thumbnails, database] =
            memory.limits_mb().map(|mb| u64::from(mb) * MIB);
        self.messages.set_limit(messages);
        self.blocks.set_limit(files);
        self.thumbnails.set_limit(thumbnails);
        self.database_limit.store(database, Ordering::Relaxed);
        self.database_kib()
    }

    pub(crate) fn database_kib(&self) -> i64 {
        // SQLite needs a few pages in any case.
        i64::try_from(self.database_limit.load(Ordering::Relaxed) / 1024)
            .unwrap_or(i64::MAX)
            .max(2_000)
    }

    /// Whether the pieces of a file this large are worth keeping.
    pub(crate) fn takes_file(&self, byte_len: u64) -> bool {
        byte_len <= self.blocks.limit() / LARGEST_FILE_SHARE
    }

    /// Forget a deleted file.
    pub(crate) fn forget_blob(&self, blob_id: &str) {
        self.blocks.remove_where(|(blob, _)| &**blob == blob_id);
    }

    /// SQLite does not say how full its cache is, so its use is the most it can be.
    pub(crate) fn stats(&self, database_bytes: u64) -> Vec<CacheStats> {
        let database = self.database_limit.load(Ordering::Relaxed);
        vec![
            self.messages.stats(CacheKind::Messages),
            self.blocks.stats(CacheKind::Files),
            self.thumbnails.stats(CacheKind::Thumbnails),
            CacheStats {
                kind: CacheKind::Database,
                used_bytes: database_bytes.min(database),
                limit_bytes: database,
                hits: 0,
                misses: 0,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM_FOR_TWO: u64 = 2 * (100 + ENTRY_OVERHEAD);

    #[test]
    fn the_least_recently_used_entry_goes_first() {
        let cache = ByteCache::new(ROOM_FOR_TWO);
        cache.insert(1, 'a', 100);
        cache.insert(2, 'b', 100);
        assert_eq!(cache.get(&1), Some('a'));
        cache.insert(3, 'c', 100);
        assert_eq!(cache.get(&2), None, "used longest ago");
        assert_eq!((cache.get(&1), cache.get(&3)), (Some('a'), Some('c')));
        let stats = cache.stats(CacheKind::Files);
        assert_eq!((stats.hits, stats.misses), (3, 1));
        assert_eq!(stats.used_bytes, ROOM_FOR_TWO);
    }

    #[test]
    fn replacing_and_shrinking_keep_count() {
        let cache = ByteCache::new(ROOM_FOR_TWO);
        cache.insert(1, 'a', 100);
        cache.insert(1, 'b', 50);
        assert_eq!(
            cache.stats(CacheKind::Files).used_bytes,
            50 + ENTRY_OVERHEAD
        );
        cache.insert(2, 'c', 10_000);
        assert_eq!(cache.get(&2), None, "larger than the whole cache");
        assert_eq!(cache.get(&1), Some('b'), "and nothing went for it");
        cache.set_limit(0);
        assert_eq!(cache.stats(CacheKind::Files).used_bytes, 0);
        cache.insert(1, 'a', 0);
        assert_eq!(cache.get(&1), None, "switched off");
    }

    #[test]
    fn a_deleted_file_leaves_nothing_behind() {
        let caches = Caches::new(&MemorySettings::default());
        for (blob, block) in [("a", 0), ("a", 1), ("b", 0)] {
            let block = (std::sync::Arc::from(blob), block);
            caches.blocks.insert(block, Bytes::from_static(b"x"), 1);
        }
        caches.forget_blob("a");
        assert!(caches.blocks.get(&(std::sync::Arc::from("a"), 1)).is_none());
        assert!(caches.blocks.get(&(std::sync::Arc::from("b"), 0)).is_some());
    }
}
