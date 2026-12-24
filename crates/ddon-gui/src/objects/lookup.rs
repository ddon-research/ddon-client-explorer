//! Shared resource and message lookup helpers over an open client's [`Records`] and [`Tree`].

use super::domains::{entries_by_ext, find_by_suffix, read_gmd_keyed, read_gmd_messages};
use super::read_gmd;
use crate::content::Records;
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::enrich::AREA_STAGES;
use ddon_client::framed::AreaInfoStage;
use ddon_client::gui_message::GuiMessage;
use ddon_client::{BuildNumber, ClientBuild, Platform};
use std::collections::{BTreeMap, BTreeSet};

/// Borrowed view over an open client's [`Records`] and [`Tree`] for fallback resource lookups.
#[derive(Clone, Copy)]
pub(crate) struct ClientLookup<'a>(pub(crate) &'a Records, pub(crate) &'a Tree);

impl ClientLookup<'_> {
    /// Reads a typed resource by canonical archive `path`, falling back to the first tree entry
    /// with file extension `ext`.
    pub(crate) fn read_res_or_ext<T: Resource>(self, path: &str, ext: &str) -> Option<T> {
        let s2 = ddon_client::core::ReadContext::new(ClientBuild {
            platform: Platform::Pc,
            number: BuildNumber::new(2_030_004),
        });
        self.0
            .file(path)
            .and_then(|bytes| T::read(&bytes, s2).ok())
            .or_else(|| {
                entries_by_ext(self.1, ext).first().and_then(|(_, entry)| {
                    let bytes = self.0.read_held(&entry.held).ok()?;
                    T::read(&bytes, s2).ok()
                })
            })
    }

    /// Reads GMD message strings by canonical archive `path`, falling back to the first
    /// `rGUIMessage` tree entry ending with `suffix`.
    pub(crate) fn read_gmd_or_suffix(self, path: &str, suffix: &str) -> Vec<String> {
        self.0
            .file(path)
            .and_then(|bytes| read_gmd(&bytes))
            .or_else(|| {
                find_by_suffix(self.1, suffix, Some(GuiMessage::CLASS))
                    .and_then(|idx| self.1.entries.get(idx))
                    .and_then(|entry| read_gmd_messages(self.0, entry))
            })
            .unwrap_or_default()
    }

    /// Reads keyed GMD messages by canonical archive `path`, falling back to the first
    /// `rGUIMessage` tree entry ending with `suffix`.
    pub(crate) fn read_gmd_keyed_or_suffix(
        self,
        path: &str,
        suffix: &str,
    ) -> (Vec<String>, BTreeMap<String, String>) {
        self.0
            .file(path)
            .and_then(|bytes| read_gmd_keyed(&bytes))
            .or_else(|| {
                find_by_suffix(self.1, suffix, Some(GuiMessage::CLASS))
                    .and_then(|idx| self.1.entries.get(idx))
                    .and_then(|entry| self.0.read_held(&entry.held).ok())
                    .and_then(|bytes| read_gmd_keyed(&bytes))
            })
            .unwrap_or_default()
    }

    /// Maps each `area_id` in `rAreaInfoStage` (`area_info_stage.ars`) to its `stage_no` set.
    pub(crate) fn area_stage_map(self) -> BTreeMap<u32, BTreeSet<u32>> {
        let mut map: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        if let Some(AreaInfoStage::V2(body)) =
            self.read_res_or_ext::<AreaInfoStage>(AREA_STAGES, "ars")
        {
            for row in &body.area_info_stage.0 {
                map.entry(row.area_id).or_default().insert(row.stage_no);
            }
        }
        map
    }
}

/// Normalizes line breaks in `text` to single spaces, trims whitespace, and returns at most
/// `max_chars` Unicode scalar values (empty when blank).
pub(crate) fn clean_snippet(text: &str, max_chars: usize) -> String {
    let clean = text.replace("\r\n", " ").replace('\n', " ");
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed.chars().take(max_chars).collect()
}
