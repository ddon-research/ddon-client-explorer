//! A Direct3D 9 shader model 3 program (`vs_3_0`, `ps_3_0`) translated into a naga module,
//! checked by naga's validator and written as WGSL.
//!
//! The program's token stream is read by `ddon_client::shader_package::sm3`; each instruction
//! becomes the naga statements that compute it, on the registers of the instruction
//! reference (`d3d9types.h`):
//!
//! - each temporary `r#`, input `v#`, output `o#`, `oC#`, `oDepth`, the address register `a0`
//!   and the predicate `p0` is a private `vec4` (`vec4<i32>` for `a0`, `vec4<bool>` for `p0`);
//! - the float constants `c#` are a uniform `array<vec4<f32>, 256>` at group 0, binding 0, the
//!   integer constants `i#` an `array<vec4<i32>, 16>` at binding 1 and the boolean constants
//!   `b#` an `array<vec4<u32>, 16>` at binding 2, read through `.x`; a `def`, `defi` or `defb`
//!   is the literal it holds;
//! - each sampler `s#` its `dcl` declares is a texture at group 1, binding `2 * #`, and a
//!   sampler at binding `2 * # + 1`;
//! - the entry point `main` takes each declared input as an argument, copies it to its
//!   register, runs the instructions and returns the outputs: a vertex program's inputs at the
//!   location of their register number, its `POSITION0` output as the position and its other
//!   outputs at the location of their semantic ([`location`]); a pixel program's inputs at the
//!   location of their semantic, `vPos` (the position less half a pixel, a pixel's centre being
//!   at whole coordinates) and `vFace` (`1` for a front face, `-1` for a back face), and its
//!   colours `oC#` at location `#` and `oDepth` as the depth.
//!
//! An instruction, register or modifier the translator does not write is refused with the
//! instruction's name, never guessed. A module the validator refuses is refused with the
//! instruction whose statement the error points at.

mod arith;
mod body;
mod flow;
mod io;
mod ops;
mod scan;
mod texture;
mod translator;

pub use crate::shader_bind::{
    MaterialTextureSlots, OrderedMaterialMeta, ResolveSpkgError, ResolvedSpkgBinding,
    SpkgChannelTransform, SpkgEngineSlot, SpkgEngineUniformSlots, SpkgMatrixRows, SpkgMatrixSlots,
    SpkgOutputEncode, SpkgPassKind, SpkgSamplerBinding, SpkgSamplerRole, SpkgStageSlot,
    SpkgTextureDimension, SpkgTextureFormat, SpkgVertexAttr, SpkgVertexAttrKind, SpkgVertexChannel,
    SpkgVertexLayout, SpkgVertexSlot, TechniqueSelector, UnresolvedMaterialBinding,
    collect_material_texture_formats, collect_ordered_materials, collect_slot_images,
    draw_state_for_material_info, effective_skin_weights, find_material_by_name,
    probe_spkg_binding, probe_spkg_binding_with_textures, resolve_gltf_material_binding,
    resolve_program_pair, resolve_spkg_binding, resolve_spkg_binding_with_textures,
    spkg_texture_format_from_header,
};

use ddon_client::shader_package::program::{self, ProgramError, Stage};
use ddon_client::shader_package::sm3;
pub use naga;
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use std::collections::BTreeMap;
use thiserror::Error;

/// Why a program does not translate.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ShaderError {
    /// The bytes are not a Direct3D 9 token stream.
    #[error(transparent)]
    Stream(#[from] ProgramError),
    /// A token stream of another version than `vs_3_0` or `ps_3_0`.
    #[error("the version {0}, which the translator does not take")]
    Version(String),
    /// An instruction, register or modifier the translator does not write.
    #[error("{instruction} at byte {at:#x}: {what}")]
    Unsupported {
        /// The instruction token's byte offset.
        at: usize,
        /// The instruction's name (`texld`, `dcl`).
        instruction: String,
        /// What of it the translator does not write.
        what: String,
    },
    /// naga's validator refuses the module.
    #[error("{instruction}: naga's validator refuses it: {why}")]
    Invalid {
        /// The byte offset of the instruction the error points at, if it points at one.
        at: Option<usize>,
        /// That instruction's name, or `the module`.
        instruction: String,
        /// The validator's error and its causes.
        why: String,
    },
    /// naga's WGSL writer refuses the module.
    #[error("naga's WGSL writer refuses it: {0}")]
    Wgsl(String),
}

impl ShaderError {
    /// The refusal's cause without its place: the instruction and what of it is refused.
    pub fn cause(&self) -> String {
        match self {
            Self::Stream(error) => error.to_string(),
            Self::Version(version) => format!("the version {version}"),
            Self::Unsupported {
                instruction, what, ..
            } => format!("{instruction}: {what}"),
            Self::Invalid {
                instruction, why, ..
            } => format!("{instruction}: {why}"),
            Self::Wgsl(why) => format!("WGSL: {why}"),
        }
    }
}

/// A program translated and validated: its stage, the module and what the validator found.
#[derive(Debug)]
pub struct Translation {
    /// `Vertex` or `Pixel`.
    pub stage: Stage,
    /// The module, with the entry point `main`.
    pub module: naga::Module,
    /// The validator's information on the module.
    pub info: ModuleInfo,
}

impl Translation {
    /// The module as WGSL.
    pub fn wgsl(&self) -> Result<String, ShaderError> {
        naga::back::wgsl::write_string(
            &self.module,
            &self.info,
            naga::back::wgsl::WriterFlags::empty(),
        )
        .map_err(|error| ShaderError::Wgsl(error.to_string()))
    }
}

/// Translates `code`, a `vs_3_0` or `ps_3_0` token stream, into a naga module and validates it.
pub fn translate(code: &[u8]) -> Result<Translation, ShaderError> {
    let stream = program::read_token_stream(code)?;
    let version = stream.version;
    if (version.major, version.minor) != (3, 0) || version.stage == Stage::Geometry {
        return Err(ShaderError::Version(version.to_string()));
    }
    let instructions = sm3::instructions(code)?;
    let module = translator::module(version.stage, &instructions)?;
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::default());
    let info = validator.validate(&module).map_err(|error| {
        let names: BTreeMap<usize, u16> = instructions
            .iter()
            .map(|instruction| (instruction.at, instruction.opcode))
            .collect();
        invalid(&error, &names)
    })?;
    Ok(Translation {
        stage: version.stage,
        module,
        info,
    })
}

/// The location a vertex program's output or a pixel program's input takes by its semantic
/// (`D3DDECLUSAGE` and its index): `COLOR0` and `COLOR1` at 0 and 1, `TEXCOORD0` to
/// `TEXCOORD9` at 2 to 11, `NORMAL0` at 12, `TANGENT0` at 13, `BINORMAL0` at 14 and `FOG0` at
/// 15; `None` for any other.
pub const fn location(usage: u32, index: u32) -> Option<u32> {
    match (usage, index) {
        (10, 0..2) => Some(index),
        (5, 0..10) => Some(2 + index),
        (3, 0) => Some(12),
        (6, 0) => Some(13),
        (7, 0) => Some(14),
        (11, 0) => Some(15),
        _ => None,
    }
}

/// The validator's error as a refusal naming the instruction its span points at.
fn invalid(
    error: &naga::WithSpan<naga::valid::ValidationError>,
    names: &BTreeMap<usize, u16>,
) -> ShaderError {
    let at = error
        .spans()
        .filter_map(|(span, _)| span.to_range())
        .map(|range| range.start)
        .find(|start| names.contains_key(start));
    let instruction = at
        .and_then(|at| names.get(&at))
        .map_or_else(|| "the module".to_owned(), |opcode| sm3::name(*opcode));
    let mut why = error.as_inner().to_string();
    let mut source = std::error::Error::source(error.as_inner());
    while let Some(cause) = source {
        why.push_str(": ");
        why.push_str(&cause.to_string());
        source = cause.source();
    }
    ShaderError::Invalid {
        at,
        instruction,
        why,
    }
}
