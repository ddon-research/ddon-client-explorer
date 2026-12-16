//! Pass specialization and fast package matching for `shader programs`.

use super::super::disasm::{Compiled, Disassembler};
use super::Outcome;
use ddon_client::shader::{
    Effect, FUNCTION, HANDLE_ID_SHIFT, ObjectBody, ProgramWriter, Stage, Variable, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, DeferredLight, Dissolve, DrawState, Fog, Instancing,
    Lambert, Lighting, Placement, States,
};
use ddon_client::shader_package::program::Listed;
use ddon_client::shader_package::sm3;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Maximum distinct `program.text` variants compiled per unmatched or `X4579`-failed pass.
const MAX_VARIANTS: usize = 24;

type InstKey = (u32, Vec<(u16, u32, bool, Vec<u32>)>);

/// O(1) lookup index over a shader package's compiled programs.
pub(super) struct PackageIndex<'p> {
    by_bytes: HashMap<&'p [u8], usize>,
    by_instructions: HashMap<InstKey, usize>,
}

impl<'p> PackageIndex<'p> {
    pub(super) fn build(listed: &'p [Listed<'p>]) -> Self {
        let mut by_bytes = HashMap::with_capacity(listed.len());
        let mut by_instructions = HashMap::with_capacity(listed.len());
        for item in listed {
            let code = item.program.code.as_slice();
            by_bytes.entry(code).or_insert(item.index);
            if let Some(key) = instruction_key(code) {
                by_instructions.entry(key).or_insert(item.index);
            }
        }
        Self {
            by_bytes,
            by_instructions,
        }
    }

    pub(super) fn match_compiled(&self, compiled: &[u8]) -> Outcome {
        if let Some(&index) = self.by_bytes.get(compiled) {
            return Outcome::ByteIdentical(index);
        }
        if let Some(key) = instruction_key(compiled)
            && let Some(&index) = self.by_instructions.get(&key)
        {
            return Outcome::InstructionIdentical(index);
        }
        Outcome::Unmatched
    }
}

fn instruction_key(code: &[u8]) -> Option<InstKey> {
    let head = *code.first_chunk::<4>()?;
    let version = u32::from_le_bytes(head);
    let insts = sm3::instructions(code).ok()?;
    let sig = insts
        .into_iter()
        .map(|inst| (inst.opcode, inst.control, inst.predicated, inst.tokens))
        .collect();
    Some((version, sig))
}

/// Curated draw-state presets and effect function-slot alternatives used to specialize
/// pass programs.
pub(super) struct EffectSpecializer<'e> {
    effect: &'e Effect,
    preset_states: Vec<States>,
    slot_alts: BTreeMap<usize, Vec<usize>>,
}

impl<'e> EffectSpecializer<'e> {
    pub(super) fn new(effect: &'e Effect) -> Self {
        let preset_states = build_preset_states(effect);
        let slot_alts = build_slot_alternatives(effect);
        Self {
            effect,
            preset_states,
            slot_alts,
        }
    }

    /// Generates deduplicated candidate `(States, hlsl_text)` specializations for `(entry, stage)`
    /// whose generated HLSL differs from `default_text`.
    pub(super) fn variants(
        &self,
        writer: &ProgramWriter<'_>,
        entry: usize,
        stage: Stage,
        functions: &[usize],
        default_text: &str,
    ) -> Vec<String> {
        let mut seen = HashSet::new();
        seen.insert(default_text.to_owned());
        let mut out = Vec::new();

        let mut push_states = |states: &States| -> bool {
            if out.len() >= MAX_VARIANTS {
                return false;
            }
            if let Ok(program) = writer.program_for_stage(entry, stage, states)
                && seen.insert(program.text.clone())
            {
                out.push(program.text);
            }
            out.len() < MAX_VARIANTS
        };

        for states in &self.preset_states {
            if !push_states(states) {
                return out;
            }
        }

        // Combined "first non-default alternative" for every reachable slot with alternatives
        // (covers multi-slot families like TGrass where position/uv/normal/tangent switch together).
        let mut combined = States::defaults(self.effect);
        let mut any_combined = false;
        for &fn_idx in functions {
            if fn_idx == entry {
                continue;
            }
            if let Some(alts) = self.slot_alts.get(&fn_idx)
                && let Some(&first_alt) = alts.first()
                && set_slot(self.effect, &mut combined, fn_idx, first_alt)
            {
                any_combined = true;
            }
        }
        if any_combined && !push_states(&combined) {
            return out;
        }

        // Single-slot variations on reachable slots.
        for &fn_idx in functions {
            if fn_idx == entry {
                continue;
            }
            let Some(alts) = self.slot_alts.get(&fn_idx) else {
                continue;
            };
            for &alt in alts.iter().take(6) {
                let mut states = States::defaults(self.effect);
                if set_slot(self.effect, &mut states, fn_idx, alt) && !push_states(&states) {
                    return out;
                }
            }
        }

        out
    }
}

/// Tries specialization texts for a single program, returning `(Outcome, Option<specialized_hlsl>)`.
pub(super) fn specialize_program(
    fxc: &Disassembler,
    index: Option<&PackageIndex<'_>>,
    target: &'static str,
    entry_name: &str,
    default_outcome: Outcome,
    variants: &[String],
) -> (Outcome, Option<String>) {
    let is_x4579 = matches!(&default_outcome, Outcome::Failed(err) if err.contains("X4579"));
    if !matches!(default_outcome, Outcome::Unmatched) && !is_x4579 {
        return (default_outcome, None);
    }
    let mut first_compiled: Option<(Outcome, String)> = None;
    let scratch = if variants.is_empty() {
        None
    } else {
        tempfile::tempdir().ok()
    };
    for text in variants {
        let compiled = match &scratch {
            Some(dir) => fxc.compile_text_in(dir.path(), text, target, entry_name),
            None => fxc.compile_text(text, target, entry_name),
        };
        match compiled {
            Compiled::Bytes(compiled) => {
                if let Some(pkg) = index {
                    let outcome = pkg.match_compiled(&compiled);
                    if matches!(
                        outcome,
                        Outcome::ByteIdentical(_) | Outcome::InstructionIdentical(_)
                    ) {
                        return (outcome, Some(text.clone()));
                    }
                    if is_x4579 && first_compiled.is_none() {
                        first_compiled = Some((outcome, text.clone()));
                    }
                } else if is_x4579 {
                    return (Outcome::Compiled, Some(text.clone()));
                }
            }
            Compiled::Failed(_) | Compiled::Unavailable(_) => {}
        }
    }
    if let Some((outcome, text)) = first_compiled {
        (outcome, Some(text))
    } else {
        (default_outcome, None)
    }
}

fn set_slot(effect: &Effect, states: &mut States, slot: usize, target: usize) -> bool {
    let slot_name = effect.name_of(slot);
    let target_name = effect.name_of(target);
    let slot_handle = object_id(slot_name.as_bytes()) << HANDLE_ID_SHIFT;
    let target_handle = object_id(target_name.as_bytes()) << HANDLE_ID_SHIFT;
    states
        .set_function(effect, slot_handle, target_handle)
        .is_ok()
}

const BASE_DRAW: DrawState = DrawState {
    weights: 0,
    inputlayout: 0,
    placement: Placement::World,
    scene_pass: 12,
    lambert: Lambert::Full,
    color: ColorSpace::Linear,
    lighting: Lighting::Forward,
    alpha_test: AlphaTest::Off,
    fog: Fog::Default,
    ambient_mask: AmbientMask::Off,
    instancing: Instancing::Off,
    dissolve: Dissolve::Own,
    encode_targets: 0,
};

fn preset_draws() -> [DrawState; 21] {
    let base = BASE_DRAW;
    [
        base,
        DrawState { weights: 1, ..base },
        DrawState { weights: 2, ..base },
        DrawState { weights: 4, ..base },
        DrawState { weights: 8, ..base },
        DrawState {
            placement: Placement::Fixed,
            ..base
        },
        DrawState {
            lighting: Lighting::Deferred(DeferredLight::Monochrome),
            ..base
        },
        DrawState {
            lighting: Lighting::Deferred(DeferredLight::SeparateSpecular),
            ..base
        },
        DrawState {
            lighting: Lighting::Deferred(DeferredLight::ApproximateSpecular),
            ..base
        },
        DrawState {
            lighting: Lighting::Tangent,
            ..base
        },
        DrawState {
            lambert: Lambert::Half,
            ..base
        },
        DrawState {
            color: ColorSpace::Srgb,
            ..base
        },
        DrawState {
            fog: Fog::Uber,
            ..base
        },
        DrawState {
            alpha_test: AlphaTest::Compare(4),
            ..base
        },
        DrawState {
            alpha_test: AlphaTest::Coverage,
            ..base
        },
        DrawState {
            ambient_mask: AmbientMask::On,
            ..base
        },
        DrawState {
            instancing: Instancing::On,
            ..base
        },
        DrawState {
            dissolve: Dissolve::Texture,
            ..base
        },
        DrawState {
            scene_pass: ddon_client::shader_package::key::PASS_OVERLAP,
            ..base
        },
        DrawState {
            scene_pass: ddon_client::shader_package::key::PASS_TRANSPARENT,
            ..base
        },
        DrawState {
            color: ColorSpace::Srgb,
            fog: Fog::Uber,
            lighting: Lighting::Deferred(DeferredLight::SeparateSpecular),
            ambient_mask: AmbientMask::On,
            dissolve: Dissolve::Texture,
            ..base
        },
    ]
}

fn build_preset_states(effect: &Effect) -> Vec<States> {
    let mut states_list = Vec::new();
    for draw in preset_draws() {
        let mut states = States::defaults(effect);
        if draw.apply(effect, &mut states).is_ok() {
            states_list.push(states);
        }
    }
    states_list
}

type FnSig = (u8, u32, Vec<(u8, u32)>);

fn build_slot_alternatives(effect: &Effect) -> BTreeMap<usize, Vec<usize>> {
    let mut slots = BTreeSet::new();
    let mut signatures: BTreeMap<usize, FnSig> = BTreeMap::new();
    let mut names: BTreeMap<usize, String> = BTreeMap::new();

    for (idx, obj_opt) in effect.objects.iter().enumerate() {
        let Some(obj) = obj_opt.as_ref().filter(|o| o.kind == FUNCTION) else {
            continue;
        };
        let ObjectBody::Function(func) = &obj.body else {
            continue;
        };
        let (body, depends) = (&func.body, &func.depends);
        for &dep in depends {
            let dep_idx = usize::from(dep);
            if effect.object(dep_idx).is_some_and(|o| o.kind == FUNCTION) {
                slots.insert(dep_idx);
            }
        }
        let param_sig = |v: &Variable| (v.ctype, v.type_info);
        let params: Vec<(u8, u32)> = body
            .locals
            .iter()
            .take(usize::from(body.arguments))
            .map(param_sig)
            .collect();
        signatures.insert(idx, (body.ret.ctype, body.ret.type_info, params));
        names.insert(idx, effect.name_of(idx));
    }

    let mut result = BTreeMap::new();
    for &slot in &slots {
        let Some(slot_sig) = signatures.get(&slot) else {
            continue;
        };
        let Some(slot_name) = names.get(&slot) else {
            continue;
        };
        let mut alts = Vec::new();
        // Contiguous non-slot functions with matching signature immediately following `slot`.
        let mut cursor = slot + 1;
        while cursor < effect.objects.len() && !slots.contains(&cursor) {
            if signatures.get(&cursor) == Some(slot_sig) {
                alts.push(cursor);
            }
            cursor += 1;
        }
        // Prefix-matching functions with matching signature anywhere in the effect table.
        for (&cand, cand_sig) in &signatures {
            if cand != slot
                && !alts.contains(&cand)
                && cand_sig == slot_sig
                && names.get(&cand).is_some_and(|n| n.starts_with(slot_name))
            {
                alts.push(cand);
            }
        }
        if !alts.is_empty() {
            result.insert(slot, alts);
        }
    }
    result
}
