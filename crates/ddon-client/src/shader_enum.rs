//! Streamed CPU enumeration of shader request keys from an effect file (`.mfx`) against a
//! shader package (`.spkg`) hash table.
//!
//! Separates function-slot branching from texture-slot products, streams suffix XOR combinations
//! via GF(2) head-suffix linearity (`crc(head || suffix) == A_n(crc(head)) ^ crc_0(suffix)`),
//! filters high-half CRC candidates through either a `playout`-paired 16 MiB Bloom filter or an
//! unfiltered 512 MiB bitset, checks FNV-1 low halves inline, and confirms every hit through
//! [`ddon_schema::shader_package::key::request_words`] and
//! [`ddon_schema::shader_package::key::shader_id`].

pub(crate) mod crc_gf2;
mod eval;
mod matcher;
mod model;
mod walk;

use crate::Error;
use crate::shader::Effect;
use crate::shader_package::Package;
use crate::shader_package::key::{RequestHead, States};
use crc_gf2::CrcGf2;
use matcher::PackageIndex;
use model::{EffectModel, select_passes};
use std::collections::{BTreeMap, BTreeSet};
use walk::{RunEnv, run_enumeration};

/// The seven techniques above a `10^12` union census whose exact suffix space is under `4e7`.
pub const TIER1_TECHNIQUES: [&str; 7] = [
    "TMaterialVelocity",
    "TMaterialNull",
    "TModelFog",
    "TReCalcNormal",
    "TMaterialDummyPicker",
    "TMaterialOutline",
    "TMaterialDummy",
];

/// The five large-suffix tractable techniques (`1.4e9` to `1.2e10` suffixes each).
pub const TIER2_TECHNIQUES: [&str; 5] = [
    "TMaterialConstant",
    "TDeferredLighting",
    "TBrowserFont",
    "TGPUParticle",
    "TInfParticle",
];

/// High-half CRC candidate filtering strategy for suffix lengths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterMode {
    /// Pair each table entry only with input-layout heads matching its shader's `playout`,
    /// probing a 16 MiB Bloom filter per suffix length.
    #[default]
    PlayoutBloom,
    /// Pair every table entry with every input-layout head in the package, probing an exact
    /// 512 MiB bitset per suffix length.
    UnfilteredBitset,
}

/// Predefined technique tier selection for [`enumerate_package`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Techniques whose union census space is at most `10^12`.
    Small,
    /// The seven techniques in [`TIER1_TECHNIQUES`].
    Tier1,
    /// The five techniques in [`TIER2_TECHNIQUES`].
    Tier2,
    /// [`Tier::Small`], [`Tier::Tier1`], [`Tier::Tier2`], and `TSoftBody` passes excluding pass 20.
    AllTractable,
}

/// Configuration for [`enumerate_package`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnumConfig {
    /// High-half CRC filter mode.
    pub mode: FilterMode,
    /// Tier to select when `techniques` is empty (defaults to [`Tier::Tier1`] when `None`).
    pub tier: Option<Tier>,
    /// Explicit technique names to enumerate; empty selects by `tier`.
    pub techniques: Vec<String>,
    /// Optional pass indices to restrict each selected technique to.
    pub passes: Option<Vec<usize>>,
}

/// Why streamed shader enumeration could not complete.
#[derive(Debug, thiserror::Error)]
pub enum EnumError {
    /// A function's dependency chain exceeded the maximum depth of 64.
    #[error("a function's dependencies chain deeper than 64 functions")]
    DependencyCycle,
    /// The package exceeds the 16-bit head or table index limit (`65,536`).
    #[error(
        "package has {heads} heads and {entries} table entries, exceeding the 65536 index limit"
    )]
    TableTooLarge {
        /// Number of expanded request heads.
        heads: usize,
        /// Number of non-zero table entries.
        entries: usize,
    },
    /// A technique name in [`EnumConfig::techniques`] was not found in the effect file.
    #[error("no technique named {0:?} in the effect file")]
    UnknownTechnique(String),
    /// A function leaf has more distinct texture slots than the 32-bit subset mask supports.
    #[error("technique {technique} has {count} distinct texture slots in one leaf (max 32)")]
    TooManyTextureSlots {
        /// Technique name.
        technique: String,
        /// Distinct texture slot count.
        count: usize,
    },
    /// A suffix exceeded the cached length-table bound.
    #[error("suffix length {len} exceeds the 127-word table limit")]
    SuffixTooLong {
        /// Observed suffix word length.
        len: usize,
    },
    /// A schema operation failed while verifying a matched request.
    #[error("{0}")]
    Schema(#[from] Error),
}

/// One confirmed request match against the package's hash table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumeratedHit {
    /// Matched 64-bit request ID in `Package::tables`.
    pub request_id: u64,
    /// Index of the matched `SHADER` in `Package::shaders`.
    pub shader_index: usize,
    /// Technique name from the effect file.
    pub technique: String,
    /// Pass index within the technique.
    pub pass: usize,
    /// Request head words (`layouts` + `encode_targets`).
    pub head_words: Vec<u32>,
    /// Post-head stage and texture suffix words.
    pub suffix_words: Vec<u32>,
    /// Input-layout handles in the request head.
    pub layouts: [u32; 4],
    /// `encode_targets` in the request head.
    pub encode_targets: u32,
    /// Non-default and branched function-slot assignments `(object_index, state_crc)`, sorted
    /// by object index.
    pub fn_choices: Vec<(usize, u32)>,
    /// Active texture-slot assignments `(object_index, state_word)`, sorted by object index.
    pub tex_choices: Vec<(usize, u32)>,
}

impl EnumeratedHit {
    /// Builds [`States`] from `effect`'s defaults with `fn_choices` and `tex_choices` applied.
    pub fn build_states(&self, effect: &Effect) -> Result<States, EnumError> {
        let mut states = States::defaults(effect);
        for &(slot, crc_val) in &self.fn_choices {
            states.set(slot, crc_val)?;
        }
        for &(tex_obj, tex_word) in &self.tex_choices {
            states.set(tex_obj, tex_word)?;
        }
        Ok(states)
    }

    /// Returns the [`RequestHead`] (`layouts` and `encode_targets`) for this hit.
    pub const fn request_head(&self) -> RequestHead {
        RequestHead {
            layouts: self.layouts,
            encode_targets: self.encode_targets,
        }
    }
}

/// Per-technique enumeration counts and matched request IDs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TechniqueSummary {
    /// Number of passes enumerated for this technique.
    pub passes_run: usize,
    /// Exact count of suffixes evaluated across those passes.
    pub suffixes_tested: u64,
    /// Number of `D_n` high-half candidate pairs checked with inline FNV-1.
    pub dn_candidates: u64,
    /// Distinct matched request IDs in this technique.
    pub reached_requests: BTreeSet<u64>,
}

/// Aggregated results from [`enumerate_package`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumReport {
    /// Distinct non-zero valid request IDs in the package's hash table.
    pub total_requests: usize,
    /// Distinct expanded `(layouts, encode_targets)` heads in the package.
    pub heads: usize,
    /// Distinct request IDs matched across all enumerated techniques.
    pub reached_requests: BTreeSet<u64>,
    /// Per-technique summary counts in technique-name order.
    pub by_technique: BTreeMap<String, TechniqueSummary>,
    /// Sorted, deduplicated confirmed hits.
    pub hits: Vec<EnumeratedHit>,
}

/// Enumerates shader request keys from `effect` against `package` according to `config`.
pub fn enumerate_package(
    effect: &Effect,
    package: &Package,
    config: &EnumConfig,
) -> Result<EnumReport, EnumError> {
    let crc = CrcGf2::new();
    let pkg = PackageIndex::build(package, &crc)?;
    let model = EffectModel::build(effect, &crc);
    let passes = select_passes(effect, &model, pkg.heads.len(), config)?;
    let total_requests = pkg.table.len();
    let head_count = pkg.heads.len();

    let mut by_technique: BTreeMap<String, TechniqueSummary> = BTreeMap::new();
    for pass in &passes {
        by_technique
            .entry(pass.technique_name.clone())
            .or_default()
            .passes_run += 1;
    }

    if passes.is_empty() || pkg.heads.is_empty() || pkg.table.is_empty() {
        return Ok(EnumReport {
            total_requests,
            heads: head_count,
            reached_requests: BTreeSet::new(),
            by_technique,
            hits: Vec::new(),
        });
    }

    let env = RunEnv {
        effect,
        model: &model,
        pkg: &pkg,
        crc: &crc,
        passes: &passes,
    };
    let output = run_enumeration(&env, config.mode)?;

    for (pass, (suffixes, candidates)) in passes.iter().zip(output.by_pass) {
        let entry = by_technique.entry(pass.technique_name.clone()).or_default();
        entry.suffixes_tested += suffixes;
        entry.dn_candidates += candidates;
    }

    let hits = dedup_and_sort_hits(output.hits);
    let mut reached_requests = BTreeSet::new();
    for hit in &hits {
        reached_requests.insert(hit.request_id);
        if let Some(entry) = by_technique.get_mut(&hit.technique) {
            entry.reached_requests.insert(hit.request_id);
        }
    }

    Ok(EnumReport {
        total_requests,
        heads: head_count,
        reached_requests,
        by_technique,
        hits,
    })
}

fn dedup_and_sort_hits(mut hits: Vec<EnumeratedHit>) -> Vec<EnumeratedHit> {
    hits.sort_by(|a, b| {
        (
            a.request_id,
            &a.technique,
            a.pass,
            &a.head_words,
            &a.suffix_words,
        )
            .cmp(&(
                b.request_id,
                &b.technique,
                b.pass,
                &b.head_words,
                &b.suffix_words,
            ))
    });
    hits.dedup_by(|a, b| {
        a.request_id == b.request_id
            && a.technique == b.technique
            && a.pass == b.pass
            && a.head_words == b.head_words
            && a.suffix_words == b.suffix_words
    });
    hits
}
