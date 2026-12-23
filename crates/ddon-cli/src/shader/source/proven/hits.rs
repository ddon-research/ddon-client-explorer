//! Mapping enumerated, material-reached, and solved shader requests into validated stage targets.

use super::report::ProvenRefusal;
use super::{PassEntryMap, StageHit};
use ddon_client::shader::Stage;
use ddon_client::shader_package::Package;
use std::collections::BTreeSet;

pub(super) struct HitMeta<'a> {
    pub(super) technique: &'a str,
    pub(super) pass: usize,
    pub(super) shader_index: usize,
    pub(super) request_id: u64,
    pub(super) encode_targets: u32,
    pub(super) layouts: [u32; 4],
    pub(super) reached_by_materials: Option<bool>,
}

pub(super) fn collect_solved_stage_hits(
    package: &Package,
    hits: &[ddon_client::shader_solve::SolvedHit],
    pass_entries: &PassEntryMap,
    out: &mut Vec<StageHit>,
    refusals: &mut BTreeSet<ProvenRefusal>,
    invalid_program_refs: &mut usize,
) {
    for hit in hits {
        let meta = HitMeta {
            technique: &hit.technique,
            pass: hit.pass,
            shader_index: hit.shader_index,
            request_id: hit.request_id,
            encode_targets: hit.encode_targets,
            layouts: hit.layouts,
            reached_by_materials: (hit.source == "reach").then_some(true),
        };
        push_hit_stages(
            package,
            &meta,
            hit.fn_choices.clone(),
            hit.tex_choices.clone(),
            pass_entries,
            out,
            refusals,
            invalid_program_refs,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "maps hit metadata, function choices, and texture modes to stage targets"
)]
pub(super) fn push_hit_stages(
    package: &Package,
    meta: &HitMeta<'_>,
    fn_choices: Vec<(usize, u32)>,
    tex_choices: Vec<(usize, u32)>,
    pass_entries: &PassEntryMap,
    out: &mut Vec<StageHit>,
    refusals: &mut BTreeSet<ProvenRefusal>,
    invalid_program_refs: &mut usize,
) {
    let tp = format!("{}:{}", meta.technique, meta.pass);
    let Some(&(vs_entry, ps_entry)) = pass_entries.get(&(meta.technique.to_owned(), meta.pass))
    else {
        *invalid_program_refs += 1;
        refusals.insert(ProvenRefusal {
            kind: "missing_pass_stage",
            stage: "all",
            technique_pass: tp,
            detail: "pass not found in effect".to_owned(),
        });
        return;
    };
    let Some(shader) = package.shaders.get(meta.shader_index) else {
        *invalid_program_refs += 1;
        refusals.insert(ProvenRefusal {
            kind: "invalid_shader_index",
            stage: "all",
            technique_pass: tp,
            detail: format!(
                "shader_index {} >= {}",
                meta.shader_index,
                package.shaders.len()
            ),
        });
        return;
    };
    if let Some(entry_idx) = vs_entry {
        push_stage_target(
            Stage::Vertex,
            entry_idx,
            ps_entry,
            shader.pvs.0,
            package.vertex.len(),
            0,
            shader.playout.0,
            meta,
            &tp,
            fn_choices.clone(),
            tex_choices.clone(),
            out,
            refusals,
            invalid_program_refs,
        );
    }
    if let Some(entry_idx) = ps_entry {
        push_stage_target(
            Stage::Pixel,
            entry_idx,
            vs_entry,
            shader.pps.0,
            package.pixel.len(),
            package.vertex.len(),
            shader.playout.0,
            meta,
            &tp,
            fn_choices,
            tex_choices,
            out,
            refusals,
            invalid_program_refs,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "records one validated stage target or its out-of-bounds refusal"
)]
fn push_stage_target(
    stage: Stage,
    entry_idx: usize,
    paired_entry: Option<usize>,
    raw_idx: u64,
    stage_len: usize,
    base_offset: usize,
    playout: u64,
    meta: &HitMeta<'_>,
    tp: &str,
    fn_choices: Vec<(usize, u32)>,
    tex_choices: Vec<(usize, u32)>,
    out: &mut Vec<StageHit>,
    refusals: &mut BTreeSet<ProvenRefusal>,
    invalid_program_refs: &mut usize,
) {
    match usize::try_from(raw_idx) {
        Ok(idx) if idx < stage_len => {
            out.push(StageHit {
                stage,
                entry_idx,
                paired_entry,
                program_index: base_offset + idx,
                fn_choices,
                tex_choices,
                request_id: meta.request_id,
                shader_index: meta.shader_index,
                playout,
                technique_pass: tp.to_owned(),
                encode_targets: meta.encode_targets,
                layouts: meta.layouts,
                reached_by_materials: meta.reached_by_materials,
            });
        }
        _ => {
            *invalid_program_refs += 1;
            refusals.insert(ProvenRefusal {
                kind: "invalid_program_index",
                stage: stage.short(),
                technique_pass: tp.to_owned(),
                detail: format!(
                    "shader {} {} {raw_idx:#x} out of bounds ({stage_len})",
                    meta.shader_index,
                    stage.short(),
                ),
            });
        }
    }
}
