//! Audio / BGM, voices, weapon sounds, and SE domain objects and Sound tab wiring.

use crate::objects::files::{File, Files, file, summed};
use crate::objects::{Kind, Object};
use crate::sound;
use crate::tree::{Entry, Tree};
use std::collections::BTreeMap;

const PLAYABLE_EXTS: [&str; 3] = ["sngw", "xsew", "sbkr"];

struct AudioGroup {
    title: String,
    entries: Vec<usize>,
    counts: BTreeMap<String, usize>,
}

pub(super) fn append(tree: &Tree, objects: &mut Vec<Object>) {
    let groups = collect_groups(tree);
    for (id, grp) in groups {
        let mut parts: Vec<String> = PLAYABLE_EXTS
            .iter()
            .filter_map(|ext| grp.counts.get(*ext).map(|n| format!("{n} {ext}")))
            .collect();
        if parts.is_empty() {
            for (ext, n) in &grp.counts {
                parts.push(format!("{n} {ext}"));
            }
        }
        let detail = format!("{} ({} files)", parts.join(", "), grp.entries.len());
        objects.push(Object::new(Kind::Audio, id, grp.title, detail));
    }
}

fn collect_groups(tree: &Tree) -> BTreeMap<String, AudioGroup> {
    let mut groups: BTreeMap<String, AudioGroup> = BTreeMap::new();
    for (idx, entry) in tree.entries.iter().enumerate() {
        let Some((id, title)) = classify_entry(tree, entry) else {
            continue;
        };
        let grp = groups.entry(id).or_insert_with(|| AudioGroup {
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
    let slashed = entry.slashed();
    if entry.archive.is_none()
        && let Some(rest) = slashed.strip_prefix("sound/stream/")
        && entry.extension == "sngw"
    {
        let mut parts = rest.split('/');
        let cat = parts.next().unwrap_or("stream");
        let sub1 = parts.next().unwrap_or("root");
        let group = if (sub1 == "jp" || sub1 == "en")
            && let Some(sub2) = parts.next()
        {
            format!("{cat}/{sub1}/{sub2}")
        } else {
            format!("{cat}/{sub1}")
        };
        return Some((format!("stream:{group}"), format!("Stream {group}")));
    }
    let arc = entry
        .archive
        .and_then(|i| tree.archives.get(i))
        .map(String::as_str)?;
    if let Some(stem) = arc
        .strip_prefix("sound/voice/")
        .and_then(|s| s.strip_suffix(".arc"))
        .filter(|s| s.starts_with("pl_voice_"))
    {
        return Some((format!("voice:{stem}"), format!("Voice {stem}")));
    }
    if let Some(stem) = arc
        .strip_prefix("sound/wep/")
        .and_then(|s| s.strip_suffix(".arc"))
        .filter(|s| s.starts_with("wep"))
    {
        return Some((format!("wep:{stem}"), format!("Weapon Sound {stem}")));
    }
    if arc == "game_common.arc" && slashed.starts_with("sound/se/") {
        let sub = slashed
            .strip_prefix("sound/se/")
            .and_then(|r| r.split('/').next())
            .filter(|s| !s.is_empty())
            .unwrap_or("root");
        return Some((format!("gc_se:{sub}"), format!("game_common SE / {sub}")));
    }
    if arc == "ui/gui_cmn.arc" && slashed.starts_with("sound/se/") {
        return Some(("ui_se:gui_cmn".to_owned(), "ui/gui_cmn SE".to_owned()));
    }
    if arc.starts_with("sound/") {
        let stem = arc.trim_end_matches(".arc");
        return Some((format!("snd:{stem}"), stem.to_owned()));
    }
    None
}

pub(super) fn files(tree: &Tree, id: &str) -> Result<Files, String> {
    let groups = collect_groups(tree);
    let grp = groups
        .get(id)
        .ok_or_else(|| format!("{id}: audio group not found"))?;
    let mut entries = grp.entries.clone();
    entries.sort_by_key(|&idx| {
        let ext = tree.entries[idx].extension.as_str();
        let rank = PLAYABLE_EXTS
            .iter()
            .position(|e| *e == ext)
            .unwrap_or(PLAYABLE_EXTS.len());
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
    let playable = entries
        .iter()
        .filter(|&&idx| sound::plays(tree.entries[idx].class))
        .count();
    out.details.push(format!(
        "{}: {playable} playable in Sound ({} total entries)",
        grp.title,
        entries.len()
    ));
    Ok(out)
}

/// First tree entry index in audio group `id` that [`crate::sound::plays`] can decode.
pub(crate) fn first_playable(tree: &Tree, id: &str) -> Option<usize> {
    let groups = collect_groups(tree);
    let grp = groups.get(id)?;
    let mut entries = grp.entries.clone();
    entries.sort_by_key(|&idx| {
        let ext = tree.entries[idx].extension.as_str();
        let rank = PLAYABLE_EXTS
            .iter()
            .position(|e| *e == ext)
            .unwrap_or(PLAYABLE_EXTS.len());
        (rank, tree.entries[idx].slashed())
    });
    entries
        .into_iter()
        .find(|&idx| sound::plays(tree.entries[idx].class))
}
