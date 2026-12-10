//! Motion list (`.lmt`) archive discovery for humanoid and enemy-backed NPCs.

use super::NpcError;
use super::enemy_backing::{enemy_for_npc, read_enemy_tag, same_archive};
use super::look::looks;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enemy::{self as enemy_schema, MOTIONS};
use ddon_client::index::{ArchiveIndex, ByteSource};
use ddon_client::motion_list::MotionList;
use std::collections::BTreeSet;

/// A motion list (`.lmt`) entry applicable to an NPC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcMotionEntry {
    /// The archive holding the motion list (e.g. `"npc/npc_co_full.arc"`).
    pub archive: String,
    /// The resource path inside the client (e.g. `"obj\\np\\np400000\\motion\\np400000_co\\np400000_co"`).
    pub path: String,
    /// Short display stem (e.g. `"np400000_co"`).
    pub label: String,
}

/// Discovers ordered `.lmt` (`rMotionList`) candidate entries applicable to NPC `id`.
///
/// For enemy-backed NPCs (`mUnitType == 3` with no `.ned` look), returns the motion lists
/// referenced by the enemy's archive list tag in resource order. For humanoid NPCs, returns
/// NPC-specific `.lmt` entries first, followed by shared `np400000` NPC motions and `pl000000`
/// player skeleton motions.
pub fn motions_for_npc(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<Vec<NpcMotionEntry>, NpcError> {
    motions_for_npc_inner(index, source, cipher, layout, id).map_err(NpcError)
}

fn motions_for_npc_inner(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<Vec<NpcMotionEntry>, String> {
    if looks(index, id).is_empty()
        && let Some(target) = enemy_for_npc(index, source, cipher, layout, id)?
    {
        return enemy_motions(index, source, cipher, layout, target.enemy_id);
    }
    Ok(humanoid_motions(index, id))
}

fn enemy_motions(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    enemy_id: u32,
) -> Result<Vec<NpcMotionEntry>, String> {
    let (_, list, tag, arc_path) = read_enemy_tag(index, source, cipher, layout, enemy_id)?;
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for resource in enemy_schema::resources(&list, &tag) {
        let Some(kind) = resource.kind else {
            continue;
        };
        if !MOTIONS.contains(&kind) {
            continue;
        }
        let res_id = ResPathId(resource.node.res_id);
        for holder in index.holders_of_key(res_id) {
            let archive = index.archive_of(holder);
            if !same_archive(archive, &arc_path) {
                continue;
            }
            let path = holder.info.path_text();
            if seen.insert(path.to_ascii_lowercase()) {
                entries.push(entry(archive, path));
            }
        }
    }
    Ok(entries)
}

fn humanoid_motions(index: &ArchiveIndex, id: u32) -> Vec<NpcMotionEntry> {
    let Some(type_id) = type_id_of_class(MotionList::CLASS) else {
        return Vec::new();
    };
    let npc_arc = format!("npc/n{id:04}.arc");
    let npc_seg = format!("\\n{id:04}\\");
    let mut specific = Vec::new();
    let mut shared_npc = Vec::new();
    let mut shared_player = Vec::new();

    for holder in index.entries().filter(|h| h.info.type_id == type_id) {
        let archive = index.archive_of(holder);
        let path = holder.info.path_text();
        let lower_path = path.to_ascii_lowercase();
        let lower_arc = archive.replace('\\', "/").to_ascii_lowercase();
        if lower_arc == npc_arc || lower_path.contains(&npc_seg) {
            specific.push(entry(archive, path));
        } else if lower_path.starts_with("obj\\np\\np400000\\motion\\")
            && !lower_path.contains("\\motion\\s2\\")
        {
            shared_npc.push(entry(archive, path));
        } else if lower_path.starts_with("obj\\pl\\pl000000\\motion\\") {
            shared_player.push(entry(archive, path));
        }
    }

    specific.sort_by(|a, b| (&a.path, &a.archive).cmp(&(&b.path, &b.archive)));
    shared_npc.sort_by_key(shared_npc_sort_key);
    shared_player.sort_by_key(shared_player_sort_key);

    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for item in specific.into_iter().chain(shared_npc).chain(shared_player) {
        if seen.insert(item.path.to_ascii_lowercase()) {
            out.push(item);
        }
    }
    out
}

fn shared_npc_sort_key(item: &NpcMotionEntry) -> (u8, String, String) {
    let lower_path = item.path.to_ascii_lowercase();
    let lower_arc = item.archive.to_ascii_lowercase();
    let rank = if lower_path.ends_with("\\np400000_co") {
        0
    } else if lower_arc.contains("npc_co_full") {
        1
    } else if lower_arc.contains("npc_co_fsm") {
        2
    } else if lower_arc.contains("npc_common") {
        3
    } else if lower_arc.contains("npc_ex_mot") {
        4
    } else {
        5
    };
    (rank, lower_path, lower_arc)
}

fn shared_player_sort_key(item: &NpcMotionEntry) -> (u8, String, String) {
    let lower_path = item.path.to_ascii_lowercase();
    let rank = if lower_path.ends_with("\\m0000_co") {
        0
    } else if lower_path.ends_with("\\m0000_emo") {
        1
    } else {
        2
    };
    (rank, lower_path, item.archive.to_ascii_lowercase())
}

fn entry(archive: &str, path: String) -> NpcMotionEntry {
    let label = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned();
    NpcMotionEntry {
        archive: archive.to_owned(),
        path,
        label,
    }
}
