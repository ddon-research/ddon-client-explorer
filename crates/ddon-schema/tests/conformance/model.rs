//! The model classes: their files are counted by version status, the tiny chains (whose PS4
//! layout is the PC's) cross to the PS4 and back, and every model writes back byte for byte
//! with its derived totals left out and its joint table computed from its joints. A named deform weight map and a named swing model give
//! their buffers and write back.

use crate::support::{FamilyInfo, Stripped, every_file_writes_back_stripped, rom};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::deform_weight_map::DeformWeightMap;
use ddon_schema::model::ModelFile;
use ddon_schema::swing_model::{SwingModel, SwingVertices};

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &[
        "rCnsTinyChain",
        "rDDOModelMontage",
        "rDeformWeightMap",
        "rMaterial",
        "rModel",
        "rSwingModel",
    ],
    same_crossed: &["rCnsTinyChain", "rDeformWeightMap", "rSwingModel"],
    ..FamilyInfo::NONE
};

/// Each class whose totals derive from the rest of the model, with its file's model written
/// with those left out; a file of the known version that does not read is refused with its
/// reason, its joint table not the one its joints give among them.
const STRIPPED: [(&str, Stripped); 1] = [(ModelFile::CLASS, |bytes| {
    let mut model = match ModelFile::read(bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { .. }) => return None,
        Err(error) => return Some(Err(error)),
    };
    model.vertex_num = None;
    model.polygon_num = None;
    Some(ModelFile::V210(model).write(Layout::Pc))
})];

#[test]
fn every_ranged_file_writes_back_without_its_derived_fields() {
    every_file_writes_back_stripped(&STRIPPED);
}

#[test]
fn a_deform_weight_map_gives_its_levels_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "equip_preset_coordinate02/obj/ab/ab210020/model/ab210020_01.dwm";
    let bytes = crate::support::read(rom.join(file)).expect("reads");
    let model = DeformWeightMap::read(&bytes, Layout::Pc).expect("reads");
    let levels: Vec<_> = match &model {
        DeformWeightMap::V53(body) => body
            .lods
            .iter()
            .map(|lod| (lod.num_particles, lod.vtx_tex_h, lod.soft_body_vb.0.len() * 4))
            .collect(),
        DeformWeightMap::Unknown { .. } => vec![],
    };
    // One level: its particles, its textures' rows and its vertex buffer's bytes.
    assert_eq!(levels, [(87, 8, 16560)]);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_swing_model_gives_its_buffers_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "om/om500034/obj/om/om500030/etc/om500034_s00.swm";
    let bytes = crate::support::read(rom.join(file)).expect("reads");
    let model = SwingModel::read(&bytes, Layout::Pc).expect("reads");
    let buffers = match &model {
        SwingModel::V3805(swing) => Some((
            swing.dummy,
            swing.prim_quant_info.len(),
            match &swing.vertices {
                SwingVertices::Standard(vertices) => vertices.len(),
                SwingVertices::HighPrecision(_) => 0,
            },
            swing.swing_mode,
        )),
        SwingModel::Unknown { .. } => None,
    };
    // The header's dummy, the primitives, the vertex buffer's standard vertices (11820 bytes)
    // and the swing mode.
    assert_eq!(buffers, Some((0, 6, 2955, 3)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}
