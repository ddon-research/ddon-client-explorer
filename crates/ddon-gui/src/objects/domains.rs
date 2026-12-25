//! High-level game-domain catalogue and file resolvers: Equipment, Jobs & Skills, Effects,
//! Audio, Shops & Crafting, Areas/Spots/Warps, and Achievements/Emotes/Tutorials.

mod areas;
pub(crate) mod audio;
mod awards;
mod effects;
pub(crate) mod equipment;
mod jobs;
mod shop_craft;

use super::files::{File, Files, ObjectLink, file};
use super::{Catalogue, Kind, Object, named_by_number};
use crate::content::Records;
use crate::tree::{Entry, Tree};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui_message::GuiMessage;
use ddon_client::names::{Names, Space};
use ddon_client::stage_adjoin::StageAdjoinList;
use ddon_client::tbl2::WarpLocation;
use ddon_client::xfs::{TypedClass, TypedValues, TypedXfs, TypedXfsIndex};
use std::collections::{BTreeMap, BTreeSet};

/// Shared lookups used to populate the 7 high-level game domains in [`Kind::ALL`] order.
pub(crate) struct DomainContext<'a> {
    records: &'a Records,
    tree: &'a Tree,
    names: &'a Names,
    item_names: BTreeMap<u32, String>,
    job_names: BTreeMap<u32, String>,
}

impl<'a> DomainContext<'a> {
    pub(crate) fn new(records: &'a Records, tree: &'a Tree, names: &'a Names) -> Self {
        Self {
            records,
            tree,
            names,
            item_names: named_by_number(names, Space::Items),
            job_names: named_by_number(names, Space::Jobs),
        }
    }

    pub(crate) fn append_kind(&self, kind: Kind, catalogue: &mut Catalogue) {
        match kind {
            Kind::Equipment => equipment::append(
                self.records,
                self.tree,
                &self.item_names,
                &mut catalogue.objects,
                &mut catalogue.unread,
            ),
            Kind::JobSkill => jobs::append(
                self.records,
                self.tree,
                &self.job_names,
                &mut catalogue.objects,
                &mut catalogue.unread,
            ),
            Kind::Effect => effects::append(self.tree, &mut catalogue.objects),
            Kind::Audio => audio::append(self.tree, &mut catalogue.objects),
            Kind::ShopCraft => shop_craft::append(
                self.records,
                self.tree,
                &self.item_names,
                &mut catalogue.objects,
                &mut catalogue.unread,
            ),
            Kind::Area => {
                areas::append(self.records, self.tree, self.names, &mut catalogue.objects);
            }
            Kind::Achievement => awards::append(
                self.records,
                self.tree,
                &mut catalogue.objects,
                &mut catalogue.unread,
            ),
            _ => {}
        }
    }
}

/// Resolves files, details, and cross-links for an object of one of the 7 domain kinds.
pub(crate) fn files(records: &Records, tree: &Tree, object: &Object) -> Result<Files, String> {
    match object.kind {
        Kind::Equipment => equipment::files(records, tree, &object.id),
        Kind::JobSkill => jobs::files(records, tree, &object.id),
        Kind::Effect => effects::files(tree, &object.id),
        Kind::Audio => audio::files(tree, &object.id),
        Kind::ShopCraft => {
            let item_names = read_item_names(records, tree);
            shop_craft::files(records, tree, &item_names, &object.id)
        }
        Kind::Area => areas::files(records, tree, &object.id),
        Kind::Achievement => awards::files(records, tree, &object.id),
        _ => Err(format!("{:?}: not a domain object kind", object.kind)),
    }
}

pub(crate) fn read_item_names(records: &Records, tree: &Tree) -> BTreeMap<u32, String> {
    let mut map = BTreeMap::new();
    let Some(list) = super::files::read_res::<ddon_client::item_list::ItemList>(
        records,
        ddon_client::enrich::ITEM_LIST,
    ) else {
        return map;
    };
    let Some(items) = list.to_items() else {
        return map;
    };
    let msgs = super::ClientLookup(records, tree)
        .read_gmd_or_suffix(ddon_client::enrich::ITEM_NAMES, "/item_name.gmd");
    for item in items.iter() {
        if let Some(name) = usize::try_from(item.name_id)
            .ok()
            .and_then(|i| msgs.get(i))
            .filter(|s| !s.is_empty())
        {
            map.insert(item.item_id, name.clone());
        }
    }
    map
}

pub(crate) fn read_entry<T: Resource>(records: &Records, entry: &Entry) -> Option<T> {
    let bytes = records.read_held(&entry.held).ok()?;
    T::read(&bytes, Layout::Pc).ok()
}

pub(crate) fn entries_by_ext<'a>(tree: &'a Tree, ext: &str) -> Vec<(usize, &'a Entry)> {
    tree.entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.extension == ext)
        .collect()
}

pub(crate) fn find_by_suffix(tree: &Tree, suffix: &str, class: Option<&str>) -> Option<usize> {
    let lower = suffix.to_ascii_lowercase();
    tree.entries.iter().position(|entry| {
        entry.slashed().to_ascii_lowercase().ends_with(&lower)
            && class.is_none_or(|c| entry.class == c)
    })
}

pub(super) fn suffix_entry(
    tree: &Tree,
    suffix: &str,
    class: Option<&str>,
) -> Option<(String, usize)> {
    let idx = find_by_suffix(tree, suffix, class)?;
    Some((tree.entries[idx].slashed(), idx))
}

pub(crate) fn read_gmd_messages(records: &Records, entry: &Entry) -> Option<Vec<String>> {
    let bytes = records.read_held(&entry.held).ok()?;
    super::read_gmd(&bytes)
}

pub(crate) fn read_gmd_keyed(bytes: &[u8]) -> Option<(Vec<String>, BTreeMap<String, String>)> {
    let GuiMessage::V10302(package) = GuiMessage::read(bytes, Layout::Pc).ok()? else {
        return None;
    };
    let messages: Vec<String> = package
        .messages
        .iter()
        .map(|m| String::from_utf8_lossy(m.as_bytes()).into_owned())
        .collect();
    let mut keyed = BTreeMap::new();
    for idx in &package.indices {
        let key = String::from_utf8_lossy(idx.name.as_bytes()).into_owned();
        if let Some(msg) = usize::try_from(idx.index)
            .ok()
            .and_then(|i| messages.get(i))
        {
            keyed.entry(key).or_insert_with(|| msg.clone());
        }
    }
    Some((messages, keyed))
}

pub(super) fn push_archive_prefix(tree: &Tree, prefix: &str, files: &mut Vec<File>) {
    let lower_prefix = prefix.to_ascii_lowercase();
    let arcs: std::collections::BTreeSet<usize> = tree
        .archives
        .iter()
        .enumerate()
        .filter(|(_, name)| name.to_ascii_lowercase().starts_with(&lower_prefix))
        .map(|(i, _)| i)
        .collect();
    if arcs.is_empty() {
        return;
    }
    for (idx, entry) in tree.entries.iter().enumerate() {
        if entry.archive.is_some_and(|a| arcs.contains(&a)) {
            files.push(file(entry.slashed(), Some(idx)));
        }
    }
}

pub(crate) fn start_pos_info_list<'a>(index: &TypedXfsIndex<'a>) -> Option<&'a [TypedClass]> {
    let root = index.root()?;
    root.properties()
        .iter()
        .filter_map(|p| match p {
            TypedValues::Classes(v) => Some(v),
            _ => None,
        })
        .flatten()
        .filter_map(|l| index.resolve(l))
        .flat_map(|obj| obj.properties())
        .find_map(|sub| match sub {
            TypedValues::Classes(v) if !v.is_empty() => Some(v.as_slice()),
            _ => None,
        })
}

pub(crate) fn start_pos_count(graph: &TypedXfs) -> usize {
    start_pos_info_list(&graph.index()).map_or(0, <[TypedClass]>::len)
}

pub(crate) fn adjoin_summary(sal: &StageAdjoinList) -> (usize, usize, BTreeSet<u32>) {
    let mut dests = BTreeSet::new();
    match sal {
        StageAdjoinList::V4(list) => {
            for a in &list.adjoins.0 {
                dests.insert(u32::from(a.destination_stage_no));
            }
            (list.adjoins.0.len(), list.jump_positions.0.len(), dests)
        }
        StageAdjoinList::V3(list) => {
            let mut jumps = 0;
            for a in &list.adjoins.0 {
                jumps += a.jump_positions.0.len();
                if let Ok(dest) = u32::try_from(a.destination_stage_no) {
                    dests.insert(dest);
                }
            }
            (list.adjoins.0.len(), jumps, dests)
        }
        StageAdjoinList::V2(list) => {
            let mut jumps = 0;
            for a in &list.adjoins.0 {
                jumps += a.jump_positions.0.len();
                if let Ok(dest) = u32::try_from(a.destination_stage_no) {
                    dests.insert(dest);
                }
            }
            (list.adjoins.0.len(), jumps, dests)
        }
        StageAdjoinList::Unknown { .. } => (0, 0, dests),
    }
}

pub(crate) fn append_stage_extras(
    records: &Records,
    tree: &Tree,
    stage_no: u32,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
    links: &mut Vec<ObjectLink>,
) {
    let own = format!("stage/st{stage_no:04}/st{stage_no:04}.arc");
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(&own);
    }
    let etc = format!("scr\\st{stage_no:04}\\etc\\st{stage_no:04}");
    if let Some(k) =
        ddon_client::deps::ResourceKey::of_class(ddon_client::xfs::StartPos::CLASS, &etc)
        && let Ok(bytes) = resolver.lookup(&k).bytes
        && let Ok(ddon_client::xfs::StartPos::V15(g)) =
            ddon_client::xfs::StartPos::read(&bytes, Layout::Pc)
    {
        details.push(format!(
            "Start positions (rStartPos): {}",
            start_pos_count(&g)
        ));
    }
    if let Some(k) = ddon_client::deps::ResourceKey::of_class(StageAdjoinList::CLASS, &etc) {
        let lookup = resolver.lookup(&k);
        let entry = lookup
            .origin
            .as_ref()
            .and_then(|o| super::entry_of(tree, o));
        if let Ok(bytes) = lookup.bytes
            && let Ok(sal) = StageAdjoinList::read(&bytes, Layout::Pc)
        {
            let (routes, jumps, dests) = adjoin_summary(&sal);
            details.push(format!(
                "Stage adjoins (rStageAdjoinList): {routes} routes, {jumps} jumps"
            ));
            for dest in dests {
                links.push(ObjectLink {
                    kind: Kind::Stage,
                    id: dest.to_string(),
                    label: format!("Adjoin Stage st{dest:04}"),
                });
            }
        }
        if entry.is_some() && !files.iter().any(|f| f.entry == entry) {
            files.push(File {
                label: format!("adjoin {k}"),
                entry,
            });
        }
    }
    let warps = warp_location_count(records, stage_no);
    if warps > 0 {
        details.push(format!("Warp locations (rWarpLocation): {warps}"));
        for wal in [
            "ui/03_warp/warpLocationList",
            "ui/03_warp/lobbyWarpLocationList",
        ] {
            if let Some(idx) = super::files::find_entry(tree, wal, Some(WarpLocation::CLASS)) {
                files.push(File {
                    label: format!("warp {wal}.wal"),
                    entry: Some(idx),
                });
            }
        }
    }
}

pub(crate) fn warp_location_count(records: &Records, stage_no: u32) -> usize {
    let Ok(target) = i32::try_from(stage_no) else {
        return 0;
    };
    [
        "ui/gui_cmn/ui/03_warp/warpLocationList.wal",
        "ui/uGUIRimWarp/ui/03_warp/lobbyWarpLocationList.wal",
    ]
    .iter()
    .filter_map(|p| records.file(p))
    .filter_map(|bytes| match WarpLocation::read(&bytes, Layout::Pc).ok()? {
        WarpLocation::V352(t) => Some(t.records.iter().filter(|r| r.stage_no == target).count()),
        WarpLocation::V304(t) => Some(t.records.iter().filter(|r| r.stage_no == target).count()),
        WarpLocation::Unknown { .. } => None,
    })
    .sum()
}
