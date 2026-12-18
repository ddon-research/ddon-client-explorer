//! Table-proven `.mfx` to `.spkg` differential verification for `shader programs --proven`.

mod report;

use super::super::disasm::{Compiled, Disassembler, prepare_log_dir};
use super::super::hlsl::{Compared, evaluate_compiled_with_mode};
use super::super::{open_client_index, programs_of, read_package};
use super::ProgramsArgs;
use crate::inputs;
use crate::{Context, Failure};
use ddon_client::core::Resource;
use ddon_client::shader::{
    BridgeRequest, Effect, FUNCTION, HANDLE_ID_SHIFT, PassStage, Shader, Stage, object_id,
};
use ddon_client::shader_enum::{EnumConfig, FilterMode, Tier, enumerate_package};
use ddon_client::shader_package::Package;
use ddon_client::shader_package::key::{RequestHead, States};
use ddon_client::shader_package::sm3::eval::BindingMode;
use ddon_client::shader_reach::{MaterialHit, ReachReport, reach_package};
use rayon::prelude::*;
use report::{
    ProvenRefusal, ProvenReport, ProvenTargetEntry, SliceBreakdown, TargetSliceHits, write_summary,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

const SAMPLE_REQUEST_LIMIT: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct HlslCacheKey {
    entry_idx: usize,
    stage: Stage,
    fn_choices: Vec<(usize, u32)>,
    tex_modes: Vec<(usize, u32)>,
    encode_targets: u32,
    layouts: [u32; 4],
    paired_entry: Option<usize>,
}
type HlslResultMap = BTreeMap<HlslCacheKey, Result<GeneratedHlsl, String>>;
type PassEntryMap = BTreeMap<(String, usize), (Option<usize>, Option<usize>)>;

struct StageHit {
    stage: Stage,
    entry_idx: usize,
    paired_entry: Option<usize>,
    program_index: usize,
    fn_choices: Vec<(usize, u32)>,
    tex_choices: Vec<(usize, u32)>,
    request_id: u64,
    shader_index: usize,
    playout: u64,
    technique_pass: String,
    encode_targets: u32,
    layouts: [u32; 4],
    reached_by_materials: Option<bool>,
}

fn hlsl_key(hit: &StageHit) -> HlslCacheKey {
    let tex_modes: Vec<(usize, u32)> = hit
        .tex_choices
        .iter()
        .filter_map(|&(slot, crc)| {
            if crc == 0 {
                return None;
            }
            let mode = crc & 0xff;
            Some((slot, if mode == 0 { 0x100 } else { mode }))
        })
        .collect();
    let (encode_targets, layouts, paired_entry) = match hit.stage {
        Stage::Vertex => (hit.encode_targets, hit.layouts, hit.paired_entry),
        Stage::Pixel => (hit.encode_targets, [0; 4], hit.paired_entry),
    };
    HlslCacheKey {
        entry_idx: hit.entry_idx,
        stage: hit.stage,
        fn_choices: hit.fn_choices.clone(),
        tex_modes,
        encode_targets,
        layouts,
        paired_entry,
    }
}

struct GeneratedHlsl {
    entry_name: String,
    text: String,
    sha256: String,
}

struct TargetAccum {
    program_index: usize,
    stage: Stage,
    entry: String,
    sha256: String,
    file: String,
    text: String,
    hit_count: usize,
    request_ids: BTreeSet<u64>,
    shader_indices: BTreeSet<usize>,
    playout_hits: BTreeMap<u64, usize>,
    technique_pass_hits: BTreeMap<String, usize>,
    encode_target_hits: BTreeMap<u32, usize>,
    layout_hits: BTreeMap<[u32; 4], usize>,
    reached_by_materials: Option<bool>,
}

impl TargetAccum {
    fn new(hit: &StageHit, generated: &GeneratedHlsl) -> Self {
        let short_hash8 = generated.sha256.get(..8).unwrap_or(&generated.sha256);
        let file = format!(
            "{:04}_{}_{short_hash8}.hlsl",
            hit.program_index,
            hit.stage.short()
        );
        let mut request_ids = BTreeSet::new();
        request_ids.insert(hit.request_id);
        let mut shader_indices = BTreeSet::new();
        shader_indices.insert(hit.shader_index);
        let mut playout_hits = BTreeMap::new();
        playout_hits.insert(hit.playout, 1);
        let mut technique_pass_hits = BTreeMap::new();
        technique_pass_hits.insert(hit.technique_pass.clone(), 1);
        let mut encode_target_hits = BTreeMap::new();
        encode_target_hits.insert(hit.encode_targets, 1);
        let mut layout_hits = BTreeMap::new();
        layout_hits.insert(hit.layouts, 1);
        Self {
            program_index: hit.program_index,
            stage: hit.stage,
            entry: generated.entry_name.clone(),
            sha256: generated.sha256.clone(),
            file,
            text: generated.text.clone(),
            hit_count: 1,
            request_ids,
            shader_indices,
            playout_hits,
            technique_pass_hits,
            encode_target_hits,
            layout_hits,
            reached_by_materials: hit.reached_by_materials,
        }
    }

    fn merge(&mut self, hit: &StageHit) {
        self.hit_count += 1;
        self.request_ids.insert(hit.request_id);
        self.shader_indices.insert(hit.shader_index);
        *self.playout_hits.entry(hit.playout).or_default() += 1;
        *self
            .technique_pass_hits
            .entry(hit.technique_pass.clone())
            .or_default() += 1;
        *self
            .encode_target_hits
            .entry(hit.encode_targets)
            .or_default() += 1;
        *self.layout_hits.entry(hit.layouts).or_default() += 1;
        self.reached_by_materials = match (self.reached_by_materials, hit.reached_by_materials) {
            (Some(a), Some(b)) => Some(a || b),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        };
    }

    fn into_entry(self, compared: Compared) -> (ProvenTargetEntry, TargetSliceHits) {
        let request_count = self.request_ids.len();
        let sample_request_ids = self
            .request_ids
            .into_iter()
            .take(SAMPLE_REQUEST_LIMIT)
            .map(|id| format!("{id:016x}"))
            .collect();
        let playouts = self.playout_hits.keys().copied().collect();
        let technique_passes = self.technique_pass_hits.keys().cloned().collect();
        let encode_targets = self.encode_target_hits.keys().copied().collect();
        let layouts = self.layout_hits.keys().copied().collect();
        let entry = ProvenTargetEntry {
            program_index: self.program_index,
            stage: self.stage.short(),
            file: self.file,
            entry: self.entry,
            hlsl_sha256: self.sha256,
            verdict: compared.verdict,
            semantic: compared.semantic,
            canonical: compared.canonical,
            hit_count: self.hit_count,
            request_count,
            sample_request_ids,
            shader_indices: self.shader_indices.into_iter().collect(),
            playouts,
            technique_passes,
            encode_targets,
            layouts,
            reached_by_materials: self.reached_by_materials,
        };
        let slice_hits = TargetSliceHits {
            encode_targets: self.encode_target_hits,
            layouts: self.layout_hits,
            playouts: self.playout_hits,
            technique_passes: self.technique_pass_hits,
        };
        (entry, slice_hits)
    }
}

pub(super) fn run(
    args: &ProgramsArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let Some(package_path) = args.package.as_deref() else {
        return Err(Failure::Refused(
            "shader programs --proven requires --package".to_owned(),
        ));
    };
    if let Some(dir) = &args.log {
        prepare_log_dir(dir).map_err(Failure::Output)?;
    }

    let bytes = std::fs::read(&args.effect).map_err(Failure::Input)?;
    let refused = |why: String| Failure::Refused(format!("{}: {why}", args.effect.display()));
    let shader = Shader::read(&bytes, args.layout).map_err(|error| refused(error.to_string()))?;
    let effect = shader
        .effect()
        .ok_or_else(|| refused("an effect file of this version is kept as bytes".to_owned()))?;
    let shader_package = read_package(package_path, args.layout)?;
    let package = programs_of(&shader_package)?;

    let (tier_label, enum_config) = build_enum_config(args);
    let enum_report = enumerate_package(effect, package, &enum_config)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    let reach_report = run_reach_if_asked(args, context, effect, package)?;

    let pass_entries = build_pass_entry_map(effect).map_err(|error| refused(error.to_string()))?;
    let mut refusals = BTreeSet::new();
    let mut invalid_program_refs = 0usize;
    let mut stage_hits = collect_enumerated_stage_hits(
        package,
        &enum_report.hits,
        reach_report.as_ref().map(|r| &r.reached_requests),
        &pass_entries,
        &mut refusals,
        &mut invalid_program_refs,
    );
    if let Some(reach) = &reach_report {
        collect_material_stage_hits(
            effect,
            package,
            &reach.hits,
            &enum_report.reached_requests,
            &pass_entries,
            &mut stage_hits,
            &mut refusals,
            &mut invalid_program_refs,
        );
    }

    let (generated_map, unique_hlsl_generated, hlsl_refused) =
        generate_hlsl_map(effect, &stage_hits);
    let targets = group_targets(effect, &stage_hits, &generated_map, &mut refusals)?;
    write_hlsl_files(&args.out, &targets)?;

    let fxc = Disassembler::find(args.fxc.as_deref());
    let evaluated = compile_and_verify(package, &fxc, args, targets);
    let slices = SliceBreakdown::from_evaluated(&evaluated);
    let targets = evaluated.into_iter().map(|(entry, _)| entry).collect();

    let report = ProvenReport {
        tier: tier_label,
        binding_mode: args.ctab_align.then_some("ctab_name"),
        total_requests: enum_report.total_requests,
        enumerated_requests: enum_report.reached_requests.len(),
        enumerated_hits: enum_report.hits.len(),
        material_reached_requests: reach_report.as_ref().map(|r| r.reached_requests.len()),
        unique_hlsl_generated,
        hlsl_refused,
        invalid_program_refs,
        by_encode_targets: slices.json_encode_targets(),
        by_layouts: slices.json_layouts(),
        by_playout: slices.json_playout(),
        by_technique_pass: slices.json_technique_pass(),
        targets,
        refusals: refusals.into_iter().collect(),
    };

    let json = serde_json::to_vec_pretty(&report).map_err(|error| Failure::Output(error.into()))?;
    let json_path = args.out.join("proven.json");
    inputs::write(&json_path, &json).map_err(Failure::Output)?;
    write_summary(out, &report, &slices, &fxc, &json_path)
}

fn build_enum_config(args: &ProgramsArgs) -> (String, EnumConfig) {
    let selected_tier = if args.techniques.is_empty() {
        Some(args.tier.map_or(Tier::Tier1, Into::into))
    } else {
        args.tier.map(Into::into)
    };
    let tier_label = if args.techniques.is_empty() {
        match selected_tier {
            Some(Tier::Small) => "small".to_owned(),
            Some(Tier::Tier1) | None => "tier1".to_owned(),
            Some(Tier::Tier2) => "tier2".to_owned(),
            Some(Tier::AllTractable) => "all-tractable".to_owned(),
        }
    } else {
        args.techniques.join(",")
    };
    let config = EnumConfig {
        mode: FilterMode::PlayoutBloom,
        tier: selected_tier,
        techniques: args.techniques.clone(),
        passes: args.passes.clone(),
    };
    (tier_label, config)
}

fn run_reach_if_asked(
    args: &ProgramsArgs,
    context: &Context,
    effect: &Effect,
    package: &Package,
) -> Result<Option<ReachReport>, Failure> {
    let Some(client_arg) = args.client.as_ref() else {
        return Ok(None);
    };
    let (_, cipher, source, index) = open_client_index(client_arg.as_ref(), context)?;
    let report = reach_package(effect, package, &index, &source, &cipher)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    Ok(Some(report))
}

fn generate_hlsl_map(effect: &Effect, stage_hits: &[StageHit]) -> (HlslResultMap, usize, usize) {
    let unique_keys: Vec<HlslCacheKey> = stage_hits
        .iter()
        .map(hlsl_key)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let writer = effect.program_writer();
    let generated_list: Vec<(HlslCacheKey, Result<GeneratedHlsl, String>)> = unique_keys
        .into_par_iter()
        .map(|key| {
            let mut states = States::defaults(effect);
            for &(slot, crc) in &key.fn_choices {
                if let Err(err) = states.set(slot, crc) {
                    return (key, Err(err.to_string()));
                }
            }
            for &(slot, mode) in &key.tex_modes {
                if let Err(err) = states.set(slot, mode) {
                    return (key, Err(err.to_string()));
                }
            }
            let head = RequestHead {
                layouts: key.layouts,
                encode_targets: key.encode_targets,
            };
            let bridge = BridgeRequest {
                head: &head,
                paired_entry: key.paired_entry,
            };
            let result = writer
                .program_for_request(key.entry_idx, key.stage, &states, Some(&bridge))
                .map(|program| {
                    let sha256 =
                        base16ct::lower::encode_string(&Sha256::digest(program.text.as_bytes()));
                    GeneratedHlsl {
                        entry_name: effect.name_of(key.entry_idx),
                        text: program.text,
                        sha256,
                    }
                })
                .map_err(|err| err.to_string());
            (key, result)
        })
        .collect();

    let mut generated_map: HlslResultMap = BTreeMap::new();
    let mut unique_hlsl_generated = 0usize;
    let mut hlsl_refused = 0usize;
    for (key, res) in generated_list {
        match &res {
            Ok(_) => unique_hlsl_generated += 1,
            Err(_) => hlsl_refused += 1,
        }
        generated_map.insert(key, res);
    }
    (generated_map, unique_hlsl_generated, hlsl_refused)
}

fn group_targets(
    effect: &Effect,
    stage_hits: &[StageHit],
    generated_map: &HlslResultMap,
    refusals: &mut BTreeSet<ProvenRefusal>,
) -> Result<Vec<TargetAccum>, Failure> {
    let mut targets_map: BTreeMap<(Stage, usize, String), TargetAccum> = BTreeMap::new();
    for hit in stage_hits {
        let key = hlsl_key(hit);
        match generated_map.get(&key) {
            Some(Ok(generated)) => {
                let target_key = (hit.stage, hit.program_index, generated.sha256.clone());
                if let Some(existing) = targets_map.get_mut(&target_key) {
                    if existing.text != generated.text {
                        return Err(Failure::Refused(format!(
                            "SHA-256 text mismatch for {} ({})",
                            existing.file, generated.sha256
                        )));
                    }
                    existing.merge(hit);
                } else {
                    targets_map.insert(target_key, TargetAccum::new(hit, generated));
                }
            }
            Some(Err(why)) => {
                refusals.insert(ProvenRefusal {
                    kind: "hlsl_refused",
                    stage: hit.stage.short(),
                    technique_pass: hit.technique_pass.clone(),
                    detail: format!(
                        "{} ({}): {why}",
                        effect.name_of(hit.entry_idx),
                        hit.entry_idx
                    ),
                });
            }
            None => {}
        }
    }
    Ok(targets_map.into_values().collect())
}

fn write_hlsl_files(out_dir: &Path, targets: &[TargetAccum]) -> Result<(), Failure> {
    for target in targets {
        let path = out_dir.join(&target.file);
        inputs::write(&path, target.text.as_bytes())
            .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    }
    Ok(())
}

fn compile_and_verify(
    package: &Package,
    fxc: &Disassembler,
    args: &ProgramsArgs,
    targets: Vec<TargetAccum>,
) -> Vec<(ProvenTargetEntry, TargetSliceHits)> {
    let listed = package.listed();
    let binding_mode = if args.ctab_align {
        BindingMode::ByCtabName
    } else {
        BindingMode::ExactRegister
    };
    targets
        .into_par_iter()
        .map(|target| {
            let compiled = match fxc {
                Disassembler::Unavailable(why) => Compiled::Unavailable(why.clone()),
                Disassembler::NotAsked => Compiled::Unavailable("not asked for".to_owned()),
                Disassembler::Fxc(_) => fxc.compile_entry(
                    &args.out.join(&target.file),
                    target.stage.target(),
                    &target.entry,
                    args.log.as_deref(),
                ),
            };
            let compared = evaluate_compiled_with_mode(
                &listed[target.program_index].program.code,
                compiled,
                binding_mode,
            );
            target.into_entry(compared)
        })
        .collect()
}

fn build_pass_entry_map(effect: &Effect) -> Result<PassEntryMap, ddon_client::Error> {
    let mut map: PassEntryMap = BTreeMap::new();
    for PassStage {
        technique,
        pass,
        stage,
        entry,
    } in effect.pass_stages()?
    {
        let slot = map.entry((effect.name_of(technique), pass)).or_default();
        match stage {
            Stage::Vertex => slot.0 = Some(entry),
            Stage::Pixel => slot.1 = Some(entry),
        }
    }
    Ok(map)
}

fn collect_enumerated_stage_hits(
    package: &Package,
    hits: &[ddon_client::shader_enum::EnumeratedHit],
    reached_requests: Option<&BTreeSet<u64>>,
    pass_entries: &PassEntryMap,
    refusals: &mut BTreeSet<ProvenRefusal>,
    invalid_program_refs: &mut usize,
) -> Vec<StageHit> {
    let mut out = Vec::with_capacity(hits.len() * 2);
    for hit in hits {
        let fn_choices: Vec<(usize, u32)> = hit
            .fn_choices
            .iter()
            .copied()
            .filter(|&(slot, crc)| crc != u32::try_from(slot).unwrap_or(u32::MAX))
            .collect();
        let reached_by_materials = reached_requests.map(|ids| ids.contains(&hit.request_id));
        let meta = HitMeta {
            technique: &hit.technique,
            pass: hit.pass,
            shader_index: hit.shader_index,
            request_id: hit.request_id,
            encode_targets: hit.encode_targets,
            layouts: hit.layouts,
            reached_by_materials,
        };
        push_hit_stages(
            package,
            &meta,
            fn_choices,
            hit.tex_choices.clone(),
            pass_entries,
            &mut out,
            refusals,
            invalid_program_refs,
        );
    }
    out
}

#[expect(
    clippy::too_many_arguments,
    reason = "maps material hits to stage targets alongside enumerated hits"
)]
fn collect_material_stage_hits(
    effect: &Effect,
    package: &Package,
    hits: &[MaterialHit],
    enumerated_requests: &BTreeSet<u64>,
    pass_entries: &PassEntryMap,
    out: &mut Vec<StageHit>,
    refusals: &mut BTreeSet<ProvenRefusal>,
    invalid_program_refs: &mut usize,
) {
    let defaults = States::defaults(effect);
    let fn_slots: Vec<usize> = effect
        .objects
        .iter()
        .enumerate()
        .filter_map(|(idx, obj)| {
            obj.as_ref()
                .is_some_and(|o| o.kind == FUNCTION)
                .then_some(idx)
        })
        .collect();

    for hit in hits {
        if enumerated_requests.contains(&hit.request_id) {
            continue;
        }
        let tp = format!("{}:{}", hit.technique, hit.pass);
        let mut states = defaults.clone();
        let mut state_err = None;
        for (slot_name, fn_name) in &hit.function_slots {
            let slot_h = object_id(slot_name.as_bytes()) << HANDLE_ID_SHIFT;
            let fn_h = object_id(fn_name.as_bytes()) << HANDLE_ID_SHIFT;
            if let Err(err) = states.set_function(effect, slot_h, fn_h) {
                state_err = Some(err.to_string());
                break;
            }
        }
        if state_err.is_none()
            && let Err(err) = hit.draw.apply(effect, &mut states)
        {
            state_err = Some(err.to_string());
        }
        if let Some(detail) = state_err {
            refusals.insert(ProvenRefusal {
                kind: "material_state_error",
                stage: "all",
                technique_pass: tp,
                detail,
            });
            continue;
        }
        let mut fn_choices = Vec::new();
        for &slot in &fn_slots {
            if let (Ok(crc), Ok(def)) = (states.crc(slot), defaults.crc(slot))
                && crc != def
            {
                fn_choices.push((slot, crc));
            }
        }
        let meta = HitMeta {
            technique: &hit.technique,
            pass: hit.pass,
            shader_index: hit.shader_index,
            request_id: hit.request_id,
            encode_targets: hit.encode_targets,
            layouts: hit.layouts,
            reached_by_materials: Some(true),
        };
        push_hit_stages(
            package,
            &meta,
            fn_choices,
            hit.tex_choices.clone(),
            pass_entries,
            out,
            refusals,
            invalid_program_refs,
        );
    }
}

struct HitMeta<'a> {
    technique: &'a str,
    pass: usize,
    shader_index: usize,
    request_id: u64,
    encode_targets: u32,
    layouts: [u32; 4],
    reached_by_materials: Option<bool>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "maps hit metadata, function choices, and texture modes to stage targets"
)]
fn push_hit_stages(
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
