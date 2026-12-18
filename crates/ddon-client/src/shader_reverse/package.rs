//! Package-side feature extraction for `SHADER` records, `Package::resources`,
//! `playout` semantics, per-stage `CTAB` symbols, SM3 bytecode flags, and `encode_targets` hints.

use super::ResolvedResource;
use super::ShaderDescInfo;
use super::features::{EffectIndex, PackageExtracted, ProgramExtracted, ShaderExtracted, Sm3Flags};
use super::features_stage::canonical_vs_semantic;
use crate::shader::{Effect, Object, ObjectBody, ObjectHandle};
use crate::shader_package::program::{self, Stage};
use crate::shader_package::sm3::{self, opcode, register_type};
use crate::shader_package::{Package, Program};
use std::collections::BTreeSet;

pub(super) fn extract_packages(
    effect: &Effect,
    package: &Package,
    eff: &EffectIndex,
) -> PackageExtracted {
    let mut programs = Vec::with_capacity(package.vertex.len() + package.pixel.len());
    let mut ctab_parsed = 0usize;
    for (idx, prog) in package.vertex.iter().enumerate() {
        let extracted = extract_program(idx, Stage::Vertex, prog);
        if extracted.ctab_parsed {
            ctab_parsed += 1;
        }
        programs.push(extracted);
    }
    let vs_count = package.vertex.len();
    for (idx, prog) in package.pixel.iter().enumerate() {
        let extracted = extract_program(vs_count + idx, Stage::Pixel, prog);
        if extracted.ctab_parsed {
            ctab_parsed += 1;
        }
        programs.push(extracted);
    }

    let mut by_program = vec![Vec::new(); programs.len()];
    let mut resources_total = 0usize;
    let mut resources_resolved = 0usize;
    let mut shaders = Vec::with_capacity(package.shaders.len());

    for (shader_index, shader) in package.shaders.iter().enumerate() {
        let extracted = extract_shader(
            shader_index,
            shader,
            effect,
            package,
            eff,
            &programs,
            &mut by_program,
            &mut resources_total,
            &mut resources_resolved,
        );
        shaders.push(extracted);
    }

    PackageExtracted {
        shaders,
        programs,
        by_program,
        resources_total,
        resources_resolved,
        ctab_parsed,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "extracts one SHADER record while accumulating shared program and resource tallies"
)]
fn extract_shader(
    shader_index: usize,
    shader: &crate::shader_package::Shader,
    effect: &Effect,
    package: &Package,
    eff: &EffectIndex,
    programs: &[ProgramExtracted],
    by_program: &mut [Vec<usize>],
    resources_total: &mut usize,
    resources_resolved: &mut usize,
) -> ShaderExtracted {
    let vs_count = package.vertex.len();
    let desc = ShaderDescInfo {
        color_outs: u8::try_from(shader.desc & 0xff).unwrap_or(0),
        depth_out: (shader.desc >> 8) & 1 != 0,
        discard: (shader.desc >> 9) & 1 != 0,
    };
    let pvs = usize::try_from(shader.pvs.0)
        .ok()
        .filter(|&i| i < package.vertex.len());
    let pps = usize::try_from(shader.pps.0)
        .ok()
        .filter(|&i| i < package.pixel.len());
    let playout = usize::try_from(shader.playout.0)
        .ok()
        .filter(|&i| i < package.inputs.len());
    if let Some(vs_i) = pvs {
        by_program[vs_i].push(shader_index);
    }
    if let Some(ps_i) = pps {
        by_program[vs_count + ps_i].push(shader_index);
    }

    let playout_semantics = playout
        .map(|idx| extract_playout_semantics(effect, eff, package.inputs[idx].layouts))
        .unwrap_or_default();

    let (resources, res_set, resolved) = resolve_shader_resources(shader, effect, package, eff);
    *resources_total += resources.len();
    *resources_resolved += resolved;

    let mut vs_ctab_set = BTreeSet::new();
    let mut ps_ctab_set = BTreeSet::new();
    let mut ctab_set = BTreeSet::new();
    let mut hints = BTreeSet::new();
    let mut sm3 = Sm3Flags::default();

    if let Some(vs_i) = pvs {
        let p = &programs[vs_i];
        vs_ctab_set.clone_from(&p.ctab_set);
        ctab_set.extend(p.ctab_set.iter().cloned());
        hints.extend(p.encode_target_hints.iter().cloned());
        sm3.sampler_dims.merge(p.sm3.sampler_dims);
    }
    if let Some(ps_i) = pps {
        let p = &programs[vs_count + ps_i];
        ps_ctab_set.clone_from(&p.ctab_set);
        ctab_set.extend(p.ctab_set.iter().cloned());
        sm3.ps_inputs = p.sm3.ps_inputs;
        sm3.ps_has_texkill = p.sm3.ps_has_texkill;
        sm3.ps_color_out_count = p.sm3.ps_color_out_count;
        sm3.ps_writes_depth = p.sm3.ps_writes_depth;
        sm3.sampler_dims.merge(p.sm3.sampler_dims);
        for hint in &p.encode_target_hints {
            if hint.starts_with("0x5") && desc.depth_out {
                continue;
            }
            if hint.starts_with("0xa") && desc.color_outs == 0 {
                continue;
            }
            hints.insert(hint.clone());
        }
    }
    if desc.color_outs == 3 {
        hints.insert("MRT (color_outs == 3)".to_owned());
    }
    if ctab_set.contains("fStencilRef") && desc.color_outs >= 1 {
        hints.insert("0xa (fStencilRef+COLOR0)".to_owned());
    }

    ShaderExtracted {
        shader_index,
        desc,
        pvs,
        pps,
        playout,
        playout_semantics,
        resources,
        res_set,
        vs_ctab_set,
        ps_ctab_set,
        ctab_set,
        encode_target_hints: hints.into_iter().collect(),
        sm3,
    }
}

fn resolve_shader_resources(
    shader: &crate::shader_package::Shader,
    effect: &Effect,
    package: &Package,
    eff: &EffectIndex,
) -> (Vec<ResolvedResource>, BTreeSet<usize>, usize) {
    let slice = usize::try_from(shader.resources.0)
        .ok()
        .and_then(|start| {
            let count = usize::try_from(shader.resource_num).ok()?;
            let end = start.checked_add(count)?;
            package.resources.get(start..end)
        })
        .unwrap_or(&[]);

    let mut resources = Vec::with_capacity(slice.len());
    let mut res_set = BTreeSet::new();
    let mut resolved = 0usize;
    for &raw in slice {
        let handle = ObjectHandle(raw);
        let resolved_idx = if handle.id() == 0 {
            usize::try_from(raw)
                .ok()
                .filter(|&i| effect.object(i).is_some())
        } else {
            eff.by_id.get(&handle.id()).copied()
        };
        if let Some(obj_idx) = resolved_idx
            && let Some(obj) = effect.object(obj_idx)
        {
            resolved += 1;
            res_set.insert(obj_idx);
            resources.push(ResolvedResource {
                raw,
                object_index: Some(obj_idx),
                kind: obj.kind_name().map(str::to_owned),
                name: Some(effect.name_of(obj_idx)),
            });
        } else {
            resources.push(ResolvedResource {
                raw,
                object_index: None,
                kind: None,
                name: None,
            });
        }
    }
    (resources, res_set, resolved)
}

fn extract_program(program_index: usize, stage: Stage, prog: &Program) -> ProgramExtracted {
    let mut ctab_set = BTreeSet::new();
    let mut ctab_parsed = false;
    let mut hints = BTreeSet::new();
    let mut sm3_flags = Sm3Flags::default();

    if let Ok(ts) = program::read_token_stream(&prog.code)
        && let Some(ctab) = ts.constants
    {
        ctab_parsed = true;
        for c in ctab.constants {
            ctab_set.insert(c.name);
        }
    }

    if ctab_set.contains("fHDRCompressEncode") {
        hints.insert("0x6 (fHDRCompressEncode)".to_owned());
    }

    if let Ok(insts) = sm3::instructions(&prog.code) {
        sm3_flags = extract_sm3_flags(stage, &insts);
        if stage == Stage::Pixel {
            if ctab_set.contains("fStencilRef") && sm3_flags.ps_color_out_count >= 1 {
                hints.insert("0xa (fStencilRef+COLOR0)".to_owned());
            }
            let has_rsq = insts.iter().any(|i| i.opcode == opcode::RSQ);
            let has_rcp = insts.iter().any(|i| i.opcode == opcode::RCP);
            if has_rsq
                && has_rcp
                && !ctab_set.contains("fHDRCompressEncode")
                && !sm3_flags.ps_writes_depth
                && sm3_flags.ps_color_out_count >= 1
            {
                hints.insert("0x5 (sqrt)".to_owned());
            }
            let has_variance_def = insts
                .iter()
                .any(|i| i.opcode == opcode::DEF && i.tokens.len() == 5);
            let writes_c0 = insts.iter().any(|i| {
                i.opcode == opcode::MOV
                    && i.tokens.first().is_some_and(|&tok| {
                        let reg = sm3::register_of(tok);
                        reg.kind == register_type::COLOROUT && reg.number == 0
                    })
            });
            if has_variance_def && writes_c0 && ctab_set.iter().any(|n| n.contains("Variance")) {
                hints.insert("0xc (Variance)".to_owned());
            }
        }
    }

    let ctab_symbols: Vec<String> = ctab_set.iter().cloned().collect();
    ProgramExtracted {
        program_index,
        stage: stage.short(),
        ctab_parsed,
        ctab_symbols,
        ctab_set,
        encode_target_hints: hints.into_iter().collect(),
        sm3: sm3_flags,
    }
}

fn extract_sm3_flags(stage: Stage, insts: &[sm3::Instruction]) -> Sm3Flags {
    let mut flags = Sm3Flags::default();
    let mut color_out_mask = 0u8;

    for inst in insts {
        if inst.opcode == opcode::DCL {
            let usage = inst.tokens.first().copied().unwrap_or_default();
            if let Some(&target_tok) = inst.tokens.get(1) {
                let reg = sm3::register_of(target_tok);
                match reg.kind {
                    register_type::SAMPLER => match (usage >> 27) & 0xf {
                        1 => flags.sampler_dims.set_1d(),
                        2 => flags.sampler_dims.set_2d(),
                        3 => flags.sampler_dims.set_cube(),
                        4 => flags.sampler_dims.set_volume(),
                        _ => {}
                    },
                    register_type::MISCTYPE if stage == Stage::Pixel => match reg.number {
                        0 => flags.ps_inputs.set_vpos(),
                        1 => flags.ps_inputs.set_vface(),
                        _ => {}
                    },
                    register_type::INPUT if stage == Stage::Pixel => {
                        let usage_id = usage & 0x1f;
                        let usage_idx = (usage >> 16) & 0xf;
                        if usage_id == 10 && usage_idx == 0 {
                            flags.ps_inputs.set_color0();
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        if stage != Stage::Pixel {
            continue;
        }
        if inst.opcode == opcode::TEXKILL {
            flags.ps_has_texkill = true;
        }
        if !matches!(inst.opcode, opcode::DEF | opcode::DEFI | opcode::DEFB)
            && let Some(&tok) = inst.tokens.first()
            && tok & 0x8000_0000 != 0
        {
            let reg = sm3::register_of(tok);
            match reg.kind {
                register_type::COLOROUT => {
                    let bit = 1u8.checked_shl(reg.number).unwrap_or(0);
                    color_out_mask |= bit;
                }
                register_type::DEPTHOUT => flags.ps_writes_depth = true,
                _ => {}
            }
        }
    }

    flags.ps_color_out_count = u8::try_from(color_out_mask.count_ones()).unwrap_or(0);
    flags
}

fn extract_playout_semantics(
    effect: &Effect,
    eff: &EffectIndex,
    layouts: [u32; 4],
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for handle in layouts {
        if handle == 0 {
            continue;
        }
        let Some(&idx) = eff.by_id.get(&ObjectHandle(handle).id()) else {
            continue;
        };
        let Some(Object {
            body: ObjectBody::InputLayout(layout),
            ..
        }) = effect.object(idx)
        else {
            continue;
        };
        for elem in &layout.elements {
            if let Some(sname) = elem.sname.as_ref() {
                let s = String::from_utf8_lossy(sname.as_bytes());
                out.insert(canonical_vs_semantic(&s, elem.sindex));
            }
        }
    }
    out
}
