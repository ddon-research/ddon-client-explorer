//! The files of a game object: stage, map, quest, item, NPC look, dialog, enemy, event, scene,
//! and screen dependency resolution.

mod enemies;
mod quests;

use super::archived::{same_archive, strip_suffix_ignore_ascii_case};
use super::domains::equipment::{item_craft, item_icon_and_info};
use super::{Kind, Object, TALK_FOLDER, append_stage_extras, summarize_gmd, warp_location_count};
use crate::{content::Records, field_map, tree::Tree};
use ddon_client::core::Resource;
use ddon_client::deps::{Reading, ResourceKey, names_references};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enrich::ITEM_LIST;
use ddon_client::index::{StageLayouts, StageTree, stage_tree_with};
use ddon_client::resolve::{Node, Origin};
use ddon_client::tbl2::{EventParam, WeaponResTable};
use ddon_client::{
    Layout, event_list::EventName, gui::Gui, gui_message::GuiMessage, item_list::ItemList,
    shader::Effect,
};
use std::collections::BTreeSet;

/// One file of an object: what it is to the object, and the tree's record that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// What it is: the edge the object reaches it by, and its key.
    pub label: String,
    /// The record's place in [`Tree::entries`]; `None` when missing or omitted.
    pub entry: Option<usize>,
}

/// A cross-link from one object in the Objects pane to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectLink {
    /// Target object's kind.
    pub kind: Kind,
    /// Target object's id in [`super::Catalogue`].
    pub id: String,
    /// Button text shown in the pane.
    pub label: String,
}

/// An object's files, summary counts, metadata lines, and related object links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    /// The files, each once.
    pub files: Vec<File>,
    /// How many are found, and how many missing.
    pub summary: String,
    /// Extra detail lines shown above the file list.
    pub details: Vec<String>,
    /// Related objects that the user can jump to directly.
    pub links: Vec<ObjectLink>,
}

impl Files {
    fn recount(&mut self) {
        let found = self.files.iter().filter(|f| f.entry.is_some()).count();
        self.summary = format!("{found} files found, {} missing", self.files.len() - found);
    }
}

/// The files of `object`.
///
/// # Errors
///
/// Refused if `object` cannot be parsed or a required client table fails to read.
pub fn files(records: &Records, tree: &Tree, object: &Object) -> Result<Files, String> {
    match object.kind {
        Kind::Stage => stage_files(records, tree, &object.id),
        Kind::Map => map_files(records, tree, &object.id),
        Kind::Quest => Ok(quests::quest_files(records, tree, &object.id)),
        Kind::Item => item_files(records, tree, &object.id),
        Kind::Npc => npc_files(records, tree, &object.id, None).map(|(_, _, f)| f),
        Kind::Dialog => dialog_files(records, tree, &object.id),
        Kind::Enemy => enemies::enemy_files(records, tree, &object.id),
        Kind::Event => event_files(records, tree, &object.id),
        Kind::Scene | Kind::Gui => Ok(deps_files(records, tree, object)),
        Kind::Equipment
        | Kind::JobSkill
        | Kind::Effect
        | Kind::Audio
        | Kind::ShopCraft
        | Kind::Area
        | Kind::Achievement => super::domains::files(records, tree, object),
    }
}

/// Resolves NPC `id`'s looks and the dependency files of `look` (or the first available).
///
/// # Errors
///
/// Refused if `id` is not numeric, the NPC has no look file, or inspecting the look fails.
pub fn npc_files(
    records: &Records,
    tree: &Tree,
    id: &str,
    look: Option<u32>,
) -> Result<(Vec<u32>, u32, Files), String> {
    let npc_id: u32 = id
        .parse()
        .map_err(|_| format!("{id}: not an NPC's numeric id"))?;
    let (looks, enemy_backed) = super::item_npc_3d::resolve_npc_looks(records, npc_id);
    let chosen = look
        .filter(|c| looks.contains(c))
        .or_else(|| looks.first().copied())
        .ok_or_else(|| format!("n{npc_id:04}: no n{npc_id:04}_<look>.ned look in the client"))?;
    let res = ddon_export::npc::inspect(
        &records.index,
        records.source.as_ref(),
        &records.cipher,
        Layout::Pc,
        npc_id,
        chosen,
    )
    .map_err(|e| e.to_string())?;
    let root_label = if enemy_backed {
        format!("look n{npc_id:04}_{chosen:02}")
    } else {
        format!("look n{npc_id:04}_{chosen:02}.ned")
    };
    let mut files = vec![file(root_label, entry_of(tree, &res.tree.origin))];
    files.extend(tree_files(tree, &res.tree).files);
    let mut out = summed(files);
    out.details = res.notes;
    Ok((looks, chosen, out))
}

/// The dependency tree of the stage numbered `id`.
pub fn stage(records: &Records, effect: Option<&Effect>, id: &str) -> Result<StageTree, String> {
    stage_with(records, effect, id, StageLayouts::Include)
}

/// The dependency tree of stage `id`, optionally skipping layout resolution.
pub fn stage_with(
    records: &Records,
    effect: Option<&Effect>,
    id: &str,
    layouts_mode: StageLayouts,
) -> Result<StageTree, String> {
    let number: u32 = id
        .parse()
        .map_err(|_| format!("{id}: not a stage's number"))?;
    let resolver = records.resolver();
    let archives = resolver
        .archives
        .ok_or_else(|| "the client has no archives".to_owned())?;
    stage_tree_with(archives, resolver.native, effect, number, layouts_mode)
        .map_err(|e| e.to_string())
}

/// Every node of `root` but the root itself, each file once.
pub fn tree_files(tree: &Tree, root: &Node) -> Files {
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    let mut visit = vec![root];
    while let Some(node) = visit.pop() {
        visit.extend(node.children.iter().rev());
        let Some(edge) = &node.edge else { continue };
        if seen.insert(node.key.to_string()) {
            let label = format!("{edge} {}", node.key);
            files.push(file(label, entry_of(tree, &node.origin)));
        }
    }
    summed(files)
}

/// The tree's record an origin names.
pub fn entry_of(tree: &Tree, origin: &Origin) -> Option<usize> {
    match origin {
        Origin::OwnArchive {
            archive: a,
            record: r,
            ..
        }
        | Origin::Indexed {
            archive: a,
            record: r,
            ..
        } => tree.record(a, *r),
        Origin::Loose { file } => tree.loose(file),
        _ => None,
    }
}

/// The files of `files`, with the line that counts those found and those missing.
pub(crate) fn summed(files: Vec<File>) -> Files {
    let mut out = Files {
        files,
        summary: String::new(),
        details: Vec::new(),
        links: Vec::new(),
    };
    out.recount();
    out
}

pub(super) fn file(label: impl Into<String>, entry: Option<usize>) -> File {
    File {
        label: label.into(),
        entry,
    }
}

pub(super) fn link(kind: Kind, id: String, label: String) -> ObjectLink {
    ObjectLink { kind, id, label }
}

pub(crate) fn read_res<T: Resource>(records: &Records, path: &str) -> Option<T> {
    T::read(&records.file(path)?, Layout::Pc).ok()
}

pub(super) fn find_entry(tree: &Tree, path: &str, class: Option<&str>) -> Option<usize> {
    let normalized = path.replace('\\', "/");
    tree.entries.iter().position(|e| {
        (e.path.replace('\\', "/").eq_ignore_ascii_case(&normalized)
            || e.slashed().eq_ignore_ascii_case(&normalized))
            && class.is_none_or(|c| e.class == c)
    })
}

pub(super) fn push_entry(
    files: &mut Vec<File>,
    tree: &Tree,
    label: String,
    path: &str,
    cls: Option<&str>,
) {
    if let Some(at) = find_entry(tree, path, cls) {
        files.push(file(label, Some(at)));
    }
}

fn push_gmd_holder(records: &Records, path: &str, limit: usize, details: &mut Vec<String>) {
    if let Some(tid) = type_id_of_class(GuiMessage::CLASS)
        && let Some(h) = records.index.holders(path, tid).first()
        && let Ok(bytes) = records.read(h)
        && let Some((count, sample)) = summarize_gmd(&bytes, limit)
    {
        details.push(format!("{count} messages: {}", sample.join(" | ")));
    }
}

fn archives_files(tree: &Tree, wanted: impl Fn(&str) -> bool) -> Files {
    let places: BTreeSet<usize> = tree
        .archives
        .iter()
        .enumerate()
        .filter(|(_, name)| wanted(name))
        .map(|(at, _)| at)
        .collect();
    summed(
        tree.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.archive.is_some_and(|at| places.contains(&at)))
            .map(|(at, e)| file(e.slashed(), Some(at)))
            .collect(),
    )
}

fn stage_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let effect = crate::model3d::effect(records).ok();
    let stage = stage(records, effect.as_ref(), id)?;
    Ok(stage_files_from_tree(records, tree, &stage))
}

/// Builds the [`Files`] summary, map link, and extra stage details from a resolved [`StageTree`].
pub fn stage_files_from_tree(records: &Records, tree: &Tree, stage: &StageTree) -> Files {
    let mut out = tree_files(tree, &stage.tree);
    let stage_no = stage.number;
    if let Some((_, map)) = super::stage_maps(records)
        .into_iter()
        .find(|(n, _)| *n == stage_no)
    {
        out.links
            .push(link(Kind::Map, map.clone(), format!("Jump to Map: {map}")));
    }
    append_stage_extras(
        records,
        tree,
        stage_no,
        &mut out.files,
        &mut out.details,
        &mut out.links,
    );
    out.recount();
    out
}

fn map_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let stages: Vec<u32> = super::stage_maps(records)
        .into_iter()
        .filter(|(_, m)| *m == id)
        .map(|(s, _)| s)
        .collect();
    let mut out = field_map::plan(records, tree, id, &stages)?.files;
    let total_warps: usize = stages
        .iter()
        .map(|s| warp_location_count(records, *s))
        .sum();
    if total_warps > 0 {
        out.details
            .push(format!("Warp locations across stages: {total_warps}"));
    }
    out.links.extend(stages.into_iter().map(|s| {
        link(
            Kind::Stage,
            s.to_string(),
            format!("Jump to Stage st{s:04}"),
        )
    }));
    Ok(out)
}

fn item_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let item_id: u32 = id
        .parse()
        .map_err(|_| format!("{id}: not an item's numeric id"))?;
    let bytes = records
        .file(ITEM_LIST)
        .ok_or_else(|| format!("{ITEM_LIST} is absent"))?;
    let list = ItemList::read(&bytes, Layout::Pc).map_err(|e| e.to_string())?;
    let item = list
        .to_item(item_id)
        .ok_or_else(|| format!("item {item_id} is not in rItemList"))?;

    let mut files = vec![file(
        ITEM_LIST,
        find_entry(tree, "etc/itemlist", Some(ItemList::CLASS)),
    )];
    let mut details = vec![format!(
        "Cat {} | Price {} | Lv {} | Rank {} | Grade {} | Stack {} | Icon {}",
        item.category,
        item.price,
        item.is_use_lv,
        item.rank,
        item.grade,
        item.stack_max,
        item.icon_no
    )];
    item_icon_and_info(records, tree, &item, &mut files, &mut details);
    item_equipment(records, tree, &list, item_id, &mut files, &mut details);
    item_craft(records, tree, item_id, &mut files, &mut details);

    let mut out = summed(files);
    out.details = details;
    if list.equipment(item_id).is_some() {
        out.links.push(link(
            Kind::Equipment,
            item_id.to_string(),
            format!("Equipment {item_id}"),
        ));
    }
    Ok(out)
}

fn item_equipment(
    records: &Records,
    tree: &Tree,
    list: &ItemList,
    item_id: u32,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
) {
    let Some(equip) = list.equipment(item_id) else {
        return;
    };
    details.push(format!(
        "Equipment: slot {}, model tag {}, parts {}, color {}",
        equip.category, equip.model_tag, equip.model_parts, equip.color_no
    ));
    let wrt_path = "wep_res_table/etc/wepResTable.wrt";
    push_entry(
        files,
        tree,
        wrt_path.to_owned(),
        "etc/wepResTable",
        Some(WeaponResTable::CLASS),
    );
    let Some(WeaponResTable::V9(wrt)) = read_res(records, wrt_path) else {
        return;
    };
    for row in wrt.records.iter().filter(|r| r.m_tag == equip.model_tag) {
        let tag = String::from_utf8_lossy(row.arc_tag.as_bytes()).into_owned();
        details.push(format!("Model archive tag: {tag} (sex {})", row.sex));
        for (k, id) in [
            ("model", row.mp_model_res),
            ("model2", row.mp_model_res2),
            ("montage", row.mp_montage_res),
            ("montage2", row.mp_montage_res2),
        ] {
            if id != 0 {
                for h in records.index.holders_of_key(ResPathId(id)) {
                    let e = tree.record(records.index.archive_of(h), h.record);
                    files.push(file(format!("{k} {}", h.info.path_text()), e));
                }
            }
        }
    }
}

fn dialog_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    if id.contains('/') {
        let gmd = find_entry(tree, id, Some(GuiMessage::CLASS))
            .ok_or_else(|| format!("{id} is not in the client"))?;
        let arc = tree.entries.get(gmd).and_then(|e| e.archive);
        let mut files: Vec<File> = tree
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.archive == arc && e.path.replace('\\', "/").eq_ignore_ascii_case(id))
            .map(|(at, e)| file(format!("{} {}", e.class, e.slashed()), Some(at)))
            .collect();
        if files.is_empty() {
            files.push(file(id, Some(gmd)));
        }
        let mut out = summed(files);
        push_gmd_holder(records, &id.replace('/', "\\"), 3, &mut out.details);
        return Ok(out);
    }
    let path = format!("{TALK_FOLDER}{id}");
    let arcs: BTreeSet<usize> = tree
        .entries
        .iter()
        .filter(|e| e.path.eq_ignore_ascii_case(&path))
        .filter_map(|e| e.archive)
        .collect();
    if arcs.is_empty() {
        return Err(format!("{path} is not in the client"));
    }
    let mut out = archives_files(tree, |name| {
        arcs.iter().any(|&i| same_archive(&tree.archives[i], name))
    });
    push_gmd_holder(records, &path, 3, &mut out.details);
    Ok(out)
}

fn event_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let event = EventName::parse(id).ok_or_else(|| format!("{id}: not an event's name"))?;
    let archive = event.archive();
    let mut out = archives_files(tree, |name| same_archive(name, &archive));
    let st = u32::from(event.stage);
    out.links.push(link(
        Kind::Stage,
        st.to_string(),
        format!("Stage st{st:04}"),
    ));
    let found_event = match read_res::<EventParam>(records, ddon_client::event_list::EVENT_LIST) {
        Some(EventParam::V18(body)) => body
            .records
            .iter()
            .find(|r| r.stage == event.stage && r.ev_no == event.number)
            .map(|r| (r.type_, r.flag, r.quest_id)),
        Some(EventParam::V9(body)) => body
            .records
            .iter()
            .find(|r| r.stage == event.stage && r.ev_no == event.number)
            .map(|r| (r.type_, r.flag, r.quest_id)),
        Some(EventParam::Unknown { .. }) | None => None,
    };
    if let Some((type_, flag, q)) = found_event {
        out.details.push(format!(
            "type {type_}, flag 0x{flag:x}, stage st{st:04}, quest {q}"
        ));
        if q != 0 {
            out.links.push(link(
                Kind::Quest,
                format!("{q:08}"),
                format!("Quest q{q:08}"),
            ));
        }
    }
    let gmd_slashed = format!(
        "ui/00_message/event/st{:04}/ev{:03}",
        event.stage, event.number
    );
    let gmd_path = format!(
        "{}/{}.gmd",
        strip_suffix_ignore_ascii_case(&archive, ".arc"),
        gmd_slashed
    );
    if let Some(bytes) = records.file(&gmd_path)
        && let Some((count, sample)) = summarize_gmd(&bytes, 3)
    {
        out.details
            .push(format!("Dialogue ({count} lines): {}", sample.join(" | ")));
    } else {
        push_gmd_holder(
            records,
            &gmd_slashed.replace('/', "\\"),
            3,
            &mut out.details,
        );
    }
    Ok(out)
}

fn deps_files(records: &Records, tree: &Tree, object: &Object) -> Files {
    let cls = if object.kind == Kind::Scene {
        "rScenario"
    } else {
        Gui::CLASS
    };
    let root =
        find_entry(tree, &object.id, Some(cls)).or_else(|| find_entry(tree, &object.id, None));
    let Some(at) = root else {
        return summed(vec![file(&object.id, None)]);
    };
    let entry = &tree.entries[at];
    let mut files = vec![file(&object.id, Some(at))];
    if let Some(type_id) = type_id_of_class(entry.class).filter(|&id| names_references(id)) {
        let mut resolver = records.resolver();
        if let Some(archives) = &mut resolver.archives {
            archives.own = entry
                .archive
                .and_then(|i| tree.archives.get(i))
                .map(String::as_str);
        }
        let key = ResourceKey::Path {
            type_id,
            path: entry.path.clone(),
        };
        let reading = Reading {
            layout: Layout::Pc,
            effect: None,
            objects: None,
        };
        files.extend(tree_files(tree, &resolver.tree(&key, &reading)).files);
    }
    summed(files)
}
