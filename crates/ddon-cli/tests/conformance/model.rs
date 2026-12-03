//! The model classes: their files are counted by version status, the tiny chains (whose PS4
//! layout is the PC's) cross to the PS4 and back, and every model writes back byte for byte
//! with its derived totals left out.

use crate::support::{FamilyInfo, Stripped, every_file_writes_back_stripped};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rCnsTinyChain", "rDDOModelMontage", "rMaterial", "rModel"],
    same_crossed: &["rCnsTinyChain"],
    ..FamilyInfo::NONE
};

/// Each class whose totals derive from the rest of the model, with its file's model written
/// with those left out.
const STRIPPED: [(&str, Stripped); 1] = [(ModelFile::CLASS, |bytes| {
    let Ok(ModelFile::V210(mut model)) = ModelFile::read(bytes, Layout::Pc) else {
        return None;
    };
    model.vertex_num = None;
    model.polygon_num = None;
    Some(ModelFile::V210(model).write(Layout::Pc))
})];

#[test]
fn every_ranged_file_writes_back_without_its_derived_fields() {
    every_file_writes_back_stripped(&STRIPPED);
}
