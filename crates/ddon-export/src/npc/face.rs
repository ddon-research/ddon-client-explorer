//! The look's face edit: the normal face's joint preset and the eye, nose and mouth presets the
//! edit names, read from the client's archives, and the face joints' constraints they and the
//! edit's sliders give (`ddon_client::character_edit::face`).

use super::NpcError;
use super::client::Found;
use super::look::{Look, key};
use ddon_client::Layout;
use ddon_client::character_edit::face::{FaceEdit, FacePresets, NECK_JOINT};
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::tbl2::{CFacialEditJointPreset, FacialEditJointPreset};

const PRESETS: &str = "obj\\pl\\pl000000\\edit\\preset\\face\\";
const CLASS: &str = "rFacialEditJointPreset";

fn records(found: &Found, layout: Layout) -> Result<Vec<CFacialEditJointPreset>, NpcError> {
    match FacialEditJointPreset::read(&found.bytes, layout) {
        Ok(FacialEditJointPreset::V256(table)) => Ok(table.records),
        Ok(FacialEditJointPreset::Unknown { version, .. }) => {
            Err(NpcError::UnsupportedFacePresetVersion {
                shown: found.shown.clone(),
                version,
            })
        }
        Err(source) => Err(NpcError::Schema {
            shown: found.shown.clone(),
            source,
        }),
    }
}

/// The face edit of `look`, each preset file it read added to `files`, and a `face` line; a
/// preset no route finds is refused by its path.
pub(super) fn face_edit(
    look: &Look,
    fetch: &dyn Fn(&Edge, &ResourceKey) -> Result<Found, NpcError>,
    layout: Layout,
    files: &mut Vec<Found>,
    report: &mut Vec<String>,
) -> Result<FaceEdit, NpcError> {
    let edit = &look.edit;
    let mut tables = Vec::new();
    for (part, stem) in [
        ("normal", "facial_normal_joint".to_owned()),
        ("eye", format!("eye{}", edit.eye_preset_no)),
        ("nose", format!("nose{}", edit.nose_preset_no)),
        ("mouth", format!("mouth{}", edit.mouth_preset_no)),
    ] {
        let found = fetch(
            &Edge::FacePreset {
                part: part.to_owned(),
            },
            &key(CLASS, &format!("{PRESETS}{stem}"))?,
        )?;
        tables.push(records(&found, layout)?);
        files.push(found);
    }
    let [normal, eye, nose, mouth] = tables.as_slice() else {
        return Err(NpcError::FacePresetCount);
    };
    let presets = FacePresets {
        normal,
        eye,
        nose,
        mouth,
    };
    let face = FaceEdit::new(&edit.values, &presets).map_err(NpcError::FaceEdit)?;
    let posed = face
        .joints()
        .keys()
        .filter(|joint| **joint != NECK_JOINT)
        .count();
    report.push(format!(
        "face\t{}\teye preset {}, nose preset {}, mouth preset {}: {posed} face joints posed",
        look.name, edit.eye_preset_no, edit.nose_preset_no, edit.mouth_preset_no
    ));
    Ok(face)
}
