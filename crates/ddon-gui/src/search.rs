//! Background content search index over `.gmd`, `.mss`/`.msg`, `.qtd`/`.qtx` strings
//! and enriched client names.

use crate::content::Records;
use crate::objects::Catalogue;
use crate::tree::{Entry, Tree};
use crate::ux::CancelToken;
use ddon_client::core::Resource;
use ddon_client::enrich::Translation;
use ddon_client::gui_message::GuiMessage;
use ddon_client::index::ClientBuild;
use ddon_client::msg_set::MsgSet;
use ddon_client::names;
use ddon_client::quest_text::QuestText;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One searchable string entry in [`ContentIndex`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentHit {
    /// Entry index in [`Tree::entries`] (or [`Tree::entry`]).
    pub entry_index: usize,
    /// Slashed archive-relative entry path (`ui/00_message/common/stage_list.gmd`).
    pub entry_path: String,
    /// Resource class name.
    pub class: &'static str,
    /// Message key, row index, or enriched identifier.
    pub key_or_index: String,
    /// Full searchable text for this entry.
    pub text: String,
    /// Target row index when opening the entry in the Table pane.
    pub row_index: Option<usize>,
}

/// One matching result returned by [`ContentIndex::search`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentSearchResult {
    /// Entry index in [`Tree`].
    pub entry_index: usize,
    /// Slashed entry path.
    pub entry_path: String,
    /// Resource class name.
    pub class: &'static str,
    /// Key or index label.
    pub key_or_index: String,
    /// Matched text snippet (single-line, trimmed around the match).
    pub snippet: String,
    /// Target table row index, when applicable.
    pub row_index: Option<usize>,
}

/// Thread-safe progress counters updated while building a [`ContentIndex`].
#[derive(Debug, Default)]
pub struct ContentIndexProgress {
    /// Files scanned so far.
    pub done: AtomicUsize,
    /// Total candidate files to scan.
    pub total: AtomicUsize,
}

/// Searchable in-memory index of client strings and enriched names.
#[derive(Debug, Clone, Default)]
pub struct ContentIndex {
    hits: Vec<ContentHit>,
    /// Number of files scanned while building this index.
    pub scanned_files: usize,
    /// Number of indexed string records.
    pub indexed_strings: usize,
}

impl ContentIndex {
    /// Builds a [`ContentIndex`] by scanning `.gmd`, `.mss`/`.msg`, `.qtd`/`.qtx` entries and
    /// enriched names. Cooperatively aborts when `cancel` is triggered.
    pub fn build(
        records: &Records,
        tree: &Tree,
        build: ClientBuild,
        translation: Option<&Translation>,
        catalogue: Option<&Catalogue>,
        cancel: &CancelToken,
        progress: Option<&ContentIndexProgress>,
    ) -> Self {
        let layout = build.layout();
        let candidates: Vec<(usize, &Entry)> = tree
            .entries
            .iter()
            .enumerate()
            .chain(
                tree.other_entries
                    .iter()
                    .enumerate()
                    .map(|(i, e)| (tree.entries.len() + i, e)),
            )
            .filter(|(_, entry)| is_searchable_entry(entry))
            .collect();

        if let Some(p) = progress {
            p.total.store(candidates.len(), Ordering::Release);
            p.done.store(0, Ordering::Release);
        }

        let mut hits = Vec::new();
        let mut scanned_files = 0usize;
        let mut gmd_key_rows: BTreeMap<usize, BTreeMap<String, usize>> = BTreeMap::new();

        for (step, (entry_index, entry)) in candidates.into_iter().enumerate() {
            if cancel.is_cancelled() {
                break;
            }
            if let Ok(bytes) = records.read_held(&entry.held) {
                scanned_files += 1;
                scan_entry(
                    entry_index,
                    entry,
                    &bytes,
                    layout,
                    translation,
                    &mut hits,
                    &mut gmd_key_rows,
                );
            }
            if let Some(p) = progress {
                p.done.store(step + 1, Ordering::Release);
            }
        }

        if !cancel.is_cancelled() {
            append_enriched_names(records, tree, catalogue, &gmd_key_rows, &mut hits);
        }

        let indexed_strings = hits.len();
        Self {
            hits,
            scanned_files,
            indexed_strings,
        }
    }

    /// Searches indexed strings for `query` (case-insensitive multi-term substring match),
    /// returning at most `limit` ranked results.
    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<ContentSearchResult> {
        use crate::ux::text_nav::{SubstrFinder, SubstrScratch};

        struct RankedHit<'a> {
            not_prefix: bool,
            text_len: usize,
            entry_path: &'a str,
            row_index: Option<usize>,
            result: ContentSearchResult,
        }

        let terms: Vec<&str> = query.split_whitespace().collect();
        if terms.is_empty() || limit == 0 {
            return Vec::new();
        }
        let finders: Vec<SubstrFinder> = terms.iter().map(|term| SubstrFinder::new(term)).collect();
        let first_term = terms.first().copied().unwrap_or("");
        let first_finder = finders.first().and_then(SubstrFinder::ascii_finder);
        let mut scratch = SubstrScratch::default();
        let mut matched: Vec<RankedHit<'_>> = Vec::new();
        for hit in &self.hits {
            let matches_all = finders.iter().all(|finder| {
                finder.is_match(&hit.text, &mut scratch)
                    || finder.is_match(&hit.key_or_index, &mut scratch)
                    || finder.is_match(&hit.entry_path, &mut scratch)
            });
            if !matches_all {
                continue;
            }
            let exact_prefix = crate::palette::starts_with_ci(&hit.text, first_term);
            let snippet = build_snippet(&hit.text, first_term, first_finder);
            matched.push(RankedHit {
                not_prefix: !exact_prefix,
                text_len: hit.text.len(),
                entry_path: hit.entry_path.as_str(),
                row_index: hit.row_index,
                result: ContentSearchResult {
                    entry_index: hit.entry_index,
                    entry_path: hit.entry_path.clone(),
                    class: hit.class,
                    key_or_index: hit.key_or_index.clone(),
                    snippet,
                    row_index: hit.row_index,
                },
            });
        }
        matched.sort_by(|a, b| {
            (a.not_prefix, a.text_len, a.entry_path, a.row_index).cmp(&(
                b.not_prefix,
                b.text_len,
                b.entry_path,
                b.row_index,
            ))
        });
        matched.into_iter().take(limit).map(|r| r.result).collect()
    }

    /// Number of indexed string entries.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.hits.len()
    }

    /// Whether the index contains no entries.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }
}

/// Cooperative state of the background content search index.
#[derive(Clone, Default)]
pub enum ContentIndexState {
    /// No index requested yet for the open client.
    #[default]
    Idle,
    /// A worker thread is scanning entries.
    Building(Arc<ContentIndexProgress>),
    /// Index is ready for queries.
    Ready(Arc<ContentIndex>),
}

fn is_searchable_entry(entry: &Entry) -> bool {
    matches!(entry.class, "rGUIMessage" | "rMsgSet" | "rQuestTextData")
        || matches!(
            entry.extension.to_ascii_lowercase().as_str(),
            "gmd" | "mss" | "msg" | "qtd" | "qtx"
        )
}

fn scan_entry(
    entry_index: usize,
    entry: &Entry,
    bytes: &[u8],
    layout: ddon_client::Layout,
    translation: Option<&Translation>,
    hits: &mut Vec<ContentHit>,
    gmd_key_rows: &mut BTreeMap<usize, BTreeMap<String, usize>>,
) {
    let ext = entry.extension.to_ascii_lowercase();
    if entry.class == "rGUIMessage" || ext == "gmd" {
        scan_gmd(
            entry_index,
            entry,
            bytes,
            layout,
            translation,
            hits,
            gmd_key_rows,
        );
    } else if entry.class == "rMsgSet" || ext == "mss" || ext == "msg" {
        if !scan_msg_set(entry_index, entry, bytes, layout, hits) && ext == "msg" {
            scan_plain_lines(entry_index, entry, bytes, hits);
        }
    } else if entry.class == "rQuestTextData" || ext == "qtd" || ext == "qtx" {
        let parsed = scan_quest_text(entry_index, entry, bytes, layout, hits);
        if !parsed && ext == "qtx" {
            scan_plain_lines(entry_index, entry, bytes, hits);
        }
    }
}

fn scan_gmd(
    entry_index: usize,
    entry: &Entry,
    bytes: &[u8],
    layout: ddon_client::Layout,
    translation: Option<&Translation>,
    hits: &mut Vec<ContentHit>,
    gmd_key_rows: &mut BTreeMap<usize, BTreeMap<String, usize>>,
) {
    let Ok(GuiMessage::V10302(pkg)) = GuiMessage::read(bytes, layout) else {
        return;
    };
    let mut keys_by_index: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let key_map = gmd_key_rows.entry(entry_index).or_default();
    for idx_entry in &pkg.indices {
        let row = usize::try_from(idx_entry.index).unwrap_or(usize::MAX);
        let key_name = String::from_utf8_lossy(idx_entry.name.as_bytes()).into_owned();
        if row < pkg.messages.len() {
            key_map.entry(key_name.clone()).or_insert(row);
            keys_by_index.entry(row).or_default().push(key_name);
        }
    }
    let slashed = entry.slashed();
    let pkg_name = String::from_utf8_lossy(pkg.package_name.as_bytes()).into_owned();
    for (idx, msg) in pkg.messages.iter().enumerate() {
        let raw = String::from_utf8_lossy(msg.as_bytes()).into_owned();
        let translated = u32::try_from(idx).ok().and_then(|msg_id| {
            let tr = translation?;
            let found = tr
                .text(&slashed, msg_id)
                .or_else(|| tr.text(&pkg_name, msg_id))?;
            Some(format!("{} / {}", found.english, found.japanese))
        });
        let text = match (raw.is_empty(), translated) {
            (false, Some(tr)) => format!("{raw} [{tr}]"),
            (true, Some(tr)) => tr,
            (false, None) => raw,
            (true, None) => continue,
        };
        let key_or_index = match keys_by_index.get(&idx) {
            Some(keys) if !keys.is_empty() => format!("{} (#{idx})", keys.join(", ")),
            _ => format!("#{idx}"),
        };
        push_hit(
            hits,
            entry_index,
            &slashed,
            entry.class,
            key_or_index,
            text,
            Some(idx),
        );
    }
}

fn scan_msg_set(
    entry_index: usize,
    entry: &Entry,
    bytes: &[u8],
    layout: ddon_client::Layout,
    hits: &mut Vec<ContentHit>,
) -> bool {
    let Ok(MsgSet::V3(groups)) = MsgSet::read(bytes, layout) else {
        return false;
    };
    let slashed = entry.slashed();
    let mut row_index = 0usize;
    for (g_idx, group_slot) in groups.groups.iter().enumerate() {
        let Some(group) = &group_slot.0 else {
            continue;
        };
        for (m_idx, msg_slot) in group.messages.iter().enumerate() {
            let Some(msg) = &msg_slot.0 else {
                continue;
            };
            let key_or_index = format!("group {g_idx} msg {m_idx} (#{row_index})");
            let text = format!(
                "npc {} group_serial {} msg_serial {} gmd_index {}",
                group.npc_id, group.group_serial, msg.msg_serial, msg.gmd_index
            );
            push_hit(
                hits,
                entry_index,
                &slashed,
                entry.class,
                key_or_index,
                text,
                Some(row_index),
            );
            row_index += 1;
        }
    }
    true
}

fn scan_quest_text(
    entry_index: usize,
    entry: &Entry,
    bytes: &[u8],
    layout: ddon_client::Layout,
    hits: &mut Vec<ContentHit>,
) -> bool {
    let Ok(QuestText::V2(texts)) = QuestText::read(bytes, layout) else {
        return false;
    };
    let slashed = entry.slashed();
    for (idx, item) in texts.texts.iter().enumerate() {
        let key_or_index = format!("row {idx}");
        let text = format!("type {} gmd_index {}", item.kind, item.msg_gmd_idx);
        push_hit(
            hits,
            entry_index,
            &slashed,
            entry.class,
            key_or_index,
            text,
            Some(idx),
        );
    }
    true
}

fn scan_plain_lines(entry_index: usize, entry: &Entry, bytes: &[u8], hits: &mut Vec<ContentHit>) {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    let slashed = entry.slashed();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        push_hit(
            hits,
            entry_index,
            &slashed,
            entry.class,
            format!("line {}", idx + 1),
            trimmed.to_owned(),
            None,
        );
    }
}

fn append_enriched_names(
    records: &Records,
    tree: &Tree,
    catalogue: Option<&Catalogue>,
    gmd_key_rows: &BTreeMap<usize, BTreeMap<String, usize>>,
    hits: &mut Vec<ContentHit>,
) {
    let read = |path: &str| records.file(path);
    let table = names::names(&read, &[]);
    for row in &table.rows {
        let space = row.space();
        let id = row.id();
        let key = row.cells.get(2).map_or("", String::as_str);
        let file = row.cells.get(3).map_or("", String::as_str);
        let en = row.cells.get(4).map_or("", String::as_str);
        let jp = row.cells.get(5).map_or("", String::as_str);
        if en.is_empty() && jp.is_empty() {
            continue;
        }
        let Some(entry_index) = resolve_tree_path(tree, file) else {
            continue;
        };
        let Some(entry) = tree.entry(entry_index) else {
            continue;
        };
        let row_index = gmd_key_rows
            .get(&entry_index)
            .and_then(|keys| keys.get(key).copied());
        let label = match (en.is_empty(), jp.is_empty()) {
            (false, false) if en != jp => format!("{en} / {jp}"),
            (false, _) => en.to_owned(),
            (_, false) => jp.to_owned(),
            (true, true) => continue,
        };
        push_hit(
            hits,
            entry_index,
            &entry.slashed(),
            entry.class,
            format!("enriched {space} #{id} ({key})"),
            label,
            row_index,
        );
    }

    if let Some(cat) = catalogue
        && let Some(item_gmd) = resolve_tree_path(tree, "item_name.gmd")
        && let Some(entry) = tree.entry(item_gmd)
    {
        for obj in &cat.objects {
            if !obj.name.is_empty() && obj.detail.is_empty() {
                continue;
            }
            if !obj.name.is_empty() && obj.kind == crate::objects::Kind::Equipment {
                push_hit(
                    hits,
                    item_gmd,
                    &entry.slashed(),
                    entry.class,
                    format!("{} #{}", obj.kind.title(), obj.id),
                    format!("{} ({})", obj.name, obj.detail),
                    None,
                );
            }
        }
    }
}

fn resolve_tree_path(tree: &Tree, path: &str) -> Option<usize> {
    if path.is_empty() {
        return None;
    }
    let normalized = path.replace('\\', "/");
    let suffix = format!("/{}", normalized.trim_start_matches('/'));
    tree.entries.iter().position(|entry| {
        let slashed = entry.slashed();
        slashed.eq_ignore_ascii_case(&normalized)
            || slashed
                .to_ascii_lowercase()
                .ends_with(&suffix.to_ascii_lowercase())
    })
}

fn push_hit(
    hits: &mut Vec<ContentHit>,
    entry_index: usize,
    entry_path: &str,
    class: &'static str,
    key_or_index: String,
    text: String,
    row_index: Option<usize>,
) {
    hits.push(ContentHit {
        entry_index,
        entry_path: entry_path.to_owned(),
        class,
        key_or_index,
        text,
        row_index,
    });
}

fn build_snippet(
    text: &str,
    term: &str,
    ascii_finder: Option<&memchr::memmem::Finder<'_>>,
) -> String {
    let single = text.replace("\r\n", " ").replace(['\n', '\r'], " ");
    let max_chars = 96usize;
    let total_chars = single.chars().count();
    if total_chars <= max_chars {
        return single;
    }
    let char_pos = if term.is_empty() {
        0
    } else if let Some(finder) = ascii_finder {
        let byte_pos = if single.bytes().any(|b| b.is_ascii_uppercase()) {
            let lowered: Vec<u8> = single.bytes().map(|b| b.to_ascii_lowercase()).collect();
            finder.find(&lowered).unwrap_or(0)
        } else {
            finder.find(single.as_bytes()).unwrap_or(0)
        };
        single[..byte_pos].chars().count()
    } else {
        crate::ux::text_nav::find_text_matches(&single, term)
            .first()
            .map_or(0, |m| m.doc_char_start)
    };
    let start_char = char_pos.saturating_sub(24);
    let end_char = (start_char + max_chars).min(total_chars);
    let mut out = String::new();
    if start_char > 0 {
        out.push_str("...");
    }
    let slice: String = single
        .chars()
        .skip(start_char)
        .take(end_char - start_char)
        .collect();
    out.push_str(&slice);
    if end_char < total_chars {
        out.push_str("...");
    }
    out
}
