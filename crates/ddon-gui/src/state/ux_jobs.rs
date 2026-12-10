//! Background content-search indexing, item thumbnail decoding, and error-jump helpers on [`State`].

use super::{Message, State};
use crate::content;
use crate::edit::{EditKey, EditPayload};
use crate::picture;
use crate::search::{ContentIndex, ContentIndexProgress, ContentIndexState};
use crate::ux::{CancelToken, text_nav};
use ddon_export::document::TextForm;
use std::sync::Arc;

impl State {
    pub(super) fn take_filtered(&mut self, result: Result<super::Laid, String>) {
        match result {
            Ok(laid) => {
                self.matching = laid.matching;
                self.rows = laid.rows;
                self.filter_error = None;
            }
            Err(why) => self.filter_error = Some(why),
        }
    }

    /// Reads the references of the dependency at `path` (child places from the root) on a
    /// worker. The root's come from the selected record's bytes; any other's from one read
    /// of its file.
    pub fn expand(&mut self, path: &[usize]) {
        let (Some(records), Some(root)) = (self.records.clone(), self.dependencies.as_ref()) else {
            return;
        };
        let Some(dependency) = content::at_path_ref(root, path) else {
            return;
        };
        if dependency.children.is_some() {
            return;
        }
        let key = dependency.node.key.clone();
        let selection = self.selection;
        let own = content::expand_own(self.selected.as_ref(), path, dependency);
        let path = path.to_vec();
        let layout = self.client_build().layout();
        let bytes = path
            .is_empty()
            .then(|| self.selected.as_ref().and_then(|s| s.bytes.clone().ok()))
            .flatten();
        self.run(move |sender| {
            let slice = bytes.as_deref().map(Vec::as_slice);
            let children = content::expand_node(&records, &key, slice, own.as_deref(), layout);
            let _ = sender.send(Message::Children(selection, path, children));
        });
    }
    /// Starts building the global content search index in the background if it has not been
    /// requested yet for the currently open client.
    pub fn ensure_content_index(&mut self) {
        if !matches!(self.content_index, ContentIndexState::Idle) {
            return;
        }
        self.rebuild_content_index();
    }

    /// Cancels any active content-index build and starts a fresh background scan.
    pub fn rebuild_content_index(&mut self) {
        let Some(records) = self.records.clone() else {
            return;
        };
        self.content_index_cancel.cancel();
        let cancel = CancelToken::new();
        self.content_index_cancel = cancel.clone();
        let progress = Arc::new(ContentIndexProgress::default());
        self.content_index = ContentIndexState::Building(Arc::clone(&progress));

        let tree = Arc::clone(&self.tree);
        let build = self.client_build;
        let translation = self.translating.translation().cloned();
        let catalogue = self.game.catalogue.clone();
        let generation = self.generation;

        self.run(move |sender| {
            let index = ContentIndex::build(
                &records,
                &tree,
                build,
                translation.as_ref(),
                catalogue.as_deref(),
                &cancel,
                Some(&progress),
            );
            if !cancel.is_cancelled() {
                let _ = sender.send(Message::ContentIndexed(generation, Arc::new(index)));
            }
        });
    }

    /// Requests off-UI-thread decoding of an item icon thumbnail (`icon_itemNNNNNN_ID.tex`).
    pub fn request_item_icon(&mut self, icon_no: u16) {
        if self.game.item_icons.contains_key(&icon_no)
            || self.game.item_icons_pending.contains(&icon_no)
        {
            return;
        }
        let Some(records) = self.records.clone() else {
            return;
        };
        self.game.item_icons_pending.insert(icon_no);
        let generation = self.generation;
        self.run(move |sender| {
            let primary = format!("ui/00_common/Item/icon_item{icon_no:06}_ID.tex");
            let bytes = records
                .file(&primary)
                .or_else(|| records.file("ui/00_common/icon_item_ID.tex"));
            let rgba = bytes
                .and_then(|raw| picture::texture_rgba(&raw).ok())
                .map(Arc::new);
            let _ = sender.send(Message::ItemIcon(generation, icon_no, rgba));
        });
    }

    /// Selects `key`, resolves the 0-based line corresponding to `pointer` or `message`, and
    /// stores it in `view_state.text_jump_line` so the Text pane scrolls to the offending line.
    pub fn jump_to_validation_error(
        &mut self,
        key: &EditKey,
        pointer: Option<&str>,
        message: &str,
    ) -> bool {
        let mut target_text = self
            .edits
            .draft
            .as_ref()
            .filter(|draft| &draft.key == key && draft.form == TextForm::Json)
            .map(|draft| draft.text.clone());
        if target_text.is_none()
            && let Some(edit) = self.edits.entries().get(key)
            && let EditPayload::Document { text, form, .. } = &edit.payload
            && *form == TextForm::Json
        {
            target_text = Some(text.clone());
        }

        let selected_same = self
            .selected
            .as_ref()
            .is_some_and(|sel| crate::edit::key_of_selected(sel) == *key);
        if !selected_same && !self.select_by_edit_key(key) {
            return false;
        }
        if target_text.is_none() {
            if self.text.is_none() {
                self.want_text();
                self.receive();
            }
            if let Some(Ok(text)) = &self.text {
                target_text = Some(text.clone());
            }
        }
        let line = target_text
            .as_deref()
            .and_then(|text| pointer.and_then(|ptr| text_nav::pointer_to_line(text, ptr)))
            .or_else(|| text_nav::extract_line_from_error(message));
        self.view_state.text_jump_line = line;
        true
    }
}
