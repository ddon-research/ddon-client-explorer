//! Pure in-memory edit buffer with `(archive, entry, type_id)` keys, typed payloads, dirty
//! tracking, and undo/redo history stacks.

use super::diff::FieldChange;
use super::validate::EditValidation;
use crate::document::TextForm;
use ddon_client::catalog::AnyResource;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Identifies one entry in the in-memory edit buffer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditKey {
    /// Archive path relative to `rom` (for example `obj/m01.arc`), or a loose-folder sentinel.
    pub archive: String,
    /// Entry path with `/` separators and extension (for example `obj/m01/m01.mrl`).
    pub entry: String,
    /// Class DTI type id.
    pub type_id: u32,
}

impl EditKey {
    /// Constructs a key from archive name, `/`-separated entry name, and class type id.
    #[must_use]
    pub fn new(archive: impl Into<String>, entry: impl Into<String>, type_id: u32) -> Self {
        Self {
            archive: archive.into(),
            entry: entry.into().replace('\\', "/"),
            type_id,
        }
    }

    /// Returns `(archive, entry, type_id)` tuple form.
    #[must_use]
    pub fn as_tuple(&self) -> (&str, &str, u32) {
        (&self.archive, &self.entry, self.type_id)
    }
}

/// Optional interchange metadata attached to a raw-bytes edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterchangeMetadata {
    /// Relative document file name (for example `tri.glb` or `t.png`).
    pub document_name: String,
    /// Optional sidecar file name and bytes.
    pub sidecar: Option<(String, Vec<u8>)>,
    /// Notes reported by the importer.
    pub notes: Vec<String>,
}

/// What a buffered edit holds alongside its compiled resource bytes.
#[derive(Debug, Clone)]
pub enum EditPayload {
    /// A parsed schema resource compiled to bytes.
    Resource {
        /// Parsed resource value.
        resource: Box<AnyResource>,
        /// Compiled resource bytes.
        bytes: Arc<Vec<u8>>,
    },
    /// An edited JSON or YAML resource document and its compiled bytes.
    Document {
        /// Edited document text.
        text: String,
        /// Text serialization form.
        form: TextForm,
        /// Compiled resource bytes.
        bytes: Arc<Vec<u8>>,
        /// Optional texture pixel sidecar `(file_name, bytes)`.
        pixels: Option<(String, Vec<u8>)>,
    },
    /// Raw replacement bytes with optional interchange metadata.
    RawBytes {
        /// Replacement resource bytes.
        bytes: Arc<Vec<u8>>,
        /// Optional interchange source metadata.
        metadata: Option<InterchangeMetadata>,
    },
}

impl EditPayload {
    /// The compiled resource bytes carried by this payload.
    #[must_use]
    pub fn bytes(&self) -> Arc<Vec<u8>> {
        match self {
            Self::Resource { bytes, .. }
            | Self::Document { bytes, .. }
            | Self::RawBytes { bytes, .. } => Arc::clone(bytes),
        }
    }
}

/// One pending edit staged in memory.
#[derive(Debug, Clone)]
pub struct BufferedEdit {
    /// Target archive entry key.
    pub key: EditKey,
    /// Class name.
    pub class: &'static str,
    /// Lowercase hex SHA-256 of the base entry bytes in the client.
    pub base_sha256: String,
    /// Original client bytes before editing.
    pub base_bytes: Arc<Vec<u8>>,
    /// Edited payload and compiled bytes.
    pub payload: EditPayload,
    /// Whether the compiled bytes differ from `base_bytes`.
    pub dirty: bool,
    /// Latest validation, reference-check, and round-trip judgment.
    pub validation: EditValidation,
    /// Field-level JSON diff between base and edited documents.
    pub field_diffs: Vec<FieldChange>,
}

impl BufferedEdit {
    /// Compiled replacement bytes.
    #[must_use]
    pub fn edited_bytes(&self) -> Arc<Vec<u8>> {
        self.payload.bytes()
    }

    /// Signed byte size difference (`edited - base`).
    #[must_use]
    pub fn byte_delta(&self) -> i64 {
        let after = i64::try_from(self.payload.bytes().len()).unwrap_or(i64::MAX);
        let before = i64::try_from(self.base_bytes.len()).unwrap_or(i64::MAX);
        after.saturating_sub(before)
    }
}

#[derive(Debug, Clone)]
enum EditAction {
    Single {
        key: EditKey,
        before: Option<Box<BufferedEdit>>,
        after: Option<Box<BufferedEdit>>,
    },
    ClearAll {
        previous: BTreeMap<EditKey, BufferedEdit>,
    },
}

/// Pure in-memory staging buffer with deterministic ordering and undo/redo stacks.
#[derive(Debug, Default)]
pub struct EditStack {
    /// Staged edits ordered by `(archive, entry, type_id)`.
    pub entries: BTreeMap<EditKey, BufferedEdit>,
    undo_stack: Vec<EditAction>,
    redo_stack: Vec<EditAction>,
}

impl EditStack {
    /// Whether no edits are staged.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of staged entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Number of staged entries whose bytes differ from their base bytes.
    #[must_use]
    pub fn dirty_count(&self) -> usize {
        self.entries.values().filter(|edit| edit.dirty).count()
    }

    /// Whether `key` has a dirty staged edit.
    #[must_use]
    pub fn is_dirty(&self, key: &EditKey) -> bool {
        self.entries.get(key).is_some_and(|edit| edit.dirty)
    }

    /// Returns overlaid bytes for `(archive, entry, type_id)` when buffered.
    #[must_use]
    pub fn overlay_bytes(&self, archive: &str, entry: &str, type_id: u32) -> Option<Arc<Vec<u8>>> {
        let key = EditKey::new(archive, entry, type_id);
        self.entries.get(&key).map(BufferedEdit::edited_bytes)
    }

    /// Whether an undo step is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Whether a redo step is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Distinct archive names (excluding `exclude_archive`, if any) with dirty staged edits.
    #[must_use]
    pub fn dirty_archives(&self, exclude_archive: Option<&str>) -> Vec<String> {
        let archives: BTreeSet<String> = self
            .entries
            .values()
            .filter(|edit| {
                edit.dirty && exclude_archive.is_none_or(|skip| edit.key.archive != skip)
            })
            .map(|edit| edit.key.archive.clone())
            .collect();
        archives.into_iter().collect()
    }

    /// Stages or removes a single entry and records an undo step.
    pub fn apply_single(&mut self, key: EditKey, after: Option<BufferedEdit>) {
        let before = self.entries.get(&key).cloned().map(Box::new);
        match &after {
            Some(edit) => {
                self.entries.insert(key.clone(), edit.clone());
            }
            None => {
                self.entries.remove(&key);
            }
        }
        self.undo_stack.push(EditAction::Single {
            key,
            before,
            after: after.map(Box::new),
        });
        self.redo_stack.clear();
    }

    /// Clears all staged entries and records an undoable batch step, returning affected keys.
    pub fn revert_all(&mut self) -> Vec<EditKey> {
        if self.entries.is_empty() {
            return Vec::new();
        }
        let previous = std::mem::take(&mut self.entries);
        let affected: Vec<EditKey> = previous.keys().cloned().collect();
        self.undo_stack.push(EditAction::ClearAll { previous });
        self.redo_stack.clear();
        affected
    }

    /// Undoes the most recent edit mutation, returning the affected keys.
    pub fn undo(&mut self) -> Option<Vec<EditKey>> {
        let action = self.undo_stack.pop()?;
        let affected = apply_action(&mut self.entries, &action, true);
        self.redo_stack.push(action);
        Some(affected)
    }

    /// Redoes the most recently undone edit mutation, returning the affected keys.
    pub fn redo(&mut self) -> Option<Vec<EditKey>> {
        let action = self.redo_stack.pop()?;
        let affected = apply_action(&mut self.entries, &action, false);
        self.undo_stack.push(action);
        Some(affected)
    }

    /// Clears all entries and history without pushing an undo step.
    pub fn clear_untracked(&mut self) {
        self.entries.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Removes entries belonging to `archive` and resets history after an archive overwrite.
    pub fn clear_archive(&mut self, archive: &str) {
        self.entries.retain(|key, _| key.archive != archive);
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

fn apply_action(
    entries: &mut BTreeMap<EditKey, BufferedEdit>,
    action: &EditAction,
    revert: bool,
) -> Vec<EditKey> {
    match action {
        EditAction::Single { key, before, after } => {
            let target = if revert { before } else { after };
            match target {
                Some(edit) => {
                    entries.insert(key.clone(), (**edit).clone());
                }
                None => {
                    entries.remove(key);
                }
            }
            vec![key.clone()]
        }
        EditAction::ClearAll { previous } => {
            if revert {
                *entries = previous.clone();
            } else {
                entries.clear();
            }
            previous.keys().cloned().collect()
        }
    }
}
