//! The stage classes: their files are counted by version status, the layouts and adjoin lists
//! (whose PS4 layout is the PC's) cross to the PS4 and back, and every collision mesh writes
//! back byte for byte with its derived ranges left out.

use crate::support::{FamilyInfo, Stripped, every_file_writes_back_stripped};
use ddon_schema::Layout;
use ddon_schema::collision::{Collision, CollisionVersion};
use ddon_schema::core::Resource;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &[
        "rCollision",
        "rLayout",
        "rObjCollision",
        "rStageAdjoinList",
        "rZone",
    ],
    same_crossed: &["rLayout", "rStageAdjoinList"],
    ..FamilyInfo::NONE
};

/// Each class whose ranges derive from the rest of the model, with its file's model written
/// with those left out.
const STRIPPED: [(&str, Stripped); 1] = [(Collision::CLASS, |bytes| {
    let Ok(mut collision) = Collision::read(bytes, Layout::Pc) else {
        return None;
    };
    let CollisionVersion::V2011120600(mesh) = &mut collision.version else {
        return None;
    };
    for part in &mut mesh.parts {
        part.leaf_index = None;
        part.triangle_index = None;
        part.vertex_index = None;
    }
    Some(collision.write(Layout::Pc))
})];

#[test]
fn every_ranged_file_writes_back_without_its_derived_fields() {
    every_file_writes_back_stripped(&STRIPPED);
}
