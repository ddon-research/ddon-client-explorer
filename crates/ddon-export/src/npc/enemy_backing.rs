//! Enemy-backed NPC resolution (`rNpcLedgerList::cItem` with `mUnitType == 3`).

use super::NpcError;
use super::client::{Client, Found, fetch, resolver};
use super::look::{key, read, version};
use super::{Exported, ExportedPart, ResolvedLook};
use crate::enemy::{self, Source as EnemySource};
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveList, ArchiveListArray, ArchiveListTag};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::Edge;
use ddon_client::dti::ResPathId;
use ddon_client::enemy::{
    self as enemy_schema, BIT_MONTAGE, MATERIAL_CHANGE, MODEL, MONTAGE, MOTIONS, STATUS_CHANGE,
};
use ddon_client::index::{ArchiveIndex, ByteSource};
use ddon_client::npc_ledger_list::{Item, NpcLedgerList};
use ddon_client::resolve::{Node, Origin, Resolver};

const LEDGER: &str = "etc\\npc\\npc";

/// `mUnitType` value for NPCs rendered by an enemy archive (`EM%06X`).
pub(super) const UNIT_TYPE_ENEMY: u8 = 3;

/// Reads the NPC ledger (`etc\npc\npc`) and returns the item for `id`, if present.
pub(super) fn ledger_item(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<Option<(Found, Item)>, NpcError> {
    let res = resolver(index, source, cipher, None);
    let ledger_key = key("rNpcLedgerList", LEDGER)?;
    let ledger = fetch(
        &res,
        index,
        &Edge::Palette {
            kind: "ledger".to_owned(),
        },
        &ledger_key,
    )?;
    let found = match read::<NpcLedgerList>(&ledger, layout)? {
        NpcLedgerList::V6(list) | NpcLedgerList::V4(list) => {
            list.items.0.into_iter().find(|item| item.npc_id == id)
        }
        NpcLedgerList::Unknown { .. } => return Err(version(&ledger)),
    };
    Ok(found.map(|item| (ledger, item)))
}

pub(super) struct EnemyTarget {
    pub(super) ledger: Found,
    pub(super) enemy_id: u32,
}

/// Returns `(ledger_file, enemy_id)` when NPC `id` uses `mUnitType == 3`.
pub(super) fn enemy_for_npc(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<Option<EnemyTarget>, NpcError> {
    let Some((ledger, item)) = ledger_item(index, source, cipher, layout, id)? else {
        return Ok(None);
    };
    if item.unit_type == UNIT_TYPE_ENEMY {
        Ok(Some(EnemyTarget {
            ledger,
            enemy_id: item.unit_type_param,
        }))
    } else {
        Ok(None)
    }
}

pub(super) fn inspect_enemy_look(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
    look: u32,
    target: &EnemyTarget,
) -> Result<ResolvedLook, NpcError> {
    let enemy_id = target.enemy_id;
    let enemy_name = enemy_schema::archive_name(enemy_id);
    let summary = enemy::inspect(index, source, cipher, layout, enemy_id)?;
    if look >= summary.spawn_count {
        return Err(NpcError::EnemyLookOutOfRange {
            id,
            look,
            enemy_name,
            spawn_count: summary.spawn_count,
        });
    }
    let (list_file, list, tag, arc_path) = read_enemy_tag(index, source, cipher, layout, enemy_id)?;
    let arc_file = format!("{arc_path}.arc");
    let own = resolver(index, source, cipher, Some(&arc_file));
    let mut children = vec![target.ledger.node()];
    children.extend(collect_enemy_nodes(index, &own, &list, &tag, &arc_path));
    children.sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
    let mut root = list_file.node();
    root.edge = None;
    root.children = children;
    Ok(ResolvedLook {
        name: format!("n{id:04}_{look:02}"),
        notes: vec![format!(
            "enemy {enemy_name} (0x{enemy_id:06x}), {} spawn look(s), {} motion list(s)",
            summary.spawn_count, summary.motion_lists
        )],
        tree: root,
    })
}

pub(super) fn export_enemy_look(
    client: &Client<'_>,
    id: u32,
    look: u32,
    target: &EnemyTarget,
) -> Result<Exported, NpcError> {
    let enemy_id = target.enemy_id;
    let enemy_name = enemy_schema::archive_name(enemy_id);
    let summary = enemy::inspect(
        client.index,
        client.source,
        client.cipher,
        client.layout,
        enemy_id,
    )?;
    if look >= summary.spawn_count {
        return Err(NpcError::EnemyLookOutOfRange {
            id,
            look,
            enemy_name,
            spawn_count: summary.spawn_count,
        });
    }
    let src = EnemySource {
        index: client.index,
        source: client.source,
        cipher: client.cipher,
        effect: client.effect,
        layout: client.layout,
    };
    let exported = enemy::export_model_only(&src, enemy_id, look)?;
    let name = format!("n{id:04}_{look:02}");
    let mut report = vec![format!(
        "inferred\t{name}\tenemy {} (0x{enemy_id:06x}) by mUnitType {UNIT_TYPE_ENEMY}, \
         mUnitTypeParam 0x{enemy_id:06x}",
        exported.name
    )];
    report.extend(exported.report);
    let mut notes = Vec::new();
    if let Some((applied, slots)) = exported.colours_applied {
        notes.push(format!("{applied} applied to material slots {slots:?}"));
    }
    let mut tree = exported.tree;
    tree.children.push(target.ledger.node());
    tree.children
        .sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
    Ok(Exported {
        name,
        scene: exported.scene,
        parts: vec![ExportedPart {
            label: exported.label,
            shown: exported.model_shown,
            drawn: exported.drawn,
            model: exported.model,
        }],
        report,
        notes,
        tree,
    })
}

pub(super) fn read_enemy_tag(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    enemy_id: u32,
) -> Result<(Found, ArchiveList, ArchiveListTag, String), NpcError> {
    let name = enemy_schema::archive_name(enemy_id);
    let tag_id = enemy_schema::tag(enemy_id);
    let list_path = enemy_schema::list_path(tag_id);
    let any = resolver(index, source, cipher, None);
    let list_key = key(ArchiveListArray::CLASS, &list_path)?;
    let list_file = fetch(&any, index, &Edge::ArchiveList, &list_key).map_err(|source| {
        NpcError::EnemyArchiveLookup {
            name: name.clone(),
            source: Box::new(source),
        }
    })?;
    let list = ArchiveListArray::read(&list_file.bytes, layout).map_err(|source| {
        NpcError::EnemyArchiveSchema {
            name: name.clone(),
            shown: list_file.shown.clone(),
            source,
        }
    })?;
    let list = list.list().ok_or_else(|| NpcError::EnemyArchiveVersion {
        name: name.clone(),
        shown: list_file.shown.clone(),
    })?;
    let tag = *list.tag(tag_id).ok_or_else(|| NpcError::MissingEnemyTag {
        name: name.clone(),
        shown: list_file.shown.clone(),
        tag_id,
    })?;
    let arc_path = list
        .arc_path(&tag)
        .map(|path| String::from_utf8_lossy(path.as_bytes()).into_owned())
        .ok_or(NpcError::MissingEnemyArchive { name, tag_id })?;
    Ok((list_file, list.clone(), tag, arc_path))
}

pub(super) fn same_archive(archive: &str, arc_path: &str) -> bool {
    let shown = archive.replace('\\', "/");
    shown.eq_ignore_ascii_case(&format!("{}.arc", arc_path.replace('\\', "/")))
}

fn collect_enemy_nodes(
    index: &ArchiveIndex,
    own: &Resolver<'_>,
    list: &ArchiveList,
    tag: &ArchiveListTag,
    arc_path: &str,
) -> Vec<Node> {
    let mut nodes = Vec::new();
    for resource in enemy_schema::resources(list, tag) {
        let edge = Edge::ListNode {
            name: resource.name(),
        };
        let id = ResPathId(resource.node.res_id);
        let key = ddon_client::deps::ResourceKey::Id(id);
        let wanted = resource.kind.is_some_and(|kind| {
            matches!(
                kind,
                MODEL | MATERIAL_CHANGE | MONTAGE | BIT_MONTAGE | STATUS_CHANGE
            ) || MOTIONS.contains(&kind)
        });
        let in_tag = index
            .holders_of_key(id)
            .iter()
            .any(|holder| same_archive(index.archive_of(holder), arc_path));
        if wanted
            && in_tag
            && let Ok(found) = fetch(own, index, &edge, &key)
        {
            nodes.push(found.node());
            continue;
        }
        let origin = if in_tag {
            own.locate(&key)
        } else {
            Origin::Absent {
                tried: vec![format!("the tag's archive {arc_path}.arc")],
                held_as: Vec::new(),
            }
        };
        nodes.push(Node {
            edge: Some(edge),
            key,
            origin,
            unreadable: None,
            not_applied: Vec::new(),
            children: Vec::new(),
        });
    }
    nodes
}
