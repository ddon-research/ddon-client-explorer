//! Shader package reachability and material-to-program mapping across a client's archives.
//!
//! Reads textures (`.tex` headers), materials (`.mrl`), the effect file (`.mfx`) and a shader
//! package (`.spkg`) through [`ArchiveIndex`] and [`ByteSource`], walks every material's
//! technique passes and draw-state combinations, and matches the hashed request IDs against
//! the package's hash table via [`Package::shader`].

mod collect;
mod draw_writes;
mod extras;
mod report;
mod shadow_cast;

use crate::container::Cipher;
use crate::core::Resource;
use crate::deps::EFFECT_FILE;
use crate::dti::extension_of;
use crate::index::{ArchiveIndex, ByteSource, EntryError, Holder, SourceName};
use crate::shader::{Effect, HANDLE_ID_SHIFT, Shader, object_id};
use crate::shader_package::key::DrawState;
use crate::shader_package::{Package, ShaderPackage};
use crate::{Error, Layout};
use collect::{
    MissedSource, build_fallback_suffixes, collect_materials, collect_reference_overrides,
    collect_textures,
};
use draw_writes::{
    SuffixSource, build_distinct_suffixes, match_requests_by_playout, precompute_draw_writes,
};
use extras::build_extra_suffixes;
use report::{assemble_report, valid_table_ids};
use shadow_cast::build_shadow_cast_suffixes;
use std::collections::{BTreeMap, BTreeSet};

pub use report::package_shader_refs;

/// High 20 bits of a shader object handle (`id << 12`).
const ID_BITS: u32 = 0xffff_f000;
/// Path of the PC root shader archive relative to the native folder.
const ROOT_ARCHIVE: &str = "sa/dx9/root.arc";
/// Loose fallback path of the PC root shader package relative to the native folder.
const ROOT_LOOSE: &str = "sa/dx9/root/sc/dx9/root.spkg";

/// Why reading a shader package failed.
#[derive(Debug, thiserror::Error)]
pub enum PackageReadError {
    /// Reading a loose package file failed.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// Reading a package archive entry failed.
    #[error("{0}")]
    Entry(#[from] EntryError),
    /// Parsing the shader package failed.
    #[error("{0}")]
    Parse(#[from] Error),
}

/// Why shader reachability analysis could not complete.
#[derive(Debug, thiserror::Error)]
pub enum ReachError {
    /// Reading the effect file failed.
    #[error("the effect file {path} could not be read: {source}")]
    EffectIo {
        /// Effect file path.
        path: String,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Parsing the effect file failed.
    #[error("the effect file {path} did not parse: {source}")]
    EffectParse {
        /// Effect file path.
        path: String,
        /// Underlying schema error.
        #[source]
        source: Error,
    },
    /// The effect file did not have a supported version.
    #[error("the effect file {path} did not parse: the effect file is not version 33")]
    EffectUnsupportedVersion {
        /// Effect file path.
        path: String,
    },
    /// No root shader package was found in the index.
    #[error("no root shader package was found in the client index")]
    MissingRootPackage,
    /// Reading or parsing a shader package failed.
    #[error("the shader package {path} could not be read: {source}")]
    PackageRead {
        /// Package entry or file path.
        path: String,
        /// Underlying read or parse error.
        #[source]
        source: PackageReadError,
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

/// Reads the client's PC effect file (`usershader/DDOShaderPackage.mfx`) through `source`.
pub fn read_effect(source: &dyn ByteSource) -> Result<Effect, ReachError> {
    let name = SourceName::Loose(EFFECT_FILE.to_owned());
    let bytes = source.read(&name).map_err(|source| ReachError::EffectIo {
        path: EFFECT_FILE.to_owned(),
        source,
    })?;
    let shader = Shader::read(&bytes, Layout::Pc).map_err(|source| ReachError::EffectParse {
        path: EFFECT_FILE.to_owned(),
        source,
    })?;
    shader
        .effect()
        .cloned()
        .ok_or_else(|| ReachError::EffectUnsupportedVersion {
            path: EFFECT_FILE.to_owned(),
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
                    source: PackageReadError::Entry(error),
                })?;
        return ShaderPackage::read(&bytes, Layout::Pc).map_err(|error| ReachError::PackageRead {
            path,
            source: PackageReadError::Parse(error),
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
                source: PackageReadError::Io(error),
            })?;
        return ShaderPackage::read(&bytes, Layout::Pc).map_err(|error| ReachError::PackageRead {
            path: loose.clone(),
            source: PackageReadError::Parse(error),
        });
    }
    Err(ReachError::MissingRootPackage)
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
    let heads: Vec<[u32; 4]> = unique_layout_heads(package);
    let (textures, textures_read, by_inner) = collect_textures(index, source, cipher);
    let (mrl_tally, mut sets) = collect_materials(effect, index, source, cipher, &by_inner);
    let brdf = effect
        .object_index_by_handle(object_id(b"FBRDF") << HANDLE_ID_SHIFT)
        .map_err(|_| ReachError::MissingObject { name: "FBRDF" })?;
    let brdf_ok = collect_brdf_ok(effect);
    let writes = precompute_draw_writes(effect, brdf, &sets);
    let distinct = build_distinct_suffixes(effect, brdf, &brdf_ok, &sets, &writes);
    let mut distinct_vec: Vec<(Vec<u32>, SuffixSource)> = distinct.into_iter().collect();
    let base_len = distinct_vec.len();
    let extra_vec: Vec<(Vec<u32>, SuffixSource)> =
        build_extra_suffixes(effect, brdf, &brdf_ok, &sets, &writes, &distinct_vec)
            .into_iter()
            .map(|es| (es.words, es.source))
            .collect();
    distinct_vec.extend(extra_vec);
    let shadow_proj = build_shadow_cast_suffixes(effect, &sets, sets.len());
    sets.extend(shadow_proj.sets);
    distinct_vec.extend(shadow_proj.suffixes);
    let mut found = match_requests_by_playout(package, &distinct_vec, &valid_ids);
    let ref_overrides = collect_reference_overrides(effect);
    if !ref_overrides.is_empty() {
        let matched: BTreeSet<usize> = found.iter().map(|m| m.suffix_index).collect();
        let missed: Vec<MissedSource> = distinct_vec[..base_len]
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
                    extra_writes: Vec::new(),
                },
            )
        })
        .collect();
        if !fallback_vec.is_empty() {
            let offset = distinct_vec.len();
            let mut fallback_found = match_requests_by_playout(package, &fallback_vec, &valid_ids);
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

fn unique_layout_heads(package: &Package) -> Vec<[u32; 4]> {
    package
        .inputs
        .iter()
        .map(|input| input.layouts)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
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
