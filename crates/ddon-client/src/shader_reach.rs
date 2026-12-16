//! Shader package reachability and material-to-program mapping across a client's archives.
//!
//! Reads textures (`.tex` headers), materials (`.mrl`), the effect file (`.mfx`) and a shader
//! package (`.spkg`) through [`ArchiveIndex`] and [`ByteSource`], walks every material's
//! technique passes and draw-state combinations, and matches the hashed request IDs against
//! the package's hash table via [`Package::shader`].

mod collect;

use crate::container::Cipher;
use crate::core::Resource;
use crate::deps::EFFECT_FILE;
use crate::dti::extension_of;
use crate::index::{ArchiveIndex, ByteSource, Holder, SourceName, parallel};
use crate::shader::{Effect, HANDLE_ID_SHIFT, Shader, object_id};
use crate::shader_package::key::{
    AmbientMask, DeferredLight, Dissolve, DrawState, Lighting, PASS_TRANSPARENT, RequestHead,
    States, request_words, shader_id,
};
use crate::shader_package::{Package, Shader as PackageShader, ShaderPackage};
use crate::{Error, Layout};
use collect::{
    DrawWrites, MaterialDrawInfo, MaterialSet, MaterialTally, MissedSource, RefOverride,
    build_fallback_suffixes, build_material_hit, collect_materials, collect_reference_overrides,
    collect_textures, enumerate_draws,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// High 20 bits of a shader object handle (`id << 12`).
const ID_BITS: u32 = 0xffff_f000;
/// Sentinel value placed in every state slot when measuring which slots a [`DrawState`] writes.
const SENTINEL: u32 = 0xffff_ffff;
/// Path of the PC root shader archive relative to the native folder.
const ROOT_ARCHIVE: &str = "sa/dx9/root.arc";
/// Loose fallback path of the PC root shader package relative to the native folder.
const ROOT_LOOSE: &str = "sa/dx9/root/sc/dx9/root.spkg";

/// Why shader reachability analysis could not complete.
#[derive(Debug, thiserror::Error)]
pub enum ReachError {
    /// Reading the effect file failed.
    #[error("the effect file {path} could not be read: {why}")]
    EffectIo {
        /// Effect file path.
        path: String,
        /// Underlying error text.
        why: String,
    },
    /// Parsing the effect file failed.
    #[error("the effect file {path} did not parse: {why}")]
    EffectParse {
        /// Effect file path.
        path: String,
        /// Underlying error text.
        why: String,
    },
    /// No root shader package was found in the index.
    #[error("no root shader package was found in the client index")]
    MissingRootPackage,
    /// Reading or parsing a shader package failed.
    #[error("the shader package {path} could not be read: {why}")]
    PackageRead {
        /// Package entry or file path.
        path: String,
        /// Underlying error text.
        why: String,
    },
    /// A required shader object was absent from the effect file.
    #[error("the effect file has no {name} object")]
    MissingObject {
        /// Object name.
        name: &'static str,
    },
    /// A schema operation failed.
    #[error("{0}")]
    Client(#[from] Error),
}

/// One `SHADER` record in a package that references a compiled program via [`Package::shader`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderRecordRef {
    /// Index in [`Package::shaders`].
    pub shader_index: usize,
    /// `SHADER::desc`.
    pub desc: u32,
    /// `SHADER::pvs`.
    pub pvs: u64,
    /// `SHADER::pps`.
    pub pps: u64,
    /// `SHADER::playout`.
    pub playout: u64,
    /// Request IDs in `Package::tables` that resolve to this shader via [`Package::shader`].
    pub request_ids: Vec<u64>,
}

/// One material request ID that hit an entry in the package's shader table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialHit {
    /// 64-bit hashed request ID.
    pub request_id: u64,
    /// Index of the matched `SHADER` in [`Package::shaders`].
    pub shader_index: usize,
    /// Technique name from the effect file.
    pub technique: String,
    /// Pass index within the technique.
    pub pass: usize,
    /// Draw-state switches that produced the request.
    pub draw: DrawState,
    /// Input-layout handles in the request head.
    pub layouts: [u32; 4],
    /// `encode_targets` in the request head.
    pub encode_targets: u32,
    /// Material function slots set to a function other than their default (`slot -> function`).
    pub function_slots: BTreeMap<String, String>,
    /// Active texture-slot assignments `(texture_obj_idx, crc_word)`, sorted by object index.
    pub tex_choices: Vec<(usize, u32)>,
}

/// Reachability counts and matched request hits for a shader package across a client's materials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReachReport {
    /// Number of texture entries inspected.
    pub textures: usize,
    /// Number of texture headers parsed.
    pub textures_read: usize,
    /// Number of material files inspected.
    pub material_files: usize,
    /// Number of material files that failed to read as version 34.
    pub material_files_unread: usize,
    /// Total materials across read material files.
    pub materials: usize,
    /// Materials whose DTI class or technique was not found in the effect file.
    pub unnamed_materials: usize,
    /// Distinct `(technique, states, draw info)` tuples across all materials.
    pub distinct_sets: usize,
    /// Distinct post-head stage word suffixes generated.
    pub distinct_suffixes: usize,
    /// Distinct input-layout tuples in the package's `ia_list`.
    pub heads: usize,
    /// Distinct valid request IDs in the package's hash table.
    pub total_requests: usize,
    /// Distinct request IDs reached by materials and draw states.
    pub reached_requests: BTreeSet<u64>,
    /// Total `SHADER` records in the package.
    pub total_shaders: usize,
    /// Distinct `SHADER` indices reached.
    pub reached_shaders: BTreeSet<usize>,
    /// Total vertex programs in the package.
    pub total_vertex: usize,
    /// Distinct vertex program indices reached.
    pub reached_vertex: BTreeSet<usize>,
    /// Total pixel programs in the package.
    pub total_pixel: usize,
    /// Distinct pixel program indices reached.
    pub reached_pixel: BTreeSet<usize>,
    /// Reached request count per technique name (counted by each reached suffix's first set).
    pub by_technique: BTreeMap<String, usize>,
    /// Deduplicated material request hits (`(request_id, shader_index)` sorted).
    pub hits: Vec<MaterialHit>,
}

type SlotWrites = Vec<(usize, u32)>;

/// Reads the client's PC effect file (`usershader/DDOShaderPackage.mfx`) through `source`.
pub fn read_effect(source: &dyn ByteSource) -> Result<Effect, ReachError> {
    let name = SourceName::Loose(EFFECT_FILE.to_owned());
    let bytes = source.read(&name).map_err(|error| ReachError::EffectIo {
        path: EFFECT_FILE.to_owned(),
        why: error.to_string(),
    })?;
    let shader = Shader::read(&bytes, Layout::Pc).map_err(|error| ReachError::EffectParse {
        path: EFFECT_FILE.to_owned(),
        why: error.to_string(),
    })?;
    shader
        .effect()
        .cloned()
        .ok_or_else(|| ReachError::EffectParse {
            path: EFFECT_FILE.to_owned(),
            why: "the effect file is not version 33".to_owned(),
        })
}

/// Finds and reads the PC root shader package (`root.spkg`) from `index` through `source`.
pub fn find_root_package(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
) -> Result<ShaderPackage, ReachError> {
    let is_spkg = |holder: &Holder| extension_of(holder.info.type_id) == ShaderPackage::EXTENSION;
    let is_root_name = |holder: &Holder| {
        holder
            .info
            .path_text()
            .to_ascii_lowercase()
            .contains("root")
    };
    let holder = index
        .entries()
        .find(|holder| {
            is_spkg(holder)
                && is_root_name(holder)
                && index
                    .archive_of(holder)
                    .replace('\\', "/")
                    .eq_ignore_ascii_case(ROOT_ARCHIVE)
        })
        .or_else(|| {
            index
                .entries()
                .find(|holder| is_spkg(holder) && is_root_name(holder))
        });
    if let Some(holder) = holder {
        let path = format!("{}:{}", index.archive_of(holder), holder.info.path_text());
        let bytes =
            index
                .read_entry(holder, source, cipher)
                .map_err(|error| ReachError::PackageRead {
                    path: path.clone(),
                    why: error.to_string(),
                })?;
        return ShaderPackage::read(&bytes, Layout::Pc).map_err(|error| ReachError::PackageRead {
            path,
            why: error.to_string(),
        });
    }
    if let Some(loose) = index
        .loose()
        .iter()
        .find(|path| path.replace('\\', "/").eq_ignore_ascii_case(ROOT_LOOSE))
    {
        let bytes = source
            .read(&SourceName::Loose(loose.clone()))
            .map_err(|error| ReachError::PackageRead {
                path: loose.clone(),
                why: error.to_string(),
            })?;
        return ShaderPackage::read(&bytes, Layout::Pc).map_err(|error| ReachError::PackageRead {
            path: loose.clone(),
            why: error.to_string(),
        });
    }
    Err(ReachError::MissingRootPackage)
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

/// Computes all shader request IDs in `package` reached by the client's materials in `index`
/// under `effect`, reading archives in place via `source`.
pub fn reach_package(
    effect: &Effect,
    package: &Package,
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
) -> Result<ReachReport, ReachError> {
    let valid_ids = valid_table_ids(package);
    let heads: Vec<[u32; 4]> = package
        .inputs
        .iter()
        .map(|input| input.layouts)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let (textures, textures_read, by_inner) = collect_textures(index, source, cipher);
    let (mrl_tally, sets) = collect_materials(effect, index, source, cipher, &by_inner);
    let brdf = effect
        .object_index_by_handle(object_id(b"FBRDF") << HANDLE_ID_SHIFT)
        .map_err(|_| ReachError::MissingObject { name: "FBRDF" })?;
    let brdf_ok = collect_brdf_ok(effect);
    let writes = precompute_draw_writes(effect, brdf, &sets);
    let distinct = build_distinct_suffixes(effect, brdf, &brdf_ok, &sets, &writes);
    let mut distinct_vec: Vec<(Vec<u32>, SuffixSource)> = distinct.into_iter().collect();
    let mut found = match_requests(&distinct_vec, &heads, &valid_ids);
    let ref_overrides = collect_reference_overrides(effect);
    if !ref_overrides.is_empty() {
        let matched: BTreeSet<usize> = found.iter().map(|m| m.suffix_index).collect();
        let missed: Vec<MissedSource> = distinct_vec
            .iter()
            .enumerate()
            .filter(|(di, _)| !matched.contains(di))
            .map(|(_, (_, src))| MissedSource {
                set: src.set,
                pass: src.pass,
                draw: src.draw,
            })
            .collect();
        let fallback_vec: Vec<(Vec<u32>, SuffixSource)> = build_fallback_suffixes(
            effect,
            brdf,
            &brdf_ok,
            &sets,
            &writes,
            &missed,
            &ref_overrides,
        )
        .into_iter()
        .map(|fs| {
            (
                fs.words,
                SuffixSource {
                    set: fs.set,
                    pass: fs.pass,
                    draw: fs.draw,
                    applied_refs: fs.applied_refs,
                },
            )
        })
        .collect();
        if !fallback_vec.is_empty() {
            let offset = distinct_vec.len();
            let mut fallback_found = match_requests(&fallback_vec, &heads, &valid_ids);
            for item in &mut fallback_found {
                item.suffix_index += offset;
            }
            distinct_vec.extend(fallback_vec);
            found.extend(fallback_found);
        }
    }
    Ok(assemble_report(
        effect,
        package,
        &valid_ids,
        &heads,
        textures,
        textures_read,
        mrl_tally,
        &sets,
        &writes,
        brdf,
        &brdf_ok,
        &distinct_vec,
        &found,
    ))
}

fn collect_brdf_ok(effect: &Effect) -> BTreeSet<usize> {
    ["FBRDF", "FBRDFHalfLambert"]
        .iter()
        .filter_map(|name| {
            effect
                .object_index_by_handle(object_id(name.as_bytes()) << HANDLE_ID_SHIFT)
                .ok()
        })
        .collect()
}

#[derive(Clone)]
struct SuffixSource {
    set: usize,
    pass: usize,
    draw: DrawState,
    applied_refs: Vec<RefOverride>,
}

struct RequestMatch {
    id: u64,
    shader_index: usize,
    suffix_index: usize,
    layouts: [u32; 4],
    encode_targets: u32,
}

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

fn valid_table_ids(package: &Package) -> HashMap<u64, usize> {
    let mut ids = HashMap::with_capacity(package.tables.len());
    for entry in &package.tables {
        if let Ok(shader) = package.shader(entry.id)
            && let Some(shader_index) = shader_index_of(package, shader, entry.index)
        {
            ids.insert(entry.id, shader_index);
        }
    }
    ids
}

fn build_object_id_map(effect: &Effect) -> HashMap<u32, usize> {
    let mut map = HashMap::with_capacity(effect.objects.len());
    for (index, object) in effect.objects.iter().enumerate() {
        if let Some(name) = object.as_ref().and_then(|o| o.name.as_ref()) {
            map.entry(object_id(name.as_bytes())).or_insert(index);
        }
    }
    map
}

fn apply_draw_indexed(
    effect: &Effect,
    by_id: &HashMap<u32, usize>,
    draw: &DrawState,
    brdf: usize,
    states: &mut States,
) -> Option<()> {
    let resolve = |name: &str| -> Option<(u32, usize)> {
        let id = object_id(name.as_bytes());
        let index = *by_id.get(&id)?;
        Some((id << HANDLE_ID_SHIFT, index))
    };
    let set_fn = |states: &mut States, slot: &str, function: &str| -> Option<()> {
        let (slot_h, at) = resolve(slot)?;
        let (fn_h, idx) = resolve(function)?;
        let idx_u32 = u32::try_from(idx).ok()?;
        states.set(at, ((slot_h ^ fn_h) & ID_BITS) | idx_u32).ok()
    };
    for choice in draw.choices() {
        set_fn(states, choice.slot, choice.function)?;
    }
    let deferred_list = draw.deferred_choices();
    let deferred = !deferred_list.is_empty() && {
        let brdf_idx = usize::try_from(states.crc(brdf).ok()? & 0xfff).ok()?;
        let name = effect.name_of(brdf_idx);
        name == "FBRDF" || name == "FBRDFHalfLambert"
    };
    if deferred {
        for choice in deferred_list {
            set_fn(states, choice.slot, choice.function)?;
        }
    }
    let mut targets_set = |name: &str| -> Option<()> {
        let (h, at) = resolve(name)?;
        states.set(at, h & ID_BITS).ok()
    };
    if draw.dissolve == Dissolve::Texture {
        targets_set("tNoise")?;
    }
    if draw.ambient_mask == AmbientMask::On && (draw.scene_pass == 12 || draw.scene_pass == 13) {
        targets_set("tAmbientMaskMap")?;
    }
    if deferred {
        targets_set("tLightAccumulationTexture0")?;
        if draw.lighting == Lighting::Deferred(DeferredLight::SeparateSpecular) {
            targets_set("tLightAccumulationTexture1")?;
        }
        if draw.scene_pass == PASS_TRANSPARENT {
            let _ = targets_set("tDSFBuffer");
        }
    }
    Some(())
}

fn precompute_draw_writes(
    effect: &Effect,
    brdf: usize,
    sets: &[MaterialSet],
) -> BTreeMap<MaterialDrawInfo, Vec<DrawWrites>> {
    let infos: Vec<MaterialDrawInfo> = sets
        .iter()
        .map(|s| s.info)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let per_info: Vec<(MaterialDrawInfo, Vec<DrawState>)> = infos
        .iter()
        .map(|&info| (info, enumerate_draws(info)))
        .collect();
    let mut unique_draws: Vec<DrawState> = Vec::new();
    let mut seen_draws = std::collections::HashSet::new();
    for (_, list) in &per_info {
        for &draw in list {
            let key = format!("{draw:?}");
            if seen_draws.insert(key) {
                unique_draws.push(draw);
            }
        }
    }
    let by_id = build_object_id_map(effect);
    let n = effect.objects.len();
    let brdf_default = u32::try_from(brdf).unwrap_or(0);
    let computed: Vec<Option<(SlotWrites, SlotWrites)>> = parallel(&unique_draws, |draw| {
        let apply_with_brdf = |brdf_crc: u32| -> Option<SlotWrites> {
            let mut states = States::defaults(effect);
            for i in 0..n {
                let _ = states.set(i, SENTINEL);
            }
            let _ = states.set(brdf, brdf_crc);
            apply_draw_indexed(effect, &by_id, draw, brdf, &mut states)?;
            Some(
                (0..n)
                    .filter_map(|i| {
                        let c = states.crc(i).ok()?;
                        (c != SENTINEL && !(i == brdf && c == brdf_crc)).then_some((i, c))
                    })
                    .collect(),
            )
        };
        Some((apply_with_brdf(brdf_default)?, apply_with_brdf(0)?))
    });
    let mut by_draw_key: HashMap<String, (SlotWrites, SlotWrites)> =
        HashMap::with_capacity(unique_draws.len());
    for (draw, result) in unique_draws.into_iter().zip(computed) {
        if let Some(writes) = result {
            by_draw_key.insert(format!("{draw:?}"), writes);
        }
    }
    per_info
        .into_iter()
        .map(|(info, draws)| {
            let resolved = draws
                .into_iter()
                .filter_map(|draw| {
                    let (ok, not_ok) = by_draw_key.get(&format!("{draw:?}"))?;
                    Some(DrawWrites {
                        draw,
                        ok: ok.clone(),
                        not_ok: not_ok.clone(),
                    })
                })
                .collect();
            (info, resolved)
        })
        .collect()
}

fn build_distinct_suffixes(
    effect: &Effect,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
    sets: &[MaterialSet],
    writes: &BTreeMap<MaterialDrawInfo, Vec<DrawWrites>>,
) -> BTreeMap<Vec<u32>, SuffixSource> {
    let empty = RequestHead {
        layouts: [0; 4],
        encode_targets: 0,
    };
    let indexed: Vec<(usize, &MaterialSet)> = sets.iter().enumerate().collect();
    let per_set = parallel(&indexed, |&(si, set)| {
        let mut out = BTreeMap::new();
        let Some(passes) = effect
            .objects
            .get(set.technique)
            .and_then(Option::as_ref)
            .and_then(|obj| obj.passes().ok())
        else {
            return out;
        };
        let mut base = States::defaults(effect);
        for (i, crc) in set.crcs.iter().enumerate() {
            let _ = base.set(i, *crc);
        }
        let allowed = set
            .crcs
            .get(brdf)
            .and_then(|crc| usize::try_from(crc & 0xfff).ok())
            .is_some_and(|idx| brdf_ok.contains(&idx));
        let Some(draw_list) = writes.get(&set.info) else {
            return out;
        };
        for (pi, pass) in passes.iter().enumerate() {
            for entry in draw_list {
                let mut states = base.clone();
                for &(i, c) in if allowed { &entry.ok } else { &entry.not_ok } {
                    let _ = states.set(i, c);
                }
                let Ok(words) = request_words(effect, pass, &states, &empty) else {
                    continue;
                };
                if let Some(suffix) = words.get(1..) {
                    out.entry(suffix.to_vec()).or_insert(SuffixSource {
                        set: si,
                        pass: pi,
                        draw: entry.draw,
                        applied_refs: Vec::new(),
                    });
                }
            }
        }
        out
    });
    let mut distinct: BTreeMap<Vec<u32>, SuffixSource> = BTreeMap::new();
    for map in per_set {
        for (words, at) in map {
            distinct.entry(words).or_insert(at);
        }
    }
    distinct
}

fn match_requests(
    distinct: &[(Vec<u32>, SuffixSource)],
    heads: &[[u32; 4]],
    valid_ids: &HashMap<u64, usize>,
) -> Vec<RequestMatch> {
    let indexed: Vec<(usize, &Vec<u32>)> = distinct
        .iter()
        .enumerate()
        .map(|(di, (stage, _))| (di, stage))
        .collect();
    let chunks = parallel(&indexed, |&(di, stage)| {
        let mut hits = Vec::new();
        let mut words = Vec::with_capacity(5 + stage.len());
        for &layouts in heads {
            words.clear();
            for (slot, &handle) in layouts.iter().enumerate() {
                if handle != 0 {
                    let slot_bits = u32::try_from(slot).unwrap_or(0);
                    words.push((handle & ID_BITS) | slot_bits);
                }
            }
            let et_pos = words.len();
            words.push(0);
            words.extend_from_slice(stage);
            for et in 0..64u32 {
                words[et_pos] = et;
                let id = shader_id(&words);
                if let Some(&shader_index) = valid_ids.get(&id) {
                    hits.push(RequestMatch {
                        id,
                        shader_index,
                        suffix_index: di,
                        layouts,
                        encode_targets: et,
                    });
                }
            }
        }
        hits
    });
    let mut found = Vec::new();
    for chunk in chunks {
        found.extend(chunk);
    }
    found
}

#[expect(
    clippy::too_many_arguments,
    reason = "assembles the final report from the pipeline stages without copying intermediate maps"
)]
fn assemble_report(
    effect: &Effect,
    package: &Package,
    valid_ids: &HashMap<u64, usize>,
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
