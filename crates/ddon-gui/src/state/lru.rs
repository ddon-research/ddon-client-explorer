//! Fixed-capacity least-recently-used map backed by ordered `BTreeMap`s for bounded caches.

use std::collections::BTreeMap;

/// Default maximum entry count for bounded icon texture and decoded-RGBA caches.
pub const ICON_CACHE_CAP: usize = 512;

/// Bounded LRU map with deterministic `BTreeMap` storage and `O(log n)` touch/eviction.
pub struct BoundedLru<K, V> {
    entries: BTreeMap<K, (u64, V)>,
    order: BTreeMap<u64, K>,
    clock: u64,
    cap: usize,
}

impl<K: Ord + Copy, V> Default for BoundedLru<K, V> {
    fn default() -> Self {
        Self::new(ICON_CACHE_CAP)
    }
}

impl<K: Ord + Copy, V> BoundedLru<K, V> {
    /// Creates an empty LRU cache retaining at most `cap` entries.
    #[must_use]
    pub const fn new(cap: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            order: BTreeMap::new(),
            clock: 0,
            cap,
        }
    }

    /// Number of entries currently stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache stores no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `key` is present without updating recency.
    #[must_use]
    pub fn contains_key(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    /// Looks up `key` without updating recency.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|(_, v)| v)
    }

    /// Looks up `key` and promotes it to most-recently-used when present.
    pub fn get_lru(&mut self, key: &K) -> Option<&V> {
        let old_stamp = self.entries.get(key)?.0;
        let next_stamp = self.bump_clock();
        self.order.remove(&old_stamp);
        self.order.insert(next_stamp, *key);
        let entry = self.entries.get_mut(key)?;
        entry.0 = next_stamp;
        Some(&entry.1)
    }

    /// Inserts `key -> value`, promoting `key` to most-recently-used and evicting the oldest
    /// entries when length exceeds `cap`.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if self.cap == 0 {
            return None;
        }
        let next_stamp = self.bump_clock();
        let prev = self.entries.insert(key, (next_stamp, value));
        if let Some((old_stamp, _)) = &prev {
            self.order.remove(old_stamp);
        }
        self.order.insert(next_stamp, key);
        while self.entries.len() > self.cap {
            if let Some((_, evicted)) = self.order.pop_first() {
                self.entries.remove(&evicted);
            } else {
                break;
            }
        }
        prev.map(|(_, v)| v)
    }

    /// Removes all cached entries.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.clock = 0;
    }

    fn bump_clock(&mut self) -> u64 {
        self.clock = self.clock.wrapping_add(1);
        self.clock
    }
}
