//! Bounded back/forward selection history.

/// The most entries kept in a [`History`].
pub const MAX_HISTORY: usize = 128;

/// A back/forward navigation stack over visited items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History<T> {
    entries: Vec<T>,
    cursor: Option<usize>,
    limit: usize,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self::with_limit(MAX_HISTORY)
    }
}

impl<T> History<T> {
    /// An empty history keeping at most `limit` items (at least one).
    pub fn with_limit(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            cursor: None,
            limit: limit.max(1),
        }
    }

    /// The currently selected item, if any.
    pub fn current(&self) -> Option<&T> {
        self.cursor.and_then(|at| self.entries.get(at))
    }

    /// Whether stepping backward is possible.
    pub fn can_back(&self) -> bool {
        self.cursor.is_some_and(|at| at > 0)
    }

    /// Whether stepping forward is possible.
    pub fn can_forward(&self) -> bool {
        self.cursor.is_some_and(|at| at + 1 < self.entries.len())
    }

    /// Steps one entry backward and returns it.
    pub fn back(&mut self) -> Option<&T> {
        let at = self.cursor?.checked_sub(1)?;
        self.cursor = Some(at);
        self.entries.get(at)
    }

    /// Steps one entry forward and returns it.
    pub fn forward(&mut self) -> Option<&T> {
        let next = self.cursor?.checked_add(1)?;
        if next >= self.entries.len() {
            return None;
        }
        self.cursor = Some(next);
        self.entries.get(next)
    }

    /// Removes every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = None;
    }

    /// How many entries are stored.
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no entry is stored.
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<T: PartialEq> History<T> {
    /// Records `item` as the current entry, dropping any forward entries past the cursor.
    /// Visiting the already-current item is a no-op.
    pub fn visit(&mut self, item: T) {
        if self.current() == Some(&item) {
            return;
        }
        if let Some(at) = self.cursor {
            self.entries.truncate(at + 1);
        }
        self.entries.push(item);
        if self.entries.len() > self.limit {
            let excess = self.entries.len() - self.limit;
            self.entries.drain(..excess);
        }
        self.cursor = Some(self.entries.len().saturating_sub(1));
    }
}
