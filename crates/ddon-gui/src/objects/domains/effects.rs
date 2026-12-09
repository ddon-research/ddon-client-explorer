//! Effects / VFX domain objects grouped by domain and archive.

use crate::objects::files::{File, Files, file, summed};
use crate::objects::{Kind, Object};
use crate::tree::{Entry, Tree};
use std::collections::BTreeMap;

const EFFECT_EXTS: [&str; 5] = ["efl", "epv", "ean", "e2d", "efs"];

struct EffectGroup {
    title: String,
    entries: Vec<usize>,
    counts: BTreeMap<String, usize>,
}

pub(super) fn append(tree: &Tree, objects: &mut Vec<Object>) {
    let groups = collect_groups(tree);
    for (id, grp) in groups {
        let mut parts: Vec<String> = EFFECT_EXTS
            .iter()
            .filter_map(|ext| grp.counts.get(*ext).map(|n| format!("{n} {ext}")))
            .collect();
        if parts.is_empty() {
            for (ext, n) in &grp.counts {
                parts.push(format!("{n} {ext}"));
            }
        }
        let detail = if parts.is_empty() {
            format!("{} files", grp.entries.len())
        } else {
            format!("{} ({} total)", parts.join(", "), grp.entries.len())
        };
        objects.push(Object::new(Kind::Effect, id, grp.title, detail));
    }
}

fn collect_groups(tree: &Tree) -> BTreeMap<String, EffectGroup> {
    let mut groups: BTreeMap<String, EffectGroup> = BTreeMap::new();
    for (idx, entry) in tree.entries.iter().enumerate() {
        let Some((id, title)) = classify_entry(tree, entry) else {
            continue;
        };
        let grp = groups.entry(id).or_insert_with(|| EffectGroup {
            title,
            entries: Vec::new(),
            counts: BTreeMap::new(),
        });
        grp.entries.push(idx);
        *grp.counts.entry(entry.extension.clone()).or_insert(0) += 1;
    }
    groups
}

fn classify_entry(tree: &Tree, entry: &Entry) -> Option<(String, String)> {
    let arc = entry
        .archive
        .and_then(|i| tree.archives.get(i))
        .map(String::as_str)?;
    let slashed = entry.slashed();
    if arc == "effect_common.arc" {
        let sub = slashed
            .strip_prefix("effect/")
            .and_then(|rest| rest.split('/').next())
            .filter(|s| !s.is_empty())
            .unwrap_or("other");
        return Some((
            format!("effect_common:{sub}"),
            format!("effect_common / {sub}"),
        ));
    }
    if arc == "effect_event.arc" {
        let sub = slashed
            .strip_prefix("effect/")
            .and_then(|rest| rest.split('/').next())
            .filter(|s| !s.is_empty())
            .unwrap_or("root");
        return Some((
            format!("effect_event:{sub}"),
            format!("effect_event / {sub}"),
        ));
    }
    if arc.starts_with("job") && slashed.contains("effect") {
        let stem = arc.trim_end_matches(".arc");
        return Some((format!("job:{stem}"), format!("{stem} / effect")));
    }
    if arc == "game_common.arc" && slashed.starts_with("effect/") {
        return Some((
            "game_common:effect".to_owned(),
            "game_common / effect".to_owned(),
        ));
    }
    if arc == "ui/GUIField.arc" && slashed.starts_with("effect/") {
        return Some((
            "ui_guifield:effect".to_owned(),
            "ui/GUIField / effect".to_owned(),
        ));
    }
    if EFFECT_EXTS.contains(&entry.extension.as_str()) {
        let stem = arc.trim_end_matches(".arc");
        return Some((format!("arc:{stem}"), format!("{stem} (VFX)")));
    }
    None
}

pub(super) fn files(tree: &Tree, id: &str) -> Result<Files, String> {
    let groups = collect_groups(tree);
    let grp = groups
        .get(id)
        .ok_or_else(|| format!("{id}: effect group not found"))?;
    let mut entries = grp.entries.clone();
    entries.sort_by_key(|&idx| {
        let ext = tree.entries[idx].extension.as_str();
        let rank = EFFECT_EXTS
            .iter()
            .position(|e| *e == ext)
            .unwrap_or(EFFECT_EXTS.len());
        (rank, tree.entries[idx].slashed())
    });
    let file_list: Vec<File> = entries
        .iter()
        .map(|&idx| {
            let e = &tree.entries[idx];
            file(format!("[{}] {}", e.extension, e.slashed()), Some(idx))
        })
        .collect();
    let mut out = summed(file_list);
    let mut breakdown: Vec<String> = grp
        .counts
        .iter()
        .map(|(ext, count)| format!(".{ext}: {count}"))
        .collect();
    breakdown.sort();
    out.details
        .push(format!("{} | {}", grp.title, breakdown.join(", ")));
    Ok(out)
}
