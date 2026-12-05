//! The text classes: their files are counted by version status, and every message package
//! writes with its derived fields left out.

use crate::support::{FamilyInfo, format_of, shown, walked};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::gui_message::{GuiMessage, Package};
use std::path::PathBuf;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rGUIMessage", "rMsgSet", "rQuestTextData"],
    ..FamilyInfo::NONE
};

/// Every `.gmd` file's package, its hashes, flags, links and hash table left out for the writer
/// to compute, writes; those whose chains hold their keys in the writer's order write back
/// byte for byte.
#[test]
#[ignore = "milestone: every message package"]
fn every_message_package_writes_without_its_derived_fields() {
    use ddon_client_test::conformance::rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let gmd: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| format_of(path).is_some_and(|format| format.class == GuiMessage::CLASS))
        .collect();
    let strip = |package: &mut Package| {
        package.hash_table = None;
        for key in &mut package.indices {
            key.same_hash_different_name = None;
            key.hash_a = None;
            key.hash_b = None;
            key.link = None;
        }
    };
    let outcomes: Vec<Result<bool, String>> = gmd
        .par_iter()
        .map(|path| {
            let bytes = crate::support::read(path).expect("the file reads");
            let GuiMessage::V10302(mut package) =
                GuiMessage::read(&bytes, Layout::Pc).expect("the file read once already")
            else {
                return Ok(true);
            };
            strip(&mut package);
            GuiMessage::V10302(package)
                .write(Layout::Pc)
                .map(|written| written == bytes)
                .map_err(|error| format!("{}: {error}", shown(path, &rom)))
        })
        .collect();
    let same = outcomes
        .iter()
        .filter(|outcome| outcome == &&Ok(true))
        .count();
    let refused: Vec<&String> = outcomes
        .iter()
        .filter_map(|outcome| outcome.as_ref().err())
        .collect();
    eprintln!(
        "conformance: rGUIMessage without its derived fields: {} files, {same} byte for byte, {} refused",
        gmd.len(),
        refused.len()
    );
    assert!(refused.is_empty(), "{refused:#?}");
}
