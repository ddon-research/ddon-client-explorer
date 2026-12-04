//! The look's face edit: the normal face's joint preset and the eye, nose and mouth presets the
//! edit names, read from the client's archives, and the face joints' constraints they and the
//! edit's sliders give (`ddon_client::character_edit::face`).
//!
//! `cpCharacterEdit::updateBody` loads the normal face from the archive `character_edit_common`
//! by `RES_ID_FACIAL_NORMAL_JOINT_FEDT_JNTPRESET`; `cpCharacterEdit::setupEyePreset`,
//! `setupNosePreset` and `setupMouthPreset` load `RES_ID_FEDT_JNTPRESET` from the archive tagged
//! `eye<n>_fedt_jntpreset` (`nose<n>…`, `mouth<n>…`), `n` the edit's `mEyePresetNo`
//! (`mNosePresetNo`, `mMouthPresetNo`). Those resources are the files under [`PRESETS`].

use super::{Found, Look, look::key};
use crate::Failure;
use ddon_client::Layout;
use ddon_client::character_edit::face::{FaceEdit, FacePresets, NECK_JOINT};
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::tbl2::{CFacialEditJointPreset, FacialEditJointPreset};
use std::io::Write;

/// The face joint presets' folder.
const PRESETS: &str = "obj\\pl\\pl000000\\edit\\preset\\face\\";
/// The presets' class.
const CLASS: &str = "rFacialEditJointPreset";

/// A face preset's records, refused by its file.
fn records(found: &Found, layout: Layout) -> Result<Vec<CFacialEditJointPreset>, Failure> {
    match FacialEditJointPreset::read(&found.bytes, layout) {
        Ok(FacialEditJointPreset::V256(table)) => Ok(table.records),
        Ok(FacialEditJointPreset::Unknown { version, .. }) => Err(Failure::Refused(format!(
            "{}: face preset version {version} has no layout here",
            found.shown
        ))),
        Err(error) => Err(Failure::Refused(format!("{}: {error}", found.shown))),
    }
}

/// The face edit of `look`, each preset file it read added to `files`, and a `face` line; a
/// preset no route finds is refused by its path.
pub(super) fn face_edit(
    look: &Look,
    fetch: &dyn Fn(&Edge, &ResourceKey) -> Result<Found, Failure>,
    layout: Layout,
    files: &mut Vec<Found>,
    out: &mut impl Write,
) -> Result<FaceEdit, Failure> {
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
        return Err(Failure::Refused("the face presets are not four".to_owned()));
    };
    let presets = FacePresets {
        normal,
        eye,
        nose,
        mouth,
    };
    let face = FaceEdit::new(&edit.values, &presets)
        .map_err(|error| Failure::Refused(format!("the face edit: {error}")))?;
    let posed = face
        .joints()
        .keys()
        .filter(|joint| **joint != NECK_JOINT)
        .count();
    writeln!(
        out,
        "face\t{}\teye preset {}, nose preset {}, mouth preset {}: {posed} face joints posed",
        look.name, edit.eye_preset_no, edit.nose_preset_no, edit.mouth_preset_no
    )?;
    Ok(face)
}
