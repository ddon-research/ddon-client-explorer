//! The files of a game object: stage, map, quest, item, NPC look, dialog, enemy, event, scene,
//! and screen dependency resolution.

use super::archived::{ArchiveLists, same_archive};
use super::{
    CYCLE_QUEST_INFO, Kind, Object, QUEST_SEQUENCE, TALK_FOLDER, append_stage_extras, read_gmd,
    summarize_gmd, warp_location_count,
};
use crate::{content::Records, field_map, tree::Tree};
use ddon_client::core::{JAMCRC, Resource};
use ddon_client::deps::{Reading, ResourceKey, names_references};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enrich::{ITEM_INFO, ITEM_LIST};
use ddon_client::framed::{CycleQuestInfo, QuestMarkerInfo};
use ddon_client::index::{StageTree, stage_tree};
use ddon_client::resolve::{Node, Origin};
use ddon_client::tbl2::{
    CraftCapPass, CraftQuality, EmBaseInfoSv, EventParam, HumanEnemyParam, NamedParam,
    QuestSequenceList, WeaponResTable,
};
use ddon_client::{
    Layout, archive_list::ArchiveListArray, char_param_enemy::CharParamEnemy, enemy,
    event_list::EventName, gui::Gui, gui_message::GuiMessage, item_list::ItemList,
    quest_text::QuestText, shader::Effect,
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
        Kind::Quest => Ok(quest_files(records, tree, &object.id)),
        Kind::Item => item_files(records, tree, &object.id),
        Kind::Npc => npc_files(records, tree, &object.id, None).map(|(_, _, f)| f),
        Kind::Dialog => dialog_files(records, tree, &object.id),
        Kind::Enemy => enemy_files(records, tree, &object.id),
        Kind::Event => event_files(records, tree, &object.id),
        Kind::Scene | Kind::Gui => Ok(deps_files(records, tree, object)),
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
    let looks = ddon_export::npc::looks(&records.index, npc_id);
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
    .map_err(|e| e.0)?;
    let mut files = vec![file(
        format!("look n{npc_id:04}_{chosen:02}.ned"),
        entry_of(tree, &res.tree.origin),
    )];
    files.extend(tree_files(tree, &res.tree).files);
    let mut out = summed(files);
    out.details = res.notes;
    Ok((looks, chosen, out))
}

/// The dependency tree of the stage numbered `id`.
///
/// # Errors
///
/// Refused if `id` is not numeric or the stage dependency tree fails to resolve.
pub fn stage(records: &Records, effect: Option<&Effect>, id: &str) -> Result<StageTree, String> {
    let number: u32 = id
        .parse()
        .map_err(|_| format!("{id}: not a stage's number"))?;
    let resolver = records.resolver();
    let archives = resolver
        .archives
        .ok_or_else(|| "the client has no archives".to_owned())?;
    stage_tree(archives, resolver.native, effect, number)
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

fn file(label: impl Into<String>, entry: Option<usize>) -> File {
    File {
        label: label.into(),
        entry,
    }
}

fn link(kind: Kind, id: String, label: String) -> ObjectLink {
    ObjectLink { kind, id, label }
}

fn read_res<T: Resource>(records: &Records, path: &str) -> Option<T> {
    T::read(&records.file(path)?, Layout::Pc).ok()
}

pub(super) fn find_entry(tree: &Tree, path: &str, class: Option<&str>) -> Option<usize> {
    tree.entries.iter().position(|e| {
        (e.path.replace('\\', "/") == path || e.slashed() == path)
            && class.is_none_or(|c| e.class == c)
    })
}

fn push_entry(files: &mut Vec<File>, tree: &Tree, label: String, path: &str, cls: Option<&str>) {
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
    let mut out = tree_files(tree, &stage.tree);
    let Ok(stage_no) = id.parse::<u32>() else {
        return Ok(out);
    };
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
    Ok(out)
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
    let items = list
        .items()
        .ok_or_else(|| "rItemList has no layout here".to_owned())?;
    let item = items
        .iter()
        .find(|row| row.item_id == item_id)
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
    if let Some(info_bytes) = records.file(ITEM_INFO) {
        let idx = find_entry(
            tree,
            "ui/00_message/common/item_info",
            Some(GuiMessage::CLASS),
        );
        files.push(file(ITEM_INFO, idx));
        if let Some(msgs) = read_gmd(&info_bytes)
            && let Some(desc) = usize::try_from(item.name_id).ok().and_then(|i| msgs.get(i))
        {
            let clean = desc.replace("\r\n", " ").replace('\n', " ");
            if !clean.is_empty() {
                details.push(format!("Description: {clean}"));
            }
        }
    }
    let icon_path = format!("ui/00_common/Item/icon_item{:06}_ID", item.icon_no);
    let icon_entry = find_entry(tree, &icon_path, None)
        .or_else(|| find_entry(tree, "ui/00_common/icon_item_ID", None));
    files.push(file(format!("icon {icon_path}.tex"), icon_entry));
    item_equipment(records, tree, &list, item_id, &mut files, &mut details);
    item_craft(records, tree, item_id, &mut files, &mut details);

    let mut out = summed(files);
    out.details = details;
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

fn item_craft(
    records: &Records,
    tree: &Tree,
    item_id: u32,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
) {
    let cqr_path = "game_common/craft/craft_quality.cqr";
    let Some(CraftQuality::V1(cqr)) = read_res(records, cqr_path) else {
        return;
    };
    let mut any = false;
    for row in cqr.records.iter().filter(|r| r.item_no == item_id) {
        any = true;
        details.push(format!(
            "Craft quality: lv {}, bonus {}, rank limit {}",
            row.lv, row.bonus, row.rank_limit
        ));
    }
    if any {
        files.push(file(
            cqr_path,
            find_entry(tree, "craft/craft_quality", Some(CraftQuality::CLASS)),
        ));
        files.push(file(
            "craft_common/craft/craf_cap.ccp",
            find_entry(tree, "craft/craf_cap", Some(CraftCapPass::CLASS)),
        ));
    }
}

fn quest_files(records: &Records, tree: &Tree, id: &str) -> Files {
    if let Some(rest) = id.strip_prefix("qci_") {
        return cycle_quest_files(records, tree, rest);
    }
    let folder = format!("quest/q{id}");
    let raw = archives_files(tree, |a| {
        a == format!("{folder}.arc") || a.starts_with(&format!("{folder}/"))
    });
    let (mut files, mut details) = (Vec::new(), Vec::new());
    let (mut stages, mut npcs) = (BTreeSet::new(), BTreeSet::new());
    if let Ok(qst_id) = id.parse::<u32>()
        && let Some(QuestSequenceList::V256(qsq)) = read_res(records, QUEST_SEQUENCE)
    {
        let seqs: Vec<_> = qsq
            .records
            .iter()
            .filter(|r| r.qst_id == qst_id)
            .map(|r| r.seq_no)
            .collect();
        if !seqs.is_empty() {
            details.push(format!("QuestSequence (qsq): {seqs:?}"));
            let idx = find_entry(tree, "quest/QuestSequence", Some(QuestSequenceList::CLASS));
            files.push(file(format!("QuestSequence: {QUEST_SEQUENCE}"), idx));
        }
    }
    for f in raw.files {
        files.push(quest_entry_file(
            records,
            tree,
            f,
            &mut details,
            &mut stages,
            &mut npcs,
        ));
    }
    if let Some(bytes) = records.file(&format!(
        "quest/q{id}/ui/00_message/quest_info/q{id}_00.gmd"
    )) && let Some((count, sample)) = summarize_gmd(&bytes, 2)
    {
        details.push(format!(
            "quest_info ({count} lines): {}",
            sample.join(" | ")
        ));
    }
    let mut out = summed(files);
    out.details = details;
    let st_links = stages
        .into_iter()
        .map(|s| link(Kind::Stage, s.to_string(), format!("Stage st{s:04}")));
    let npc_links = npcs
        .into_iter()
        .map(|n| link(Kind::Npc, n.to_string(), format!("NPC n{n:04}")));
    out.links.extend(st_links.chain(npc_links));
    out
}

fn quest_entry_file(
    records: &Records,
    tree: &Tree,
    raw_file: File,
    details: &mut Vec<String>,
    stages: &mut BTreeSet<u32>,
    npcs: &mut BTreeSet<u32>,
) -> File {
    let Some(entry) = raw_file.entry.and_then(|at| tree.entries.get(at)) else {
        return raw_file;
    };
    let path_for = |arc: usize| {
        tree.archives
            .get(arc)
            .map(|a| format!("{}/{}", a.trim_end_matches(".arc"), raw_file.label))
    };
    let label = match entry.class {
        "rQuestList" => {
            if let Some((_, st)) = entry.path.rsplit_once("_st")
                && let Ok(st_no) = st.parse::<u32>()
            {
                stages.insert(st_no);
            }
            format!("QuestList: {}", raw_file.label)
        }
        "rQuestMarkerInfo" => {
            if let Some(p) = entry.archive.and_then(path_for)
                && let Some(QuestMarkerInfo::V1(qmi)) = read_res(records, &p)
            {
                stages.insert(qmi.stage_no);
                details.push(format!(
                    "QuestMarkerInfo (st{:04}): {} markers",
                    qmi.stage_no,
                    qmi.info_list.0.len()
                ));
            }
            format!("QuestMarkerInfo: {}", raw_file.label)
        }
        "rQuestTextData" => {
            if let Some(p) = entry.archive.and_then(path_for)
                && let Some(QuestText::V2(qtd)) = read_res(records, &p)
            {
                details.push(format!("QuestText (qtd): {} text entries", qtd.texts.len()));
            }
            format!("QuestText: {}", raw_file.label)
        }
        _ => {
            if let Some(tail) = raw_file.label.split("/npc/n").nth(1)
                && let Some(npc_id) = tail.get(..4).and_then(|s| s.parse::<u32>().ok())
            {
                npcs.insert(npc_id);
            }
            raw_file.label
        }
    };
    file(label, raw_file.entry)
}

fn cycle_quest_files(records: &Records, tree: &Tree, rest: &str) -> Files {
    let mut out = archives_files(tree, |a| a == format!("quest/qci_{rest}.arc"));
    let cqi = "ui/00_param/cycle_quest/cycle_quest_info";
    push_entry(
        &mut out.files,
        tree,
        CYCLE_QUEST_INFO.to_owned(),
        cqi,
        Some(CycleQuestInfo::CLASS),
    );
    if let Some((c_s, s_s)) = rest.split_once('_')
        && let (Ok(cno), Ok(sno)) = (c_s.parse::<u32>(), s_s.parse::<u32>())
        && let Some(CycleQuestInfo::V2(info)) = read_res(records, CYCLE_QUEST_INFO)
        && let Some(row) = info
            .cycle_quest_info
            .0
            .iter()
            .find(|r| r.cycle_no == cno && r.cycle_sub_no == sno)
    {
        out.details.push(format!(
            "Cycle {cno}-{sno}: situations {}",
            row.situation_info.0.len()
        ));
        if row.gather_stage_no != 0 {
            let s = row.gather_stage_no;
            out.links
                .push(link(Kind::Stage, s.to_string(), format!("Stage st{s:04}")));
        }
        if row.gather_npc_id != 0 {
            let n = row.gather_npc_id;
            out.links
                .push(link(Kind::Npc, n.to_string(), format!("NPC n{n:04}")));
        }
    }
    out.recount();
    out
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
            .filter(|(_, e)| e.archive == arc && e.path.replace('\\', "/") == id)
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
        .filter(|e| e.path == path)
        .filter_map(|e| e.archive)
        .collect();
    if arcs.is_empty() {
        return Err(format!("{path} is not in the client"));
    }
    let mut out = archives_files(tree, |name| arcs.iter().any(|&i| tree.archives[i] == name));
    push_gmd_holder(records, &path, 3, &mut out.details);
    Ok(out)
}

fn enemy_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let number = id
        .strip_prefix("0x")
        .and_then(|d| u32::from_str_radix(d, 16).ok())
        .ok_or_else(|| format!("{id}: not an enemy's id"))?;
    let name = enemy::archive_name(number);
    let key = ResourceKey::of_class(ArchiveListArray::CLASS, &ArchiveLists::list_path(&name))
        .ok_or_else(|| format!("{} has no DTI id", ArchiveListArray::CLASS))?;
    let origin_entry = records
        .resolver()
        .lookup(&key)
        .origin
        .as_ref()
        .and_then(|o| entry_of(tree, o));
    let mut files = vec![file(format!("archive list {key}"), origin_entry)];
    let tagged = ArchiveLists::new(records).archive(&name)?;
    for res in tagged.nodes.iter().map(|node| {
        let kind = enemy::RESOURCE_NAMES
            .iter()
            .position(|e| JAMCRC.checksum(e.as_bytes()) == node.search_id);
        enemy::Resource { kind, node: *node }
    }) {
        let holders = records.index.holders_of_key(ResPathId(res.node.res_id));
        let held = holders
            .iter()
            .find(|h| same_archive(records.index.archive_of(h), &tagged.arc_path));
        let label = held.map_or_else(
            || format!("{} 0x{:016x}", res.name(), res.node.res_id),
            |h| format!("{} {}", res.name(), h.info.path_text()),
        );
        let entry = held.and_then(|h| tree.record(records.index.archive_of(h), h.record));
        files.push(file(label, entry));
    }
    let mut details = Vec::new();
    append_enemy_params(records, tree, number, &name, &mut files, &mut details);
    let mut out = summed(files);
    out.details = details;
    Ok(out)
}

fn append_enemy_params(
    records: &Records,
    tree: &Tree,
    number: u32,
    name: &str,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
) {
    let stem = format!("em{number:06x}");
    let cpe = format!("obj/em/{stem}/params/{stem}");
    let hme = format!("obj/hmem/{stem}/params/{stem}");
    let ebi_path = "obj/em/emParams/emBaseInfo";
    for (lbl, p, cls) in [
        (
            format!("char_param_enemy {cpe}.cpe"),
            cpe.as_str(),
            CharParamEnemy::CLASS,
        ),
        (
            format!("human_enemy_param {hme}.hmeparam"),
            hme.as_str(),
            HumanEnemyParam::CLASS,
        ),
        (
            "em_base_info_sv emBaseInfo.ebi_sv".to_owned(),
            ebi_path,
            EmBaseInfoSv::CLASS,
        ),
        (
            "named_param named_param.ndp".to_owned(),
            "param/named_param",
            NamedParam::CLASS,
        ),
    ] {
        push_entry(files, tree, lbl, p, Some(cls));
    }
    if let Some(CharParamEnemy::V10(cp)) = read_res(records, &format!("{name}/{cpe}.cpe")) {
        details.push(format!(
            "char_param_enemy: atk {}/{}, def {}, scale {}",
            cp.enemy.attack_base_phys.0,
            cp.enemy.attack_base_magic.0,
            cp.enemy.defence_base_phys.0,
            cp.scale_disp_gui.0
        ));
    }
    if let Some(HumanEnemyParam::V10(h)) = read_res(records, &format!("{name}/{hme}.hmeparam")) {
        details.push(format!("human_enemy_param: {} records", h.records.len()));
    }
    if let Some(EmBaseInfoSv::V8(ebi)) = read_res(records, &format!("em_common/{ebi_path}.ebi_sv"))
        && let Some(r) = ebi.records.iter().find(|r| r.enemy_id == number)
    {
        details.push(format!("em_base_info_sv: category {}", r.em_category));
    }
    if let Some(NamedParam::V5(ndp)) = read_res(records, "game_common/param/named_param.ndp") {
        let n = ndp.records.iter().filter(|r| r.id == number).count();
        if n > 0 {
            details.push(format!("named_param: {n} matching rows"));
        }
    }
}

fn event_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let event = EventName::parse(id).ok_or_else(|| format!("{id}: not an event's name"))?;
    let archive = event.archive();
    let mut out = archives_files(tree, |name| name == archive);
    let st = u32::from(event.stage);
    out.links.push(link(
        Kind::Stage,
        st.to_string(),
        format!("Stage st{st:04}"),
    ));
    if let Some(EventParam::V18(body)) = read_res(records, ddon_client::event_list::EVENT_LIST)
        && let Some(r) = body
            .records
            .iter()
            .find(|r| r.stage == event.stage && r.ev_no == event.number)
    {
        let q = r.quest_id;
        out.details.push(format!(
            "type {}, flag 0x{:x}, stage st{st:04}, quest {q}",
            r.type_, r.flag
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
    let gmd_path = format!("{}/{}.gmd", archive.trim_end_matches(".arc"), gmd_slashed);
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
        "rScene"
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
