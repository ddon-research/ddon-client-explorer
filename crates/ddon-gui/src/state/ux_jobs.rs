//! Background content-search indexing, item thumbnail decoding, and error-jump helpers on [`State`].

use super::stage::{CameraControl, CombineState, StageView};
use super::{Message, PreviewKind, State, Viewing};
use crate::content::{self, Records};
use crate::edit::{EditKey, EditPayload};
use crate::model3d::Mesh;
use crate::objects::Files;
use crate::orbit::Orbit;
use crate::pick::Choices;
use crate::picture;
use crate::search::{ContentIndex, ContentIndexProgress, ContentIndexState};
use crate::stage_scene::{SectorFilter, Showing, StagePlan};
use crate::ux::{CancelToken, text_nav};
use ddon_client::dti::type_id_of_class;
use ddon_client::index::{ArchiveIndex, Held};
use ddon_export::document::TextForm;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock, Weak};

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

    /// Monotonic counter incremented each time a client is opened.
    pub(crate) const fn generation(&self) -> u64 {
        self.generation
    }

    /// Spawns a cancellable background closure that requests a repaint on completion.
    pub(crate) fn spawn_cancellable(
        &self,
        cancel: CancelToken,
        job: impl FnOnce() + Send + 'static,
    ) {
        let client_cancel = self.client_cancel.clone();
        let repaint = Arc::clone(&self.repaint);
        (self.spawn)(Box::new(move || {
            if client_cancel.is_cancelled() || cancel.is_cancelled() {
                return;
            }
            job();
            if !client_cancel.is_cancelled() && !cancel.is_cancelled() {
                repaint();
            }
        }));
    }

    /// Requests off-UI-thread decoding of an item icon thumbnail from `ii{icon_no:06}.arc`
    /// or `icon_item{icon_no:06}_ID.tex`.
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
            let bytes = item_icon_bytes(&records, icon_no);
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

    /// Installs a pre-built 3D preview (`Npc`, `Equipment`, etc.) into [`Game`](super::Game)
    /// and switches the 3D tab to show it.
    pub fn open_preview_stage(
        &mut self,
        kind: PreviewKind,
        plan: StagePlan,
        files: Files,
        mesh: Mesh,
    ) {
        let layouts = Choices::new(plan.layouts.clone());
        let orbit = Some(Orbit::fitting(mesh.framing()));
        self.game.preview_kind = kind;
        self.game.viewing = Viewing::Stage;
        self.game.stage_refused = None;
        self.game.files = Some(Ok(files));
        self.game.stage = Some(StageView {
            stage_id: self.game.choice.max(1),
            plan,
            showing: Showing::default(),
            layouts,
            sectors: Vec::new(),
            sector_choices: Choices::new(Vec::new()),
            sector_filter: SectorFilter::default(),
            lights: Vec::new(),
            auxiliary_count: 0,
            deferred_count: 0,
            auxiliary_lines: Vec::new(),
            deferred_lines: Vec::new(),
            mesh: Some(Ok(Arc::new(mesh))),
            instanced: None,
            stage_tree: None,
            layouts_loading: false,
            orbit,
            picked: None,
            asked: BTreeSet::new(),
            combine: CombineState::Clean,
            combining: false,
            last_combine: None,
            grounded: false,
            camera_control: CameraControl::Auto,
            show_zone_bounds: false,
            zone_overlay: None,
        });
    }
}

struct ItemIconLookup {
    index: Weak<ArchiveIndex>,
    by_icon_no: BTreeMap<u16, Held>,
}

fn item_icon_cache() -> &'static Mutex<Option<ItemIconLookup>> {
    static CACHE: OnceLock<Mutex<Option<ItemIconLookup>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn parse_icon_archive_no(path: &str) -> Option<u16> {
    let normalized = path.replace('\\', "/");
    let lower = normalized.trim_start_matches('/').to_ascii_lowercase();
    let rest = lower.strip_prefix("ui/00_common/item/ii")?;
    let digits = rest.strip_suffix(".arc")?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())?
}

fn parse_icon_loose_no(path: &str) -> Option<u16> {
    let normalized = path.replace('\\', "/");
    let lower = normalized.trim_start_matches('/').to_ascii_lowercase();
    let rest = lower.strip_prefix("ui/00_common/item/ii")?;
    let (digits, tail) = rest.split_once('/')?;
    let is_tex = std::path::Path::new(tail)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("tex"));
    if !is_tex || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn build_icon_lookup(index: &ArchiveIndex) -> BTreeMap<u16, Held> {
    let mut by_icon_no = BTreeMap::new();
    let arc_to_icon: BTreeMap<usize, u16> = index
        .archives()
        .into_iter()
        .enumerate()
        .filter_map(|(idx, arc)| parse_icon_archive_no(arc).map(|no| (idx, no)))
        .collect();
    if !arc_to_icon.is_empty() {
        let tex_type = type_id_of_class("rTexture");
        for holder in index.entries() {
            if tex_type.is_some_and(|t| holder.info.type_id != t) {
                continue;
            }
            if let Some(&no) = arc_to_icon.get(&holder.archive) {
                by_icon_no.entry(no).or_insert(Held::Record(*holder));
            }
        }
    }
    for loose in index.loose() {
        if let Some(no) = parse_icon_loose_no(loose) {
            by_icon_no
                .entry(no)
                .or_insert_with(|| Held::Loose(loose.clone()));
        }
    }
    by_icon_no
}

/// Resolves the raw `.tex` bytes of item icon `icon_no` from `icon_itemNNNNNN_ID.tex` or
/// `ui/00_common/Item/iiNNNNNN.arc`, returning `None` when absent.
pub(crate) fn item_icon_bytes(records: &Records, icon_no: u16) -> Option<Vec<u8>> {
    let primary = format!("ui/00_common/Item/icon_item{icon_no:06}_ID.tex");
    if let Some(raw) = records.file(&primary) {
        return Some(raw);
    }
    let held = {
        let weak = Arc::downgrade(&records.index);
        let mut guard = item_icon_cache().lock().ok()?;
        let reuse = guard
            .as_ref()
            .is_some_and(|cached| Weak::ptr_eq(&cached.index, &weak));
        if !reuse {
            *guard = Some(ItemIconLookup {
                index: weak,
                by_icon_no: build_icon_lookup(&records.index),
            });
        }
        guard.as_ref()?.by_icon_no.get(&icon_no).cloned()
    }?;
    records.read_held(&held).ok()
}
