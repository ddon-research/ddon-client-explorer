//! Bounded back/forward selection history over records and game objects.

use crate::objects::Kind;
use crate::state::{Flat, State, Viewing};

/// The most entries kept in a [`History`].
pub const MAX_HISTORY: usize = 128;

/// How an object in the Objects pane is being viewed when recorded in history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectViewMode {
    /// Standard object file/summary view.
    Object,
    /// 3D stage, NPC, enemy, or equipment preview (`Viewing::Stage`).
    Stage3d,
    /// 2D field map preview (`Flat::Map`).
    Map2d,
}

/// A destination recorded in back/forward navigation history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavTarget {
    /// A record in the resource tree by its entry index.
    File(usize),
    /// A game object in the Objects catalogue by kind, id, and view mode.
    Object {
        /// Object kind.
        kind: Kind,
        /// Object id string.
        id: String,
        /// Active preview mode (`Stage3d`, `Map2d`, or `Object`).
        view: ObjectViewMode,
    },
}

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

impl State {
    /// Selects the record `entry` and records it in navigation history: its bytes are read
    /// once, on a worker.
    pub fn select(&mut self, entry: usize) {
        if self.records.is_none() || self.tree.entry(entry).is_none() {
            return;
        }
        self.edits.pending_reselect = None;
        self.history.visit(NavTarget::File(entry));
        self.select_entry(entry);
    }

    /// Steps backward in selection history, restoring the previous record or object view.
    pub fn select_back(&mut self) {
        if let Some(target) = self.history.back().cloned() {
            self.navigate_to(target);
        }
    }

    /// Steps forward in selection history, restoring the next record or object view.
    pub fn select_forward(&mut self) {
        if let Some(target) = self.history.forward().cloned() {
            self.navigate_to(target);
        }
    }

    fn navigate_to(&mut self, target: NavTarget) {
        match target {
            NavTarget::File(entry) => {
                self.edits.pending_reselect = None;
                self.reveal(entry);
                self.select_entry(entry);
            }
            NavTarget::Object { kind, id, view } => {
                let same_chosen = self
                    .game
                    .chosen
                    .and_then(|at| self.game.catalogue.as_ref()?.objects.get(at))
                    .is_some_and(|obj| obj.kind == kind && obj.id == id);
                if same_chosen {
                    self.game.kind = Some(kind);
                    match view {
                        ObjectViewMode::Stage3d if self.game.stage.is_some() => {
                            self.clear_selection();
                            self.game.flat = Flat::File;
                            self.game.viewing = Viewing::Stage;
                            return;
                        }
                        ObjectViewMode::Map2d if self.game.map.is_some() => {
                            self.clear_selection();
                            self.game.viewing = Viewing::File;
                            self.game.flat = Flat::Map;
                            return;
                        }
                        ObjectViewMode::Object
                            if !matches!(
                                kind,
                                Kind::Audio | Kind::Gui | Kind::Effect | Kind::Scene
                            ) =>
                        {
                            self.clear_selection();
                            self.game.viewing = Viewing::File;
                            self.game.flat = Flat::File;
                            return;
                        }
                        _ => {}
                    }
                }
                let at = self.game.catalogue.as_ref().and_then(|cat| {
                    cat.objects
                        .iter()
                        .position(|obj| obj.kind == kind && obj.id == id)
                });
                if let Some(at) = at {
                    self.game.kind = Some(kind);
                    self.choose_internal(at);
                }
            }
        }
    }
}
