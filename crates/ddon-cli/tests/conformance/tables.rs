//! The classes of leading record tables (rArchiveListArray, rRigidBody, rSoundDirectionalSet,
//! rSoundCurveSet): their files are counted by version status, and an object's archive is
//! named through the archive lists.

use crate::support::{FamilyInfo, rom, shown};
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
    let Some(rom) = rom() else {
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

#[test]
fn a_float_table_and_the_language_converter_give_their_records_and_write_back() {
    use ddon_client::free_f32_tbl::FreeF32Tbl;
    use ddon_client::language_res_id::LanguageResIdConverter;
    let Some(rom) = rom() else {
        return;
    };
    let bytes = std::fs::read(rom.join("game_common/pw/pw_info.f2p")).expect("reads");
    let model = FreeF32Tbl::read(&bytes, Layout::Pc).expect("reads");
    let counts = match &model {
        FreeF32Tbl::V2(table) => Some((table.tags.0.len(), table.values.len())),
        FreeF32Tbl::Unknown { .. } => None,
    };
    // 92 tags over 120 floats.
    assert_eq!(counts, Some((92, 120)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = std::fs::read(rom.join("lng_jpn/lng/lng_jpn.lrc")).expect("reads");
    let model = LanguageResIdConverter::read(&bytes, Layout::Pc).expect("reads");
    let resources = match &model {
        LanguageResIdConverter::V1(converter) => converter.resources.len(),
        LanguageResIdConverter::Unknown { .. } => 0,
    };
    assert_eq!(resources, 33_717);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}
