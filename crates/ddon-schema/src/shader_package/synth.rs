//! Pure `.spkg` mutation and PC parameter synthesis helpers.

mod params;

pub use params::{BuiltPcParams, build_pc_params};

use super::program::{ProgramError, Stage, read_token_stream};
use super::shader::{ShaderId, TABLE_PAST_THE_LISTS, UNKNOWN_SHADER_ID};
use super::{Package, Program, Shader, ShaderInput, ShaderTable, TABLE_SIZE};
use crate::Error;
use crate::core::Word;
use crate::shader::Effect;
use thiserror::Error;

/// Maximum `codesize` in `nDraw::SHADER_CODE` (22 bits).
const MAX_CODE_SIZE: usize = 1 << 22;

/// Mask of the 20-bit `.mfx` object id inside an `SO_HANDLE`.
const HANDLE_ID_MASK: u32 = 0xffff_f000;

/// CRC-32 calculator for `nDraw::SHADER_INPUT::crc`.
const INPUT_CRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC);

/// Final XOR applied to big-endian IEEE CRC-32 for `nDraw::SHADER_INPUT::crc`.
const INPUT_CRC_FINAL_XOR: u32 = 0x0b4d_e966;

/// Why mutating a `.spkg` package or synthesizing PC shader parameters failed.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum SynthError {
    /// A package lookup error.
    #[error(transparent)]
    Package(#[from] Error),
    /// An SM3 token stream or constant-table parse error.
    #[error(transparent)]
    Stream(#[from] ProgramError),
    /// The supplied program targets a different shader stage than expected.
    #[error("program stage mismatch: expected {expected}, found {found}")]
    StageMismatch { expected: Stage, found: Stage },
    /// A program exceeds the 22-bit `codesize` field.
    #[error("program size {len} bytes exceeds the 22-bit codesize limit")]
    ProgramTooLarge { len: usize },
    /// A PC `nDraw::SHADER` entry only carries vertex and pixel stages.
    #[error("stage {0} is not supported on PC shader entries")]
    UnsupportedStage(Stage),
    /// The package bucket array does not have `TABLE_SIZE` (4096) entries.
    #[error("package hash table has {found} buckets instead of {TABLE_SIZE}")]
    InvalidBucketCount { found: usize },
    /// Request id 0 is reserved by `rShaderPackage::getShader`.
    #[error("request id 0 is reserved and cannot be inserted")]
    ZeroRequestId,
    /// A bucket chain is out of bounds, cyclic, or violates the `tables[0]` sentinel.
    #[error("shader table chain for bucket {bucket} is corrupt or cyclic")]
    CorruptTableChain { bucket: usize },
    /// A shader index is out of bounds.
    #[error("shader index {index} is out of bounds for {count} shaders")]
    ShaderOutOfBounds { index: usize, count: usize },
    /// A program index referenced by a shader is out of bounds.
    #[error("program index {index} is out of bounds for {stage} list of length {count}")]
    ProgramOutOfBounds {
        stage: Stage,
        index: usize,
        count: usize,
    },
    /// A packed field value exceeds its binary bit width.
    #[error("field `{what}` overflows its {bits}-bit limit with value {value}")]
    FieldOverflow {
        what: &'static str,
        value: usize,
        bits: u8,
    },
    /// A non-packed CTAB constant did not match any `.mfx` cbuffer variable.
    #[error("constant `{name}` in CTAB does not match any constant buffer variable in effect")]
    MissingVariable { name: String },
    /// A `__packedN` CTAB constant named a missing `.mfx` constant buffer.
    #[error("packed constant `{name}` references unknown constant buffer `{cbuf}`")]
    MissingConstantBuffer { name: String, cbuf: String },
    /// A CTAB sampler did not match any `.mfx` sampler object.
    #[error("sampler `{name}` references unknown sampler `{sampler}` in effect")]
    MissingSampler { name: String, sampler: String },
    /// A CTAB sampler paired with a missing `.mfx` texture object.
    #[error("sampler `{name}` references unknown texture `{texture}` in effect")]
    MissingTexture { name: String, texture: String },
    /// A `__` float4 constant is neither a `__size` nor `__invsize` binding.
    #[error("texsize constant `{name}` is neither __size nor __invsize")]
    InvalidTexSizeName { name: String },
    /// A CTAB constant uses a register set outside `0..=3`.
    #[error("unsupported CTAB register set {0} for constant `{1}`")]
    UnsupportedRegisterSet(u16, String),
    /// A fork target shader does not reference the global program being forked.
    #[error(
        "shader {shader_index} references {stage} program {actual}, not program {global_index} ({stage} {stage_index})"
    )]
    ForkShaderMismatch {
        shader_index: usize,
        stage: Stage,
        actual: u64,
        global_index: usize,
        stage_index: usize,
    },
    /// A fork target request id failed to resolve to a shader entry.
    #[error("request id {request_id:#018x}: {source}")]
    ForkRequestLookup {
        request_id: u64,
        #[source]
        source: Error,
    },
    /// A fork target request id resolves to a shader that does not reference the forked program.
    #[error(
        "request id {request_id:#018x} resolves to shader {shader_index}, which references {stage} program {actual}, not program {global_index} ({stage} {stage_index})"
    )]
    ForkRequestMismatch {
        request_id: u64,
        shader_index: usize,
        stage: Stage,
        actual: u64,
        global_index: usize,
        stage_index: usize,
    },
}

/// Target of a program fork validation check: a `Package::shaders` index or a request id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkTarget {
    /// An index into `Package::shaders`.
    Shader(usize),
    /// A 64-bit request id in `Package::tables`.
    RequestId(u64),
}

/// Result of inserting or updating a request mapping in `Package::tables`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpsertOutcome {
    /// An existing `SHADER_TABLE` entry was updated in place.
    Updated { table_index: usize },
    /// A new `SHADER_TABLE` entry was appended and linked into its bucket.
    Inserted { table_index: usize },
}

/// Result of forking a program onto an existing or cloned `Shader` entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForkResult {
    /// Index of the updated or cloned `Shader` in `Package::shaders`.
    pub shader_index: usize,
    /// Stage-local index of the appended `Program`.
    pub program_index: usize,
    /// Stage whose program was replaced.
    pub stage: Stage,
    /// Outcome of rebinding the request id, when forking a request.
    pub table_outcome: Option<UpsertOutcome>,
    /// Whether `desc`, `param_info`, `params`, and `resources` were rebuilt from an `Effect`.
    pub params_rebuilt: bool,
}

/// Inputs required to synthesize and append a brand-new PC `Shader` entry.
#[derive(Clone, Copy, Debug)]
pub struct NewShaderEntry<'a> {
    /// Compiled SM3 vertex shader bytecode.
    pub vs_code: &'a [u8],
    /// Compiled SM3 pixel shader bytecode.
    pub ps_code: &'a [u8],
    /// Four vertex stream input-layout handles (`SO_HANDLE`, masked to `0xFFFF_F000`).
    pub layouts: [u32; 4],
    /// Effect file used to resolve `.mfx` constant buffers, samplers, and textures.
    pub effect: &'a Effect,
    /// Request ids to bind to the new shader entry.
    pub request_ids: &'a [u64],
}

/// Result of adding a brand-new `Shader` entry via [`Package::add_shader_entry`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedShader {
    /// Index of the new `Shader` in `Package::shaders`.
    pub shader_index: usize,
    /// Index of the new vertex program in `Package::vertex`.
    pub vs_index: usize,
    /// Index of the new pixel program in `Package::pixel`.
    pub ps_index: usize,
    /// Index of the interned `ShaderInput` in `Package::inputs`.
    pub playout_index: usize,
    /// Outcomes for each bound request id in `NewShaderEntry::request_ids`.
    pub table_outcomes: Vec<UpsertOutcome>,
}

/// Computes `nDraw::SHADER_INPUT::crc` from the four big-endian `layouts` words.
#[must_use]
pub fn shader_input_crc(layouts: &[u32; 4]) -> u32 {
    let mut digest = INPUT_CRC.digest();
    for word in layouts {
        digest.update(&word.to_be_bytes());
    }
    digest.finalize() ^ INPUT_CRC_FINAL_XOR
}

fn check_count_u16(what: &'static str, next_len: usize) -> Result<(), SynthError> {
    if u16::try_from(next_len).is_err() {
        return Err(SynthError::FieldOverflow {
            what,
            value: next_len,
            bits: 16,
        });
    }
    Ok(())
}

fn check_u32(what: &'static str, value: usize) -> Result<u32, SynthError> {
    u32::try_from(value).map_err(|_| SynthError::FieldOverflow {
        what,
        value,
        bits: 32,
    })
}

fn validate_program_bytes(stage: Stage, code: &[u8]) -> Result<(), SynthError> {
    let stream = read_token_stream(code)?;
    if stream.version.stage != stage {
        return Err(SynthError::StageMismatch {
            expected: stage,
            found: stream.version.stage,
        });
    }
    if code.len() >= MAX_CODE_SIZE {
        return Err(SynthError::ProgramTooLarge { len: code.len() });
    }
    Ok(())
}

impl Package {
    /// Maps a global program index (vertex, then pixel, then geometry) to its `(Stage, index)`.
    pub fn stage_and_index(&self, global_index: usize) -> Result<(Stage, usize), ProgramError> {
        let vs_len = self.vertex.len();
        let ps_len = self.pixel.len();
        let gs_len = self.geometry.len();
        let total = vs_len + ps_len + gs_len;
        if global_index < vs_len {
            Ok((Stage::Vertex, global_index))
        } else if global_index < vs_len + ps_len {
            Ok((Stage::Pixel, global_index - vs_len))
        } else if global_index < total {
            Ok((Stage::Geometry, global_index - vs_len - ps_len))
        } else {
            Err(ProgramError::NoProgram {
                index: global_index,
                count: total,
            })
        }
    }

    /// Validates that `global_index` is a PC vertex or pixel program referenced by `target`.
    pub fn validate_fork_target(
        &self,
        global_index: usize,
        target: ForkTarget,
    ) -> Result<(Stage, usize), SynthError> {
        let (stage, stage_index) = self.stage_and_index(global_index)?;
        if stage == Stage::Geometry {
            return Err(SynthError::UnsupportedStage(Stage::Geometry));
        }
        let stage_u64 = check_u32("program stage index", stage_index).map(u64::from)?;
        match target {
            ForkTarget::Shader(shader_index) => {
                let shader =
                    self.shaders
                        .get(shader_index)
                        .ok_or(SynthError::ShaderOutOfBounds {
                            index: shader_index,
                            count: self.shaders.len(),
                        })?;
                let actual = match stage {
                    Stage::Vertex => shader.pvs.0,
                    Stage::Pixel => shader.pps.0,
                    Stage::Geometry => return Err(SynthError::UnsupportedStage(Stage::Geometry)),
                };
                if actual != stage_u64 {
                    return Err(SynthError::ForkShaderMismatch {
                        shader_index,
                        stage,
                        actual,
                        global_index,
                        stage_index,
                    });
                }
            }
            ForkTarget::RequestId(request_id) => {
                let shader_index = self
                    .shader_index(request_id)
                    .map_err(|source| SynthError::ForkRequestLookup { request_id, source })?;
                let shader = &self.shaders[shader_index];
                let actual = match stage {
                    Stage::Vertex => shader.pvs.0,
                    Stage::Pixel => shader.pps.0,
                    Stage::Geometry => return Err(SynthError::UnsupportedStage(Stage::Geometry)),
                };
                if actual != stage_u64 {
                    return Err(SynthError::ForkRequestMismatch {
                        request_id,
                        shader_index,
                        stage,
                        actual,
                        global_index,
                        stage_index,
                    });
                }
            }
        }
        Ok((stage, stage_index))
    }

    /// Returns the index in `self.shaders` of the shader whose request hashes to `id`.
    ///
    /// Walks the bucket chain bounded by `self.tables.len()`. Refuses `id == 0`, missing ids,
    /// and table entries pointing past `self.tables` or `self.shaders`.
    pub fn shader_index(&self, id: u64) -> Result<usize, Error> {
        let shader_id = ShaderId(id);
        if shader_id.is_null() {
            return Err(UNKNOWN_SHADER_ID);
        }
        let bucket = shader_id.bucket();
        let head = self.buckets.get(bucket).ok_or(TABLE_PAST_THE_LISTS)?;
        let mut entry = usize::try_from(*head).map_err(|_| TABLE_PAST_THE_LISTS)?;
        // A bucket's chain visits each entry at most once.
        for _ in 0..self.tables.len() {
            let table = self.tables.get(entry).ok_or(TABLE_PAST_THE_LISTS)?;
            if table.id == id {
                let index = usize::try_from(table.index).map_err(|_| TABLE_PAST_THE_LISTS)?;
                if index >= self.shaders.len() {
                    return Err(TABLE_PAST_THE_LISTS);
                }
                return Ok(index);
            }
            if table.next == 0 {
                break;
            }
            entry = usize::try_from(table.next).map_err(|_| TABLE_PAST_THE_LISTS)?;
        }
        Err(UNKNOWN_SHADER_ID)
    }

    /// Counts how many entries in `self.shaders` reference `stage_index` on `stage`.
    ///
    /// Returns `0` for [`Stage::Geometry`] because PC [`Shader`] entries carry no geometry stage.
    #[must_use]
    pub fn program_share_count(&self, stage: Stage, stage_index: usize) -> usize {
        let Ok(target) = u64::try_from(stage_index) else {
            return 0;
        };
        match stage {
            Stage::Vertex => self.shaders.iter().filter(|s| s.pvs.0 == target).count(),
            Stage::Pixel => self.shaders.iter().filter(|s| s.pps.0 == target).count(),
            Stage::Geometry => 0,
        }
    }

    /// Collects all non-zero request ids in `self.tables` that point to `shader_index`, sorted
    /// ascending and deduplicated.
    #[must_use]
    pub fn shader_request_ids(&self, shader_index: usize) -> Vec<u64> {
        let Ok(target) = u32::try_from(shader_index) else {
            return Vec::new();
        };
        let mut ids: Vec<u64> = self
            .tables
            .iter()
            .filter(|table| table.id != 0 && table.index == target)
            .map(|table| table.id)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Validates `code` as a Direct3D 9 token stream for `stage` under the 22-bit `codesize`
    /// limit, appends it to the stage's program list, and returns its stage-local index.
    pub fn append_program(&mut self, stage: Stage, code: Vec<u8>) -> Result<usize, SynthError> {
        validate_program_bytes(stage, &code)?;
        let list = match stage {
            Stage::Vertex => &mut self.vertex,
            Stage::Pixel => &mut self.pixel,
            Stage::Geometry => &mut self.geometry,
        };
        check_count_u16("program_num", list.len() + 1)?;
        let index = list.len();
        list.push(Program {
            reserved: false,
            compiled: false,
            regcount: 0,
            crc: 0,
            code,
        });
        Ok(index)
    }

    /// Inserts or updates a request id -> `shader_index` mapping in `self.tables`.
    ///
    /// Preserves the `tables[0]` (`id == 0`) sentinel invariant when `tables` is empty or when
    /// inserting into bucket `0` while `buckets[0] == 0`.
    pub fn upsert_request(
        &mut self,
        id: u64,
        shader_index: usize,
    ) -> Result<UpsertOutcome, SynthError> {
        if id == 0 {
            return Err(SynthError::ZeroRequestId);
        }
        if shader_index >= self.shaders.len() {
            return Err(SynthError::ShaderOutOfBounds {
                index: shader_index,
                count: self.shaders.len(),
            });
        }
        if shader_index > 0x7fff_ffff {
            return Err(SynthError::FieldOverflow {
                what: "table.index",
                value: shader_index,
                bits: 31,
            });
        }
        let index_u32 = check_u32("table.index", shader_index)?;
        if self.buckets.len() != TABLE_SIZE {
            return Err(SynthError::InvalidBucketCount {
                found: self.buckets.len(),
            });
        }
        let bucket = usize::try_from(id & 0xfff).unwrap_or(0);

        if bucket == 0
            && !self.tables.is_empty()
            && (self.buckets[0] != 0 || self.tables[0].id != 0)
        {
            return Err(SynthError::CorruptTableChain { bucket: 0 });
        }

        if self.tables.is_empty() {
            if self.buckets.iter().any(|&head| head != 0) {
                return Err(SynthError::CorruptTableChain { bucket });
            }
            self.tables.push(ShaderTable {
                id: 0,
                next: 0,
                index: 0,
                conflict: false,
            });
        } else if (bucket == 0 || self.buckets[bucket] != 0)
            && let Some(table_index) = self.find_bucket_entry(bucket, id)?
        {
            self.tables[table_index].index = index_u32;
            return Ok(UpsertOutcome::Updated { table_index });
        }

        let new_idx = self.tables.len();
        let new_idx_u32 = check_u32("table_num", new_idx)?;
        let mut new_entry = ShaderTable {
            id,
            next: 0,
            index: index_u32,
            conflict: false,
        };
        if bucket == 0 && self.buckets[0] == 0 {
            new_entry.next = self.tables[0].next;
            self.tables[0].next = new_idx_u32;
        } else {
            let head = u32::try_from(self.buckets[bucket])
                .map_err(|_| SynthError::CorruptTableChain { bucket })?;
            new_entry.next = head;
            self.buckets[bucket] = u64::from(new_idx_u32);
        }
        self.tables.push(new_entry);
        Ok(UpsertOutcome::Inserted {
            table_index: new_idx,
        })
    }

    fn find_bucket_entry(&self, bucket: usize, id: u64) -> Result<Option<usize>, SynthError> {
        let mut entry = usize::try_from(self.buckets[bucket])
            .map_err(|_| SynthError::CorruptTableChain { bucket })?;
        for _ in 0..self.tables.len() {
            let table = self
                .tables
                .get(entry)
                .ok_or(SynthError::CorruptTableChain { bucket })?;
            if table.id == id {
                return Ok(Some(entry));
            }
            if table.next == 0 {
                return Ok(None);
            }
            entry = usize::try_from(table.next)
                .map_err(|_| SynthError::CorruptTableChain { bucket })?;
        }
        Err(SynthError::CorruptTableChain { bucket })
    }

    /// Masks `layouts` with `0xFFFF_F000`, returns an existing matching entry in `self.inputs`,
    /// or appends a new [`ShaderInput`] with [`shader_input_crc`] and returns its index.
    pub fn intern_input_layout(&mut self, layouts: [u32; 4]) -> Result<usize, SynthError> {
        let masked = layouts.map(|handle| handle & HANDLE_ID_MASK);
        if let Some(pos) = self
            .inputs
            .iter()
            .position(|existing| existing.layouts.map(|h| h & HANDLE_ID_MASK) == masked)
        {
            return Ok(pos);
        }
        check_count_u16("ia_num", self.inputs.len() + 1)?;
        let index = self.inputs.len();
        let _ = check_u32("playout", index)?;
        self.inputs.push(ShaderInput {
            layouts: masked,
            crc: shader_input_crc(&masked),
        });
        Ok(index)
    }

    /// Appends a new program for `stage`, binds it onto `self.shaders[shader_index]`, and when
    /// `effect` is `Some`, synthesizes fresh `desc`, `param_info`, `params`, and `resources`
    /// slices appended onto `self.params` / `self.resources` without overwriting shared slices.
    pub fn fork_program_for_shader(
        &mut self,
        shader_index: usize,
        stage: Stage,
        code: Vec<u8>,
        effect: Option<&Effect>,
    ) -> Result<ForkResult, SynthError> {
        let built = self.prepare_fork(shader_index, stage, &code, effect)?;
        let program_index = self.append_program(stage, code)?;
        self.apply_fork(shader_index, stage, program_index, built.as_ref())?;
        Ok(ForkResult {
            shader_index,
            program_index,
            stage,
            table_outcome: None,
            params_rebuilt: built.is_some(),
        })
    }

    /// Clones the `Shader` currently bound to `request_id` into a new `self.shaders` entry,
    /// replaces its `stage` program with `code` (rebuilding `params`/`resources`/`desc` if
    /// `effect` is `Some`), and rebinds only `request_id` via [`Package::upsert_request`].
    pub fn fork_shader_for_request(
        &mut self,
        request_id: u64,
        stage: Stage,
        code: Vec<u8>,
        effect: Option<&Effect>,
    ) -> Result<ForkResult, SynthError> {
        let source_index = self.shader_index(request_id)?;
        check_count_u16("shader_num", self.shaders.len() + 1)?;
        if self.buckets.len() != TABLE_SIZE {
            return Err(SynthError::InvalidBucketCount {
                found: self.buckets.len(),
            });
        }
        let built = self.prepare_fork(source_index, stage, &code, effect)?;
        let program_index = self.append_program(stage, code)?;
        let new_shader = self.shaders[source_index];
        let new_shader_index = self.shaders.len();
        self.shaders.push(new_shader);
        self.apply_fork(new_shader_index, stage, program_index, built.as_ref())?;
        let table_outcome = self.upsert_request(request_id, new_shader_index)?;
        Ok(ForkResult {
            shader_index: new_shader_index,
            program_index,
            stage,
            table_outcome: Some(table_outcome),
            params_rebuilt: built.is_some(),
        })
    }

    /// Synthesizes and appends a new VS/PS program pair, input layout, PC parameter/resource
    /// slices, `Shader` entry, and request bindings.
    pub fn add_shader_entry(
        &mut self,
        entry: NewShaderEntry<'_>,
    ) -> Result<AddedShader, SynthError> {
        if self.buckets.len() != TABLE_SIZE {
            return Err(SynthError::InvalidBucketCount {
                found: self.buckets.len(),
            });
        }
        if entry.request_ids.contains(&0) {
            return Err(SynthError::ZeroRequestId);
        }
        check_count_u16("shader_num", self.shaders.len() + 1)?;
        check_count_u16("vs_num", self.vertex.len() + 1)?;
        check_count_u16("ps_num", self.pixel.len() + 1)?;
        validate_program_bytes(Stage::Vertex, entry.vs_code)?;
        validate_program_bytes(Stage::Pixel, entry.ps_code)?;

        let built = build_pc_params(entry.vs_code, entry.ps_code, entry.effect)?;
        let _ = check_u32("params", self.params.len() + built.params.len())?;
        let _ = check_u32("resources", self.resources.len() + built.resources.len())?;
        let _ = check_u32("resource_num", built.resources.len())?;

        // Validate input layout capacity before mutating self.
        let masked_layouts = entry.layouts.map(|handle| handle & HANDLE_ID_MASK);
        if !self
            .inputs
            .iter()
            .any(|existing| existing.layouts.map(|h| h & HANDLE_ID_MASK) == masked_layouts)
        {
            check_count_u16("ia_num", self.inputs.len() + 1)?;
        }

        let vs_index = self.append_program(Stage::Vertex, entry.vs_code.to_vec())?;
        let ps_index = self.append_program(Stage::Pixel, entry.ps_code.to_vec())?;
        let playout_index = self.intern_input_layout(entry.layouts)?;

        let params_offset = check_u32("params", self.params.len())?;
        self.params.extend_from_slice(&built.params);
        let resources_offset = check_u32("resources", self.resources.len())?;
        self.resources.extend_from_slice(&built.resources);

        let shader_index = self.shaders.len();
        self.shaders.push(Shader {
            desc: built.desc,
            desc_padding: 0,
            params: Word(u64::from(params_offset)),
            param_info: built.param_info,
            stage_param_info: [0; 4],
            pvs: Word(u64::from(check_u32("pvs", vs_index)?)),
            pps: Word(u64::from(check_u32("pps", ps_index)?)),
            stage_programs: [Word(0); 4],
            playout: Word(u64::from(check_u32("playout", playout_index)?)),
            resources: Word(u64::from(resources_offset)),
            resource_num: check_u32("resource_num", built.resources.len())?,
            padding: 0,
        });

        let mut table_outcomes = Vec::with_capacity(entry.request_ids.len());
        for &id in entry.request_ids {
            table_outcomes.push(self.upsert_request(id, shader_index)?);
        }

        Ok(AddedShader {
            shader_index,
            vs_index,
            ps_index,
            playout_index,
            table_outcomes,
        })
    }

    fn prepare_fork(
        &self,
        shader_index: usize,
        stage: Stage,
        code: &[u8],
        effect: Option<&Effect>,
    ) -> Result<Option<BuiltPcParams>, SynthError> {
        if stage == Stage::Geometry {
            return Err(SynthError::UnsupportedStage(stage));
        }
        let shader = self
            .shaders
            .get(shader_index)
            .ok_or(SynthError::ShaderOutOfBounds {
                index: shader_index,
                count: self.shaders.len(),
            })?;
        validate_program_bytes(stage, code)?;
        let stage_count = match stage {
            Stage::Vertex => self.vertex.len(),
            Stage::Pixel => self.pixel.len(),
            Stage::Geometry => self.geometry.len(),
        };
        check_count_u16("program_num", stage_count + 1)?;

        let Some(effect) = effect else {
            return Ok(None);
        };
        let built = match stage {
            Stage::Vertex => {
                let ps_idx =
                    usize::try_from(shader.pps.0).map_err(|_| SynthError::ProgramOutOfBounds {
                        stage: Stage::Pixel,
                        index: usize::MAX,
                        count: self.pixel.len(),
                    })?;
                let ps = self
                    .pixel
                    .get(ps_idx)
                    .ok_or(SynthError::ProgramOutOfBounds {
                        stage: Stage::Pixel,
                        index: ps_idx,
                        count: self.pixel.len(),
                    })?;
                build_pc_params(code, &ps.code, effect)?
            }
            Stage::Pixel => {
                let vs_idx =
                    usize::try_from(shader.pvs.0).map_err(|_| SynthError::ProgramOutOfBounds {
                        stage: Stage::Vertex,
                        index: usize::MAX,
                        count: self.vertex.len(),
                    })?;
                let vs = self
                    .vertex
                    .get(vs_idx)
                    .ok_or(SynthError::ProgramOutOfBounds {
                        stage: Stage::Vertex,
                        index: vs_idx,
                        count: self.vertex.len(),
                    })?;
                build_pc_params(&vs.code, code, effect)?
            }
            Stage::Geometry => return Err(SynthError::UnsupportedStage(stage)),
        };
        let _ = check_u32("params", self.params.len() + built.params.len())?;
        let _ = check_u32("resources", self.resources.len() + built.resources.len())?;
        let _ = check_u32("resource_num", built.resources.len())?;
        Ok(Some(built))
    }

    fn apply_fork(
        &mut self,
        shader_index: usize,
        stage: Stage,
        program_index: usize,
        built: Option<&BuiltPcParams>,
    ) -> Result<(), SynthError> {
        let program_u32 = check_u32("program_index", program_index)?;
        let params_offset = check_u32("params", self.params.len())?;
        let resources_offset = check_u32("resources", self.resources.len())?;
        if let Some(built) = built {
            self.params.extend_from_slice(&built.params);
            self.resources.extend_from_slice(&built.resources);
        }
        let shader_count = self.shaders.len();
        let shader = self
            .shaders
            .get_mut(shader_index)
            .ok_or(SynthError::ShaderOutOfBounds {
                index: shader_index,
                count: shader_count,
            })?;
        match stage {
            Stage::Vertex => shader.pvs = Word(u64::from(program_u32)),
            Stage::Pixel => shader.pps = Word(u64::from(program_u32)),
            Stage::Geometry => return Err(SynthError::UnsupportedStage(stage)),
        }
        if let Some(built) = built {
            shader.desc = built.desc;
            shader.param_info = built.param_info;
            shader.params = Word(u64::from(params_offset));
            shader.resources = Word(u64::from(resources_offset));
            shader.resource_num = check_u32("resource_num", built.resources.len())?;
        }
        Ok(())
    }
}
