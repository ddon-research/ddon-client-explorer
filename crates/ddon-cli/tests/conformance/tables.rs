//! The classes of leading record tables (rArchiveListArray, rRigidBody, rSoundDirectionalSet,
//! rSoundCurveSet): their files are counted by version status, and an object's archive is
//! named through the archive lists.

use crate::support::{FamilyInfo, shown, walked};
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveListArray, tag_id, target_tag_no};
use ddon_client::core::Resource;

// The four classes, counted by version status.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &[
        "rArchiveListArray",
        "rRigidBody",
        "rSoundDirectionalSet",
        "rSoundCurveSet",
    ],
    ..FamilyInfo::NONE
};

/// The objects whose archives the lists name, each its `om` name.
const OBJECTS: [&str; 2] = ["om522750", "om502092"];

#[test]
fn an_object_s_archive_is_named_by_its_archive_list() {
    let Some((rom, _)) = walked() else {
        return;
    };
    for object in OBJECTS {
        let tag = tag_id(object);
        let path = rom.join(format!("ala/ala/{:02x}.ala", target_tag_no(tag)));
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("conformance: tables: {object}: unavailable, no {}", path.display());
            continue;
        };
        let model = ArchiveListArray::read(&bytes, Layout::Pc).expect("the list reads");
        let list = model.list().expect("a version 11 list");
        let Some(found) = list.tag(tag) else {
            eprintln!(
                "conformance: tables: {object}: tag {tag:#010x} not in {} ({} tags)",
                shown(&path, &rom),
                list.tags.len()
            );
            continue;
        };
        let arc_path = list
            .arc_path(found)
            .expect("the path is a string")
            .expect("the tag names a path");
        eprintln!(
            "conformance: tables: {object}: tag {tag:#010x} in {} ({} tags): {}, group {}, \
             type {}, {} nodes",
            shown(&path, &rom),
            list.tags.len(),
            String::from_utf8_lossy(arc_path.as_bytes()),
            found.group,
            found.kind,
            found.node_num
        );
    }
}
