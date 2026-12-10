//! Achievements, emotes (`emotion_text.tmc`), and tutorial guides (`.tdm`) domain objects.

use super::{
    entries_by_ext, find_by_suffix, read_entry, read_gmd_keyed, read_gmd_messages, suffix_entry,
};
use crate::content::Records;
use crate::objects::files::{File, Files, file, summed};
use crate::objects::{Kind, Object};
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::enrich::{
    ACHIEVEMENT_INFO, ACHIEVEMENT_NAMES, TUTORIAL_GUIDE, TUTORIAL_GUIDE_CATEGORY,
};
use ddon_client::framed::TutorialDialogMessage;
use ddon_client::gui_message::GuiMessage;
use ddon_client::tbl2::Achievement;
use ddon_client::xfs::{Class, TblMenuComm, Values, XfsFile};

pub(super) fn append(
    records: &Records,
    tree: &Tree,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    append_achievements(records, tree, objects, unread);
    append_emotes(records, tree, objects);
    append_tutorials(records, tree, objects, unread);
}

fn append_achievements(
    records: &Records,
    tree: &Tree,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    let msgs = records
        .file(ACHIEVEMENT_NAMES)
        .and_then(|b| crate::objects::read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/achievement_name.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| tree.entries.get(idx))
                .and_then(|e| read_gmd_messages(records, e))
        })
        .unwrap_or_default();
    let infos = load_achievement_infos(records, tree);
    let categories = load_achievement_categories(records, tree);
    for (_, entry) in entries_by_ext(tree, "acv") {
        let Some(Achievement::V2(body)) = read_entry(records, entry) else {
            unread.push((
                Kind::Achievement,
                format!("{} failed to read", entry.slashed()),
            ));
            continue;
        };
        for row in &body.records {
            let idx = usize::try_from(row.message_index).ok();
            let name = idx.and_then(|i| msgs.get(i)).cloned().unwrap_or_default();
            let cat = categories
                .get(usize::from(row.category))
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Cat {}", row.category));
            let mut detail = format!(
                "Achievement | {cat} | Target {} | Trophy {}",
                row.target_num, row.trophy
            );
            if let Some(info) = idx.and_then(|i| infos.get(i)) {
                let clean = info.replace("\r\n", " ").replace('\n', " ");
                if !clean.trim().is_empty() {
                    let snippet: String = clean.chars().take(48).collect();
                    detail.push_str(" | ");
                    detail.push_str(&snippet);
                }
            }
            objects.push(Object::new(
                Kind::Achievement,
                format!("acv:{}", row.id),
                name,
                detail,
            ));
        }
    }
}

pub(crate) fn load_achievement_infos(records: &Records, tree: &Tree) -> Vec<String> {
    records
        .file(ACHIEVEMENT_INFO)
        .and_then(|b| crate::objects::read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/achievement_info.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| tree.entries.get(idx))
                .and_then(|e| read_gmd_messages(records, e))
        })
        .unwrap_or_default()
}

pub(crate) fn load_achievement_categories(records: &Records, tree: &Tree) -> Vec<String> {
    find_by_suffix(tree, "/achievement_category.gmd", Some(GuiMessage::CLASS))
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| read_gmd_messages(records, e))
        .unwrap_or_default()
}

pub(crate) fn load_tutorial_categories(records: &Records, tree: &Tree) -> Vec<String> {
    records
        .file(TUTORIAL_GUIDE_CATEGORY)
        .and_then(|b| crate::objects::read_gmd(&b))
        .or_else(|| {
            find_by_suffix(
                tree,
                "/tutorial_guide_category.gmd",
                Some(GuiMessage::CLASS),
            )
            .and_then(|idx| tree.entries.get(idx))
            .and_then(|e| read_gmd_messages(records, e))
        })
        .unwrap_or_default()
}

fn append_emotes(records: &Records, tree: &Tree, objects: &mut Vec<Object>) {
    let tmc_entry = find_by_suffix(tree, "/emotion_text.tmc", None)
        .or_else(|| entries_by_ext(tree, "tmc").first().map(|(idx, _)| *idx));
    let tmc_strings = tmc_entry
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| read_entry::<TblMenuComm>(records, e))
        .map_or_default(|tmc| collect_tmc_strings(&tmc.0));

    let emote_msgs = find_by_suffix(tree, "/emote_text.gmd", Some(GuiMessage::CLASS))
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| records.read_held(&e.held).ok())
        .and_then(|b| read_gmd_keyed(&b));

    if let Some((msgs, _)) = &emote_msgs {
        for (idx, msg) in msgs.iter().enumerate() {
            let clean = msg.replace("\r\n", " ").replace('\n', " ");
            if clean.trim().is_empty() {
                continue;
            }
            let extra = tmc_strings
                .get(idx)
                .map_or_else(String::new, |s| format!(" | {s}"));
            objects.push(Object::new(
                Kind::Achievement,
                format!("emote:{idx}"),
                clean,
                format!("Emote #{idx}{extra}"),
            ));
        }
    } else if !tmc_strings.is_empty() {
        for (idx, s) in tmc_strings.iter().enumerate() {
            objects.push(Object::new(
                Kind::Achievement,
                format!("emote:{idx}"),
                s.clone(),
                format!("Emote #{idx}"),
            ));
        }
    }
}

fn collect_tmc_strings(xfs: &XfsFile) -> Vec<String> {
    let XfsFile::V15(graph) = xfs else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk_xfs_strings(&graph.root, &mut out);
    out
}

fn walk_xfs_strings(class: &Class, out: &mut Vec<String>) {
    let Class::Instance { properties, .. } = class else {
        return;
    };
    for prop in properties {
        match prop {
            Values::Strings(strs) => {
                for s in strs {
                    let text = String::from_utf8_lossy(s.as_bytes()).into_owned();
                    if !text.trim().is_empty() {
                        out.push(text);
                    }
                }
            }
            Values::Classes(children) => {
                for child in children {
                    walk_xfs_strings(child, out);
                }
            }
            _ => {}
        }
    }
}

fn append_tutorials(
    records: &Records,
    tree: &Tree,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    let (title_msgs, title_keys) = records
        .file(TUTORIAL_GUIDE)
        .and_then(|b| read_gmd_keyed(&b))
        .or_else(|| {
            find_by_suffix(tree, "/tutorial_guide.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| tree.entries.get(idx))
                .and_then(|e| records.read_held(&e.held).ok())
                .and_then(|b| read_gmd_keyed(&b))
        })
        .unwrap_or_default();

    let categories = load_tutorial_categories(records, tree);
    for (_, entry) in entries_by_ext(tree, "tdm") {
        let stem = entry.path.rsplit('\\').next().unwrap_or(&entry.path);
        let Some(TutorialDialogMessage::V2(body)) = read_entry(records, entry) else {
            unread.push((
                Kind::Achievement,
                format!("{} failed to read", entry.slashed()),
            ));
            continue;
        };
        let key = format!("TUTORIAL_{}", body.title_gmd_idx);
        let title = title_keys
            .get(&key)
            .or_else(|| {
                usize::try_from(body.title_gmd_idx)
                    .ok()
                    .and_then(|i| title_msgs.get(i))
            })
            .cloned()
            .unwrap_or_default();
        let cat = usize::try_from(body.category_gmd_idx)
            .ok()
            .and_then(|i| categories.get(i))
            .filter(|s| !s.trim().is_empty());
        let detail = match cat {
            Some(c) => format!("Tutorial | {c} | {} pages", body.page_info.0.len()),
            None => format!("Tutorial | {} pages", body.page_info.0.len()),
        };
        objects.push(Object::new(
            Kind::Achievement,
            format!("tut:{stem}"),
            title,
            detail,
        ));
    }
}

pub(super) fn files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    if let Some(rest) = id.strip_prefix("acv:") {
        return achievement_files(records, tree, rest);
    }
    if let Some(rest) = id.strip_prefix("emote:") {
        return emote_files(records, tree, rest);
    }
    if let Some(stem) = id.strip_prefix("tut:") {
        return tutorial_files(records, tree, stem);
    }
    Err(format!("{id}: unknown achievement/emote/tutorial id"))
}

fn achievement_files(records: &Records, tree: &Tree, id_str: &str) -> Result<Files, String> {
    let target_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid achievement id"))?;
    let mut files = Vec::new();
    let mut found = None;
    for (idx, entry) in entries_by_ext(tree, "acv") {
        files.push(file(entry.slashed(), Some(idx)));
        if found.is_none()
            && let Some(Achievement::V2(body)) = read_entry(records, entry)
        {
            found = body.records.into_iter().find(|r| r.id == target_id);
        }
    }
    let row = found.ok_or_else(|| format!("achievement {target_id} not found"))?;
    if let Some((lbl, idx)) = suffix_entry(tree, "/achievement_name.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }
    if let Some((lbl, idx)) = suffix_entry(tree, "/achievement_info.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }
    if let Some((lbl, idx)) =
        suffix_entry(tree, "/achievement_category.gmd", Some(GuiMessage::CLASS))
    {
        files.push(file(lbl, Some(idx)));
    }
    let infos = load_achievement_infos(records, tree);
    let categories = load_achievement_categories(records, tree);
    let cat = categories
        .get(usize::from(row.category))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| row.category.to_string());
    let mut out = summed(files);
    out.details.push(format!(
        "Achievement {}: category {}, target {}, trophy {}, msg_index {}",
        row.id, cat, row.target_num, row.trophy, row.message_index
    ));
    if let Some(info) = usize::try_from(row.message_index)
        .ok()
        .and_then(|i| infos.get(i))
        .filter(|s| !s.trim().is_empty())
    {
        out.details.push(format!(
            "Description: {}",
            info.replace("\r\n", " ").replace('\n', " ")
        ));
    }
    Ok(out)
}

fn emote_files(records: &Records, tree: &Tree, id_str: &str) -> Result<Files, String> {
    let idx: usize = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid emote index"))?;
    let mut files = Vec::new();
    if let Some((lbl, tmc_idx)) =
        suffix_entry(tree, "/emotion_text.tmc", None).or_else(|| suffix_entry(tree, ".tmc", None))
    {
        files.push(file(lbl, Some(tmc_idx)));
    }
    if let Some((lbl, gmd_idx)) = suffix_entry(tree, "/emote_text.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(gmd_idx)));
    }
    if let Some((lbl, peg_idx)) = suffix_entry(tree, "/EmoteGroup.peg", None) {
        files.push(file(lbl, Some(peg_idx)));
    }
    let mut details = Vec::new();
    if let Some(gmd_idx) = find_by_suffix(tree, "/emote_text.gmd", Some(GuiMessage::CLASS))
        && let Some(msgs) = read_gmd_messages(records, &tree.entries[gmd_idx])
        && let Some(text) = msgs.get(idx)
    {
        details.push(format!("Emote #{idx}: {text}"));
    }
    let mut out = summed(files);
    out.details = details;
    Ok(out)
}

fn tutorial_files(records: &Records, tree: &Tree, stem: &str) -> Result<Files, String> {
    let (idx, entry) = entries_by_ext(tree, "tdm")
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.tdm not found"))?;
    let TutorialDialogMessage::V2(body) =
        read_entry(records, entry).ok_or_else(|| format!("{} failed to read", entry.slashed()))?
    else {
        return Err(format!(
            "{}: unsupported TutorialDialogMessage",
            entry.slashed()
        ));
    };

    let mut files = vec![file(entry.slashed(), Some(idx))];
    if let Some((lbl, gmd_idx)) = suffix_entry(tree, "/tutorial_guide.gmd", Some(GuiMessage::CLASS))
    {
        files.push(file(lbl, Some(gmd_idx)));
    }
    if let Some((lbl, gmd_idx)) = suffix_entry(
        tree,
        "/tutorial_guide_category.gmd",
        Some(GuiMessage::CLASS),
    ) {
        files.push(file(lbl, Some(gmd_idx)));
    }
    let step_msgs = tutorial_step_messages(records, tree, stem, &mut files);
    if let Some(arc) = entry.archive {
        for (other_idx, other) in tree.entries.iter().enumerate() {
            if other.archive == Some(arc) && other_idx != idx {
                files.push(file(other.slashed(), Some(other_idx)));
            }
        }
    }

    let mut details = vec![format!(
        "Tutorial {stem}: title idx {}, category idx {}, {} pages",
        body.title_gmd_idx,
        body.category_gmd_idx,
        body.page_info.0.len()
    )];
    for (p_idx, page) in body.page_info.0.iter().enumerate() {
        let text = usize::try_from(page.text_gmd_idx)
            .ok()
            .and_then(|i| step_msgs.get(i))
            .map_or_default(|s| s.replace("\r\n", " ").replace('\n', " "));
        if text.is_empty() {
            details.push(format!(
                "  Page {}: text idx {}, image {}",
                p_idx + 1,
                page.text_gmd_idx,
                page.image_id
            ));
        } else {
            details.push(format!(
                "  Page {} (img {}): {text}",
                p_idx + 1,
                page.image_id
            ));
        }
    }

    let mut out = summed(files);
    out.details = details;
    Ok(out)
}

fn tutorial_step_messages(
    records: &Records,
    tree: &Tree,
    stem: &str,
    files: &mut Vec<File>,
) -> Vec<String> {
    let Some(num) = stem.strip_prefix("tutorial_guide_") else {
        return Vec::new();
    };
    let suffix = format!("/tutorial_guide_step{num}.gmd");
    if let Some((lbl, idx)) = suffix_entry(tree, &suffix, Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
        return read_gmd_messages(records, &tree.entries[idx]).unwrap_or_default();
    }
    Vec::new()
}
