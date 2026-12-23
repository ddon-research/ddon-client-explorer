//! GUI in-memory edit buffer, live read overlay, undo/redo stacks, validation, and safe
//! out-of-place or guarded direct-archive write planning.

mod stage_import;

use crate::client::BuildShown;
use crate::content::Selected;
use crate::state::{LOOSE, Message, Opener, State};
use ddon_client::catalog::{self, AnyResource};
use ddon_client::index::SourceName;
use ddon_export::document::TextForm;
pub use ddon_export::modding::archive::{
    BuiltArchivesBundle, ModFolderBundle, ReplaceArchivePlan, ReplaceConfirmation,
    ReplaceEntryPayload, ReplaceEntrySummary, ReplaceOutcome,
};
use ddon_export::modding::archive::{
    build_mod_folder_bundle, build_replace_confirmation, patch_buffered_archive,
};
pub use ddon_export::modding::buffer::{
    BufferedEdit, EditKey, EditPayload, EditStack, InterchangeMetadata,
};
use ddon_export::modding::diff::diff_document_bytes;
pub use ddon_export::modding::validate::EditValidation;
use ddon_export::modding::validate::{
    EntryValidationContext, extract_texture_pixels, sha256_hex, validate_edited_bytes,
    validate_edited_document,
};
use stage_import::error_validation;
pub(crate) use stage_import::first_validation_failure;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Builds an [`EditKey`] for the currently selected record.
#[must_use]
pub fn key_of_selected(selected: &Selected) -> EditKey {
    EditKey::new(
        selected.archive.clone(),
        selected.entry.slashed(),
        selected.entry.type_id,
    )
}

/// Asynchronous edit-buffer messages sent from the composition root into [`State`].
pub enum EditMessage {
    /// Outcome of saving a mod folder or building modded archives out of place.
    Io(Result<String, String>),
    /// Outcome of a confirmed direct-archive replacement.
    ReplaceCompleted {
        /// Archive path relative to `rom`.
        archive: String,
        /// Replacement outcome or error message.
        result: Result<ReplaceOutcome, String>,
    },
    /// Edited document or raw bytes picked by the user for `key`.
    ImportedFile {
        /// Target entry key.
        key: EditKey,
        /// Entry class name.
        class: &'static str,
        /// Picked file name.
        file_name: String,
        /// File bytes.
        bytes: Vec<u8>,
    },
    /// Validated stage-import summary ready for confirmation before staging.
    StageImportReady(crate::export_io::StageImportOutcome),
}

/// Active inline JSON/YAML draft being edited in the Text tab before applying to the buffer.
#[derive(Debug, Clone)]
pub struct DraftEdit {
    /// Key of the entry being edited.
    pub key: EditKey,
    /// Class name of the entry.
    pub class: &'static str,
    /// Editable document text.
    pub text: String,
    /// Document text form.
    pub form: TextForm,
    /// Most recent validation outcome for this draft.
    pub validation: Option<EditValidation>,
}

/// Result notice from a save, build, import, or direct-replace operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoNotice {
    /// `true` when the notice reports an error; `false` for success.
    pub is_error: bool,
    /// Human-readable message.
    pub message: String,
}

impl From<Result<String, String>> for IoNotice {
    fn from(result: Result<String, String>) -> Self {
        match result {
            Ok(message) => Self {
                is_error: false,
                message,
            },
            Err(message) => Self {
                is_error: true,
                message,
            },
        }
    }
}

/// Window edit-buffer state wrapping [`EditStack`] with inline draft, modal, and notice state.
#[derive(Debug, Default)]
pub struct EditBuffer {
    /// Pure in-memory edit stack and undo/redo history.
    pub stack: EditStack,
    /// Active inline JSON/YAML draft in the Text tab.
    pub draft: Option<DraftEdit>,
    /// Open confirmation modal for guarded `Replace in Archive…`.
    pub pending_replace: Option<ReplaceConfirmation>,
    /// Open confirmation modal for validated stage glTF/GLB imports.
    pub pending_stage_import: Option<crate::export_io::StageImportOutcome>,
    /// Dismissible status/error notice from the last save/build/replace/import action.
    pub last_io_notice: Option<IoNotice>,
    /// Currently inspected entry in the Changes tab.
    pub selected_change: Option<EditKey>,
    pub(crate) pending_reselect: Option<EditKey>,
    /// Queued live GPU material patches pushed from the Material Inspector.
    pub pending_material_patches: Vec<crate::handlers::material_edit::PendingMaterialPatch>,
}

impl EditBuffer {
    /// Staged entries ordered by `(archive, entry, type_id)`.
    #[must_use]
    pub const fn entries(&self) -> &BTreeMap<EditKey, BufferedEdit> {
        &self.stack.entries
    }

    /// Sorted distinct archive names (excluding loose files) with dirty staged edits.
    #[must_use]
    pub fn dirty_archives(&self) -> Vec<String> {
        self.stack.dirty_archives(Some(LOOSE))
    }

    /// Staged edits for `archive` that differ from the base archive bytes.
    fn dirty_for_archive(&self, archive: &str) -> Vec<&BufferedEdit> {
        self.stack
            .entries
            .values()
            .filter(|edit| edit.dirty && edit.key.archive == archive)
            .collect()
    }

    /// Clears all edits and history when switching clients.
    pub fn clear_all_untracked(&mut self) {
        self.stack.clear_untracked();
        self.draft = None;
        self.pending_replace = None;
        self.pending_stage_import = None;
        self.last_io_notice = None;
        self.selected_change = None;
        self.pending_reselect = None;
    }

    fn sync_selected_change(&mut self, preferred: Option<EditKey>) {
        if let Some(key) = preferred.filter(|k| self.stack.entries.contains_key(k)) {
            self.selected_change = Some(key);
            return;
        }
        if self
            .selected_change
            .as_ref()
            .is_none_or(|k| !self.stack.entries.contains_key(k))
        {
            self.selected_change = self.stack.entries.keys().next().cloned();
        }
    }
}

impl Opener {
    /// Reports the result of saving a mod folder or building modded archives.
    pub fn edit_io(&self, result: Result<String, String>) {
        let _ = self.sender.send(Message::Edit(EditMessage::Io(result)));
        (self.repaint)();
    }

    /// Reports the result of a confirmed direct-archive replacement.
    pub fn replace_completed(&self, archive: String, result: Result<ReplaceOutcome, String>) {
        let _ = self
            .sender
            .send(Message::Edit(EditMessage::ReplaceCompleted {
                archive,
                result,
            }));
        (self.repaint)();
    }

    /// Delivers bytes picked by the user to stage into the edit buffer for `key`.
    pub fn imported_edit(
        &self,
        key: EditKey,
        class: &'static str,
        file_name: String,
        bytes: Vec<u8>,
    ) {
        let msg = EditMessage::ImportedFile {
            key,
            class,
            file_name,
            bytes,
        };
        let _ = self.sender.send(Message::Edit(msg));
        (self.repaint)();
    }
}

impl State {
    /// Handles edit-related messages before the core state dispatcher.
    pub(crate) fn take_edit(&mut self, message: Message) -> Option<Message> {
        let Message::Edit(edit_msg) = message else {
            return Some(message);
        };
        match edit_msg {
            EditMessage::Io(result) => {
                self.edits.last_io_notice = Some(IoNotice::from(result));
            }
            EditMessage::ReplaceCompleted { archive, result } => {
                self.edits.last_io_notice = Some(IoNotice::from(
                    result
                        .map(|o| self.on_replace_completed(&archive, &o))
                        .map_err(|e| format!("Replace in {archive} failed: {e}")),
                ));
            }
            EditMessage::ImportedFile {
                key,
                class,
                file_name,
                bytes,
            } => self.apply_imported_file(&key, class, &file_name, bytes),
            EditMessage::StageImportReady(outcome) => self.on_stage_import_ready(outcome),
        }
        None
    }

    fn on_replace_completed(&mut self, archive: &str, outcome: &ReplaceOutcome) -> String {
        self.edits.stack.clear_archive(archive);
        if self
            .edits
            .draft
            .as_ref()
            .is_some_and(|d| d.key.archive == archive)
        {
            self.edits.draft = None;
        }
        if let Some(selected) = self.selected.as_ref().filter(|s| s.archive == archive) {
            self.edits.pending_reselect = Some(key_of_selected(selected));
            self.clear_selection();
        }
        self.edits.pending_replace = None;
        self.edits.sync_selected_change(None);
        let bak = if outcome.backup_written {
            " (backup .bak written)"
        } else {
            ""
        };
        self.rescan();
        format!(
            "Replaced {} entries in {}{bak}",
            outcome.entries_replaced, outcome.archive
        )
    }

    fn apply_imported_file(
        &mut self,
        key: &EditKey,
        class: &'static str,
        file_name: &str,
        bytes: Vec<u8>,
    ) {
        let ext = file_name.rsplit('.').next().unwrap_or_default();
        let result = if let Some(form) = TextForm::of_extension(ext) {
            if class == "rGUI" {
                self.try_stage_gui_document(key, file_name, &bytes)
            } else {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                self.stage_document_edit(key.clone(), class, &text, form)
                    .map(|()| format!("Staged document `{file_name}` for {}", key.entry))
                    .map_err(|v| format!("Refused `{file_name}`: {}", first_validation_failure(&v)))
            }
        } else {
            let meta = InterchangeMetadata {
                document_name: file_name.to_owned(),
                sidecar: None,
                notes: Vec::new(),
            };
            self.stage_raw_edit(key.clone(), class, bytes, Some(meta))
                .map(|()| format!("Staged raw bytes from `{file_name}` for {}", key.entry))
                .map_err(|e| format!("Refused `{file_name}`: {e}"))
        };
        self.edits.last_io_notice = Some(IoNotice::from(result));
    }

    /// Starts inline JSON editing for the currently selected entry.
    ///
    /// # Errors
    ///
    /// No record is selected, or its JSON text is not loaded yet.
    pub fn start_text_edit(&mut self) -> Result<(), String> {
        let selected = self
            .selected
            .as_ref()
            .ok_or_else(|| "no record selected".to_owned())?;
        let text = match &self.text {
            Some(Ok(text)) => text.clone(),
            Some(Err(why)) => return Err(format!("cannot edit refused text: {why}")),
            None => return Err("text is not loaded yet".to_owned()),
        };
        let key = key_of_selected(selected);
        let (draft_text, form) = match self.edits.stack.entries.get(&key) {
            Some(BufferedEdit {
                payload: EditPayload::Document { text, form, .. },
                ..
            }) => (text.clone(), *form),
            _ => (text, TextForm::Json),
        };
        self.edits.draft = Some(DraftEdit {
            key,
            class: selected.entry.class,
            text: draft_text,
            form,
            validation: None,
        });
        Ok(())
    }

    /// Cancels the active inline JSON draft without modifying the edit buffer.
    pub fn cancel_text_edit(&mut self) {
        self.edits.draft = None;
    }

    /// Validates the active inline draft without staging it yet.
    pub fn validate_draft(&mut self) -> Option<EditValidation> {
        let draft = self.edits.draft.clone()?;
        let base_bytes = self.resolve_base_bytes(&draft.key).ok()?;
        let (validation, _) = self.eval_entry(
            &draft.key,
            draft.class,
            &base_bytes,
            Some((&draft.text, draft.form)),
            &[],
        );
        if let Some(active) = &mut self.edits.draft {
            active.validation = Some(validation.clone());
        }
        Some(validation)
    }

    /// Validates and commits the active inline draft to the edit buffer, updating live views.
    ///
    /// # Errors
    ///
    /// Returns [`EditValidation`] when no draft is active or validation fails.
    pub fn apply_draft(&mut self) -> Result<(), EditValidation> {
        let Some(draft) = self.edits.draft.clone() else {
            return Err(error_validation("no active draft to apply".to_owned()));
        };
        self.stage_document_edit(draft.key, draft.class, &draft.text, draft.form)?;
        self.edits.draft = None;
        Ok(())
    }

    /// Validates and stages a JSON or YAML document edit for `key`, overlaying it live.
    ///
    /// # Errors
    ///
    /// Returns [`EditValidation`] when the document fails validation, class check, or base lookup.
    pub fn stage_document_edit(
        &mut self,
        key: EditKey,
        class: &'static str,
        text: &str,
        form: TextForm,
    ) -> Result<(), EditValidation> {
        let base_bytes = self.resolve_base_bytes(&key).map_err(error_validation)?;
        let (validation, compiled) =
            self.eval_entry(&key, class, &base_bytes, Some((text, form)), &[]);
        let Some(compiled_bytes) = compiled.filter(|_| validation.is_valid()) else {
            if let Some(draft) = &mut self.edits.draft
                && draft.key == key
            {
                draft.validation = Some(validation.clone());
            }
            return Err(validation);
        };
        let layout = self.client_build().layout();
        let px_name = format!(
            "{}.pixels",
            key.entry.rsplit('/').next().unwrap_or(&key.entry)
        );
        let pixels = extract_texture_pixels(class, &compiled_bytes, layout)
            .ok()
            .map(|px| (px_name, px));
        let bytes = Arc::new(compiled_bytes);
        let payload = EditPayload::Document {
            text: text.to_owned(),
            form,
            bytes,
            pixels,
        };
        self.finish_staging(key, class, base_bytes, payload, Some(validation));
        Ok(())
    }

    fn eval_entry(
        &self,
        key: &EditKey,
        class: &'static str,
        base_bytes: &[u8],
        doc: Option<(&str, TextForm)>,
        bytes: &[u8],
    ) -> (EditValidation, Option<Vec<u8>>) {
        let resolver = self.records.as_ref().map(crate::content::Records::resolver);
        let layout = self.client_build().layout();
        let ctx = EntryValidationContext {
            class,
            type_id: key.type_id,
            entry: &key.entry,
            base_bytes,
            layout,
        };
        match doc {
            Some((text, form)) => validate_edited_document(&ctx, text, form, resolver.as_ref()),
            None => (validate_edited_bytes(&ctx, bytes, resolver.as_ref()), None),
        }
    }

    /// Stages raw replacement bytes (with optional interchange metadata) for `key`.
    ///
    /// # Errors
    ///
    /// The base entry cannot be read from the open client.
    pub fn stage_raw_edit(
        &mut self,
        key: EditKey,
        class: &'static str,
        bytes: Vec<u8>,
        metadata: Option<InterchangeMetadata>,
    ) -> Result<(), String> {
        let base_bytes = self.resolve_base_bytes(&key)?;
        let payload = EditPayload::RawBytes {
            bytes: Arc::new(bytes),
            metadata,
        };
        self.finish_staging(key, class, base_bytes, payload, None);
        Ok(())
    }

    /// Compiles a parsed [`AnyResource`] and stages it into the edit buffer.
    ///
    /// # Errors
    ///
    /// The resource fails to serialize or the base entry cannot be read.
    pub fn stage_resource_edit(
        &mut self,
        key: EditKey,
        class: &'static str,
        resource: AnyResource,
    ) -> Result<(), String> {
        let base_bytes = self.resolve_base_bytes(&key)?;
        let ctx = ddon_client::core::ReadContext::new(self.client_build());
        let bytes = resource.write(ctx).map_err(|error| error.to_string())?;
        let payload = EditPayload::Resource {
            resource: Box::new(resource),
            bytes: Arc::new(bytes),
        };
        self.finish_staging(key, class, base_bytes, payload, None);
        Ok(())
    }

    fn finish_staging(
        &mut self,
        key: EditKey,
        class: &'static str,
        base_bytes: Arc<Vec<u8>>,
        payload: EditPayload,
        validation: Option<EditValidation>,
    ) {
        let layout = self.client_build().layout();
        let compiled = payload.bytes();
        let validation = validation
            .unwrap_or_else(|| self.eval_entry(&key, class, &base_bytes, None, &compiled).0);
        let field_diffs = catalog::by_class(class)
            .and_then(|info| diff_document_bytes(info, &base_bytes, &compiled, layout).ok())
            .unwrap_or_default();
        let dirty = compiled.as_slice() != base_bytes.as_slice();
        let base_sha256 = sha256_hex(&base_bytes);
        let edit = BufferedEdit {
            key: key.clone(),
            class,
            base_sha256,
            dirty,
            base_bytes,
            payload,
            validation,
            field_diffs,
        };
        self.edits.stack.apply_single(key.clone(), Some(edit));
        self.edits.sync_selected_change(Some(key.clone()));
        self.refresh_overlay_for(&[key]);
    }

    /// Re-runs validation, reference checks, and round-trip measurement on a staged entry.
    pub fn revalidate_entry(&mut self, key: &EditKey) -> Option<EditValidation> {
        let existing = self.edits.stack.entries.get(key)?.clone();
        let validation = match &existing.payload {
            EditPayload::Document { text, form, .. } => {
                self.eval_entry(
                    key,
                    existing.class,
                    &existing.base_bytes,
                    Some((text, *form)),
                    &[],
                )
                .0
            }
            EditPayload::Resource { bytes, .. } | EditPayload::RawBytes { bytes, .. } => {
                self.eval_entry(key, existing.class, &existing.base_bytes, None, bytes)
                    .0
            }
        };
        if let Some(entry) = self.edits.stack.entries.get_mut(key) {
            entry.validation = validation.clone();
        }
        Some(validation)
    }

    /// Undoes the most recent edit-buffer mutation, refreshing any selected entry live.
    pub fn undo_edit(&mut self) -> bool {
        let affected = self.edits.stack.undo();
        self.apply_history_change(affected)
    }

    /// Redoes the most recently undone edit-buffer mutation, refreshing any selected entry live.
    pub fn redo_edit(&mut self) -> bool {
        let affected = self.edits.stack.redo();
        self.apply_history_change(affected)
    }

    fn apply_history_change(&mut self, affected: Option<Vec<EditKey>>) -> bool {
        let Some(affected) = affected else {
            return false;
        };
        self.edits.draft = None;
        self.edits.sync_selected_change(None);
        self.refresh_overlay_for(&affected);
        true
    }

    /// Reverts one staged entry back to its original client bytes (undoable via `Ctrl+Z`).
    pub fn revert_entry(&mut self, key: &EditKey) -> bool {
        if !self.edits.stack.entries.contains_key(key) {
            return false;
        }
        self.edits.stack.apply_single(key.clone(), None);
        self.apply_history_change(Some(vec![key.clone()]))
    }

    /// Reverts every staged entry (undoable via `Ctrl+Z`).
    pub fn revert_all(&mut self) -> bool {
        let affected = self.edits.stack.revert_all();
        (!affected.is_empty()) && self.apply_history_change(Some(affected))
    }

    /// Reveals and selects the tree entry matching `key`.
    pub fn select_by_edit_key(&mut self, key: &EditKey) -> bool {
        let Some(index) = self.find_tree_entry(key) else {
            return false;
        };
        self.reveal(index);
        self.select(index);
        true
    }

    pub(crate) fn finish_rescan_reselect(&mut self, rescanned: bool) {
        if rescanned
            && let Some(key) = self.edits.pending_reselect.take()
            && let Some(index) = self.find_tree_entry(&key)
        {
            self.select_entry(index);
        }
    }

    /// Prepares an out-of-place mod folder bundle (`mod.json` + edited documents/sidecars)
    /// interoperable with `ddon-cli mod build` and `ddon-cli mod check`.
    ///
    /// # Errors
    ///
    /// No dirty archive edits exist, no client build is recorded, an edit has validation errors,
    /// or document export fails.
    pub fn prepare_save_mod(&self) -> Result<ModFolderBundle, Vec<String>> {
        let dirty: Vec<_> = self
            .edits
            .entries()
            .values()
            .filter(|e| e.dirty && e.key.archive != LOOSE)
            .collect();
        let ver = self.manifest_client_version().map_err(|e| vec![e])?;
        build_mod_folder_bundle(&ver, &dirty, self.client_build().layout(), Some(LOOSE))
            .map_err(|err| err.messages())
    }

    /// Atomically patches and verifies every modified archive in memory.
    ///
    /// # Errors
    ///
    /// No dirty archive edits exist, an archive cannot be read, or pre-flight verification fails.
    pub fn build_modded_archives(&self) -> Result<BuiltArchivesBundle, Vec<String>> {
        let Some(records) = &self.records else {
            return Err(vec!["no client open".to_owned()]);
        };
        let archives = self.edits.dirty_archives();
        if archives.is_empty() {
            return Err(vec!["no modified archive entries to build".to_owned()]);
        }
        let layout = self.client_build().layout();
        let mut built = BTreeMap::new();
        let mut errors = Vec::new();
        for archive in archives {
            let staged = self.edits.dirty_for_archive(&archive);
            let src = SourceName::Archive(archive.clone());
            let res = records
                .source
                .read(&src)
                .map_err(|e| vec![e.to_string()])
                .and_then(|bytes| {
                    patch_buffered_archive(&bytes, &staged, &records.cipher, layout)
                        .map_err(|err| err.messages())
                });
            match res {
                Ok(patched) => {
                    built.insert(archive, patched);
                }
                Err(found) => errors.extend(found.into_iter().map(|w| format!("{archive}: {w}"))),
            }
        }
        if errors.is_empty() {
            Ok(BuiltArchivesBundle { archives: built })
        } else {
            Err(errors)
        }
    }

    /// Runs atomic in-memory pre-flight verification for `archive` and opens the explicit
    /// confirmation modal (`edits.pending_replace`). Never writes to disk.
    ///
    /// # Errors
    ///
    /// No client `rom` path is available, or no dirty edits target `archive`.
    pub fn prepare_replace_in_archive(&mut self, archive: &str) -> Result<(), Vec<String>> {
        let Some(records) = &self.records else {
            return Err(vec!["no client open".to_owned()]);
        };
        let rom = self
            .client
            .as_ref()
            .and_then(|c| c.rom.as_deref())
            .ok_or_else(|| {
                vec!["direct archive replacement requires an opened client folder".to_owned()]
            })?
            .to_owned();
        let staged = self.edits.dirty_for_archive(archive);
        if staged.is_empty() {
            return Err(vec![format!("no dirty edits target `{archive}`")]);
        }
        let bytes = records
            .source
            .read(&SourceName::Archive(archive.to_owned()))
            .map_err(|e| e.to_string());
        let layout = self.client_build().layout();
        self.edits.pending_replace = Some(build_replace_confirmation(
            archive,
            &rom,
            &staged,
            bytes,
            &records.cipher,
            layout,
        ));
        Ok(())
    }

    /// Consumes the open confirmation modal and returns a verified [`ReplaceArchivePlan`].
    ///
    /// # Errors
    ///
    /// No confirmation modal is open, or pre-flight verification reported errors.
    pub fn confirm_replace_in_archive(&mut self) -> Result<ReplaceArchivePlan, String> {
        let Some(confirmation) = self.edits.pending_replace.as_ref() else {
            return Err("no archive replacement confirmation is open".to_owned());
        };
        if !confirmation.preflight_errors.is_empty() {
            return Err(confirmation.preflight_errors.join("; "));
        }
        self.edits
            .pending_replace
            .take()
            .ok_or_else(|| "no archive replacement confirmation is open".to_owned())?
            .into_plan()
            .map_err(|e| e.to_string())
    }

    /// Dismisses the direct-archive confirmation modal without writing anything.
    pub fn cancel_replace_in_archive(&mut self) {
        self.edits.pending_replace = None;
    }

    fn manifest_client_version(&self) -> Result<String, String> {
        if let Some(number) = self.client_build().number {
            return Ok(number.to_string());
        }
        match &self.build {
            BuildShown::Absent(name) if !name.trim().is_empty() => Ok(name.trim().to_owned()),
            _ => Err(
                "no client build is recorded (missing or malformed dlinfo/versionlist)".to_owned(),
            ),
        }
    }

    fn resolve_base_bytes(&self, key: &EditKey) -> Result<Arc<Vec<u8>>, String> {
        if let Some(existing) = self.edits.stack.entries.get(key) {
            return Ok(Arc::clone(&existing.base_bytes));
        }
        let records = self
            .records
            .as_ref()
            .ok_or_else(|| "no client open".to_owned())?;
        if let Some(index) = self.find_tree_entry(key)
            && let Some(entry) = self.tree.entry(index)
        {
            return records.read_held(&entry.held).map(Arc::new);
        }
        if let Some(selected) = &self.selected
            && key_of_selected(selected) == *key
        {
            return selected.bytes.clone();
        }
        Err(format!(
            "entry `{}` not found in `{}`",
            key.entry, key.archive
        ))
    }

    pub(crate) fn find_tree_entry(&self, key: &EditKey) -> Option<usize> {
        (0..self.tree.total_entries()).find(|&idx| {
            self.tree.entry(idx).is_some_and(|entry| {
                let archive = entry.archive.map_or_else(
                    || LOOSE.to_owned(),
                    |idx| self.tree.archives.get(idx).cloned().unwrap_or_default(),
                );
                archive == key.archive
                    && entry.slashed() == key.entry
                    && entry.type_id == key.type_id
            })
        })
    }

    fn refresh_overlay_for(&mut self, affected: &[EditKey]) {
        let Some(selected) = self.selected.as_ref() else {
            return;
        };
        let k = key_of_selected(selected);
        if !affected.contains(&k) {
            return;
        }
        let overlaid = self
            .edits
            .stack
            .overlay_bytes(&k.archive, &k.entry, k.type_id);
        let new_bytes = overlaid.map_or_else(|| self.resolve_base_bytes(&k), Ok);
        if let Some(selected) = self.selected.as_mut() {
            selected.bytes = new_bytes;
        }
        self.forget_text();
        self.picture = None;
        self.picture_asked = false;
        self.images = None;
        self.mesh = crate::ux::Asked::No;
        self.orbit = None;
        self.sounds = crate::ux::Asked::No;
        if let (Some(records), Some(sel)) = (self.records.as_ref(), self.selected.as_ref()) {
            let root = crate::content::key_of(&sel.entry);
            self.dependencies = Some(crate::content::Dependency::root(
                records,
                root,
                sel.own_archive(),
            ));
            self.expand(&[]);
        }
    }
}
