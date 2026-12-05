//! A node's `BlendState`: `nGUI::BlendState::BLEND_MODE`, each mode a shader state object by
//! name, its factors read from the effect file's `OT_BLEND` object of that name.
//!
//! `nGUI::Draw::setBlendState` takes `BLEND_DATA_TABLE[mode]` (21 entries; a mode past 20 is
//! entry 0), each a state handle whose top 20 bits are the jamcrc of the object's name
//! (GUI-ELF-EVIDENCE-1 §3: 20 of 21 matched). Mode 19's name is unmatched; a mode whose object
//! the effect file does not hold, or does not read field by field, is drawn as `BSBlendAlpha`
//! and listed.

use crate::shader::{BlendDesc, Effect, Shader};
use serde::Serialize;

/// `BLEND_DATA_TABLE`'s state objects by mode, `None` for mode 19 (unmatched).
pub const MODE_NAMES: [Option<&str>; 21] = [
    Some("BSDefault"),
    Some("BSBlendAlpha"),
    Some("BSBlendInvAlpha"),
    Some("BSAdd"),
    Some("BSMul"),
    Some("BSAddAlpha"),
    Some("BSAddInvAlpha"),
    Some("BSBlendFactor"),
    Some("BSBlendFactorAlpha"),
    Some("BSMax"),
    Some("BSAddColor"),
    Some("BSBlendColor"),
    Some("BSRevSubAlpha"),
    Some("BSRevSubInvAlpha"),
    Some("BSRevSubBlendAlpha"),
    Some("BSRevSubColor"),
    Some("BSRevSubBlendColor"),
    Some("BSRevSub"),
    Some("BSGUIColorBlendAlphaAdd"),
    None,
    Some("BSGUIAddInvColor"),
];
/// `BLEND_MODE`'s `BlendAlpha`: the mode drawn for one whose state is not read.
pub const BLEND_ALPHA: usize = 1;
/// The mode whose entry has no alpha test (AddRGB).
pub const NO_ALPHA_TEST: usize = 19;

/// The blend states of the 21 modes, as the effect file defines them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlendStates {
    descs: Vec<Option<BlendDesc>>,
}

impl BlendStates {
    /// Each mode's desc in `shader`: the `OT_BLEND` object of the mode's name, where it is read
    /// field by field.
    pub fn of(shader: &Shader) -> Self {
        match shader {
            Shader::V33(effect) => Self::of_effect(effect),
            Shader::Unknown { .. } => Self::default(),
        }
    }

    /// Each mode's desc in `effect`.
    pub fn of_effect(effect: &Effect) -> Self {
        let descs = MODE_NAMES
            .iter()
            .map(|name| {
                let name = (*name)?;
                effect
                    .objects
                    .iter()
                    .flatten()
                    .find(|object| {
                        object
                            .name
                            .as_ref()
                            .is_some_and(|text| text.as_bytes() == name.as_bytes())
                    })
                    .and_then(|object| object.blend().copied())
            })
            .collect();
        Self { descs }
    }

    /// The states given mode by mode, for a test or a caller with its own.
    pub fn from_descs(descs: Vec<Option<BlendDesc>>) -> Self {
        Self { descs }
    }

    /// The blend of mode `mode`: its own state where it is read, else `BSBlendAlpha`'s with the
    /// reason; `None` where `BSBlendAlpha` is not read either.
    pub fn blend(&self, mode: i64) -> Option<Blend> {
        let index = usize::try_from(mode)
            .ok()
            .filter(|mode| *mode <= 20)
            .unwrap_or(0);
        let name = MODE_NAMES.get(index).copied().flatten();
        let own = name.and(self.descs.get(index).copied().flatten());
        let alpha_test = index != NO_ALPHA_TEST;
        if let Some(desc) = own {
            return Some(Blend {
                mode,
                state: name.unwrap_or_default().to_owned(),
                desc,
                alpha_test,
                substituted: None,
            });
        }
        let desc = self.descs.get(BLEND_ALPHA).copied().flatten()?;
        let why = name.map_or_else(
            || format!("blend mode {mode}: its state's name is unmatched, drawn as BSBlendAlpha"),
            |name| format!("blend mode {mode} ({name}): not read, drawn as BSBlendAlpha"),
        );
        Some(Blend {
            mode,
            state: "BSBlendAlpha".to_owned(),
            desc,
            alpha_test,
            substituted: Some(why),
        })
    }
}

/// The blend a draw takes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Blend {
    /// The node's `BlendState`.
    pub mode: i64,
    /// The state object drawn with.
    pub state: String,
    /// Its desc.
    pub desc: BlendDesc,
    /// Whether the entry's alpha test is on: every mode but 19.
    pub alpha_test: bool,
    /// Why another state is drawn, where the mode's own is not read.
    pub substituted: Option<String>,
}
