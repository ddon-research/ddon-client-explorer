//! Package table indexing and [`ReachReport`] assembly for [`super::reach_package`].

use super::collect::{
    DrawWrites, MaterialDrawInfo, MaterialSet, MaterialTally, build_material_hit,
};
use super::draw_writes::{RequestMatch, SuffixSource};
use super::{MaterialHit, ReachReport, ShaderRecordRef};
use crate::shader::Effect;
use crate::shader_package::key::States;
use crate::shader_package::{Package, Shader as PackageShader};
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::collections::{BTreeMap, BTreeSet};

fn shader_index_of(package: &Package, shader: &PackageShader, hint: u32) -> Option<usize> {
    if let Some(index) = usize::try_from(hint).ok()
        && package
            .shaders
            .get(index)
            .is_some_and(|candidate| std::ptr::eq(candidate, shader))
    {
        return Some(index);
    }
    package
        .shaders
        .iter()
        .position(|candidate| std::ptr::eq(candidate, shader))
}

pub(super) fn valid_table_ids(package: &Package) -> FxHashMap<u64, usize> {
    let mut ids = FxHashMap::with_capacity_and_hasher(package.tables.len(), FxBuildHasher);
    for entry in &package.tables {
        if let Ok(shader) = package.shader(entry.id)
            && let Some(shader_index) = shader_index_of(package, shader, entry.index)
        {
            ids.insert(entry.id, shader_index);
        }
    }
    ids
}

/// Maps each global program index (`0..vertex.len() + pixel.len() + geometry.len()`) in
/// `package` to the `SHADER` records referencing it via [`Package::shader`].
pub fn package_shader_refs(package: &Package) -> BTreeMap<usize, Vec<ShaderRecordRef>> {
    let mut by_shader: BTreeMap<usize, BTreeSet<u64>> = BTreeMap::new();
    for entry in &package.tables {
        if let Ok(shader) = package.shader(entry.id)
            && let Some(shader_index) = shader_index_of(package, shader, entry.index)
        {
            by_shader.entry(shader_index).or_default().insert(entry.id);
        }
    }
    let mut by_program: BTreeMap<usize, Vec<ShaderRecordRef>> = BTreeMap::new();
    let vertex_count = package.vertex.len();
    let pixel_count = package.pixel.len();
    let geometry_count = package.geometry.len();
    for (shader_index, request_ids) in by_shader {
        let Some(shader) = package.shaders.get(shader_index) else {
            continue;
        };
        let record = ShaderRecordRef {
            shader_index,
            desc: shader.desc,
            pvs: shader.pvs.0,
            pps: shader.pps.0,
            playout: shader.playout.0,
            request_ids: request_ids.into_iter().collect(),
        };
        if let Ok(vs) = usize::try_from(shader.pvs.0)
            && vs < vertex_count
        {
            by_program.entry(vs).or_default().push(record.clone());
        }
        if let Ok(ps) = usize::try_from(shader.pps.0)
            && ps < pixel_count
        {
            by_program
                .entry(vertex_count + ps)
                .or_default()
                .push(record.clone());
        }
        if geometry_count > 0
            && let Ok(gs) = usize::try_from(shader.stage_programs[0].0)
            && gs < geometry_count
        {
            by_program
                .entry(vertex_count + pixel_count + gs)
                .or_default()
                .push(record);
        }
    }
    by_program
}

#[expect(
    clippy::too_many_arguments,
    reason = "assembles the final report from the pipeline stages without copying intermediate maps"
)]
pub(super) fn assemble_report(
    effect: &Effect,
    package: &Package,
    valid_ids: &FxHashMap<u64, usize>,
    heads: &[[u32; 4]],
    textures: usize,
    textures_read: usize,
    mrl_tally: MaterialTally,
    sets: &[MaterialSet],
    writes: &BTreeMap<MaterialDrawInfo, Vec<DrawWrites>>,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
    distinct: &[(Vec<u32>, SuffixSource)],
    found: &[RequestMatch],
) -> ReachReport {
    let defaults = States::defaults(effect);
    let mut reached_requests = BTreeSet::new();
    let mut reached_shaders = BTreeSet::new();
    let mut by_tech_ids: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    let mut hits_map: BTreeMap<(u64, usize), MaterialHit> = BTreeMap::new();

    for hit in found {
        reached_requests.insert(hit.id);
        reached_shaders.insert(hit.shader_index);
        let source = &distinct[hit.suffix_index].1;
        let set = &sets[source.set];
        let technique = effect.name_of(set.technique);
        by_tech_ids
            .entry(technique.clone())
            .or_default()
            .insert(hit.id);
        hits_map
            .entry((hit.id, hit.shader_index))
            .or_insert_with(|| {
                build_material_hit(
                    effect,
                    &defaults,
                    hit.id,
                    hit.shader_index,
                    hit.layouts,
                    hit.encode_targets,
                    set,
                    source.pass,
                    source.draw,
                    &source.applied_refs,
                    &source.extra_writes,
                    writes,
                    brdf,
                    brdf_ok,
                )
            });
    }

    let mut reached_vertex = BTreeSet::new();
    let mut reached_pixel = BTreeSet::new();
    for &shader_index in &reached_shaders {
        if let Some(shader) = package.shaders.get(shader_index) {
            if let Ok(vs) = usize::try_from(shader.pvs.0) {
                reached_vertex.insert(vs);
            }
            if let Ok(ps) = usize::try_from(shader.pps.0) {
                reached_pixel.insert(ps);
            }
        }
    }

    let by_technique = by_tech_ids
        .into_iter()
        .map(|(name, ids)| (name, ids.len()))
        .collect();

    ReachReport {
        textures,
        textures_read,
        material_files: mrl_tally.files,
        material_files_unread: mrl_tally.unread,
        materials: mrl_tally.materials,
        unnamed_materials: mrl_tally.unnamed,
        distinct_sets: sets.len(),
        distinct_suffixes: distinct.len(),
        heads: heads.len(),
        total_requests: valid_ids.len(),
        reached_requests,
        total_shaders: package.shaders.len(),
        reached_shaders,
        total_vertex: package.vertex.len(),
        reached_vertex,
        total_pixel: package.pixel.len(),
        reached_pixel,
        by_technique,
        hits: hits_map.into_values().collect(),
    }
}
