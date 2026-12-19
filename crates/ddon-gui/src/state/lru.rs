//! Fixed-capacity least-recently-used map backed by `hashlink::LruCache` for bounded caches.

use hashlink::LruCache;
use std::hash::Hash;

/// Default maximum entry count for bounded icon texture and decoded-RGBA caches.
pub const ICON_CACHE_CAP: usize = 512;

/// Bounded LRU map with `O(1)` lookup, promotion, and eviction.
pub struct BoundedLru<K, V> {
    inner: LruCache<K, V>,
}

impl<K: Eq + Hash, V> Default for BoundedLru<K, V> {
    fn default() -> Self {
        Self::new(ICON_CACHE_CAP)
    }
}

impl<K: Eq + Hash, V> BoundedLru<K, V> {
    /// Creates an empty LRU cache retaining at most `cap` entries.
    #[must_use]
    pub fn new(cap: usize) -> Self {
        Self {
            inner: LruCache::new(cap),
        }
    }

    /// Number of entries currently stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Whether the cache stores no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Whether `key` is present without updating recency.
    #[must_use]
    pub fn contains_key(&self, key: &K) -> bool {
        self.inner.contains_key(key)
    }

    /// Looks up `key` without updating recency.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        self.inner.peek(key)
    }

    /// Looks up `key` and promotes it to most-recently-used when present.
    pub fn get_lru(&mut self, key: &K) -> Option<&V> {
        self.inner.get(key)
    }

    /// Inserts `key -> value`, promoting `key` to most-recently-used and evicting the oldest
    /// entries when length exceeds `cap`.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if self.inner.capacity() == 0 {
            return None;
        }
        self.inner.insert(key, value)
    }

    /// Removes all cached entries.
    pub fn clear(&mut self) {
        self.inner.clear();
    }
}
