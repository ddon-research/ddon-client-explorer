//! The look's body edit: the body type's preset edit and muscle table, read from the client's
//! archives, and the body joints' constraints they and the edit's sliders give
//! (`ddon_client::character_edit::body`).
//!
//! `cpCharacterEdit::updateBody` (0x45d850) has `cEditParam::copyConstValue` (0x98010) load
//! `RES_ID_HUMAN_M_PRESET_EDT` from the archive `character_edit_common` (`RES_ID_HUMAN_F_…` for a
//! body type other than 0) and copy its constant values into the edit, then loads
//! `RES_ID_HUMAN_M_MUSCLE_EDT_MUSCLE` (`…_F_…`) from the same archive. Those resources are
//! `human_m_preset` and `human_m_muscle` (`human_f_…`) under [`PRESETS`].

use super::look::{key, read, version};
use super::{Found, Look};
use crate::Failure;
use ddon_client::Layout;
use ddon_client::character_edit::CharacterEdit;
use ddon_client::character_edit::body::{BodyEdit, copy_constants};
use ddon_client::deps::Edge;
use ddon_client::deps::ResourceKey;
use ddon_client::tbl2::CharacterEditMuscle;
use std::io::Write;

/// The body presets' folder.
const PRESETS: &str = "obj\\pl\\pl000000\\edit\\preset\\body\\";

/// The body edit of `look`, each preset file it read added to `files`, and a `body` line; a
/// preset no route finds is refused by its path.
pub(super) fn body_edit(
    look: &Look,
    fetch: &dyn Fn(&Edge, &ResourceKey) -> Result<Found, Failure>,
    layout: Layout,
    files: &mut Vec<Found>,
    out: &mut impl Write,
) -> Result<BodyEdit, Failure> {
    let sex = if look.edit.body_type == 0 { "m" } else { "f" };
    let edge = |part: &str| Edge::BodyPreset {
        part: part.to_owned(),
    };
    let preset = fetch(
        &edge("edit"),
        &key("rCharacterEdit", &format!("{PRESETS}human_{sex}_preset"))?,
    )?;
    let constants = match read::<CharacterEdit>(&preset, layout)? {
        CharacterEdit::V23(param) => param.values,
        CharacterEdit::Unknown { .. } => return Err(version(&preset)),
    };
    let table = fetch(
        &edge("muscle"),
        &key(
            "rCharacterEditMuscle",
            &format!("{PRESETS}human_{sex}_muscle"),
        )?,
    )?;
    let muscle = match read::<CharacterEditMuscle>(&table, layout)? {
        CharacterEditMuscle::V256(table) => table.records,
        CharacterEditMuscle::Unknown { .. } => return Err(version(&table)),
    };
    files.push(preset);
    files.push(table);
    let values = copy_constants(&look.edit.values, &constants);
    let body = BodyEdit::new(&values, &muscle)
        .map_err(|error| Failure::Refused(format!("the body edit: {error}")))?;
    writeln!(
        out,
        "body\t{}\thuman_{sex}_preset and human_{sex}_muscle: {} body joints posed, head scale {:.3}",
        look.name,
        body.joints().len(),
        body.head_scale()
    )?;
    Ok(body)
}
