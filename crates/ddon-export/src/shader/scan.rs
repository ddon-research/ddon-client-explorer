//! What a program declares before its instructions run: each `dcl`'s register with its
//! semantic or texture type, and each `def`, `defi` and `defb`'s literal.

use super::ShaderError;
use ddon_client::shader_package::sm3::{Instruction, Param, name, opcode, register_type};
use naga::ImageDimension;
use std::collections::{BTreeMap, BTreeSet};

/// An input's or output's semantic: its usage (`D3DDECLUSAGE`), index, whether it is
/// sampled at the centroid, and its `dcl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Semantic {
    pub(super) usage: u32,
    pub(super) index: u32,
    pub(super) centroid: bool,
    /// The `dcl`'s byte offset.
    pub(super) at: usize,
}

/// `D3DDECLUSAGE`'s names, by value.
const USAGES: [&str; 14] = [
    "POSITION",
    "BLENDWEIGHT",
    "BLENDINDICES",
    "NORMAL",
    "PSIZE",
    "TEXCOORD",
    "TANGENT",
    "BINORMAL",
    "TESSFACTOR",
    "POSITIONT",
    "COLOR",
    "FOG",
    "DEPTH",
    "SAMPLE",
];

impl Semantic {
    /// The semantic as HLSL spells it, such as `TEXCOORD3`.
    pub(super) fn spelled(self) -> String {
        let usage = usize::try_from(self.usage)
            .ok()
            .and_then(|usage| USAGES.get(usage))
            .copied()
            .unwrap_or("USAGE");
        format!("{usage}{}", self.index)
    }
}

/// A program's declarations.
#[derive(Debug, Default)]
pub(super) struct Declarations {
    /// Each input register `v#` by number.
    pub(super) inputs: BTreeMap<u32, Semantic>,
    /// Each output register `o#` by number.
    pub(super) outputs: BTreeMap<u32, Semantic>,
    /// `vPos` (0) and `vFace` (1), when declared.
    pub(super) misc: BTreeSet<u32>,
    /// Each sampler `s#` by number, with its texture's dimension.
    pub(super) samplers: BTreeMap<u32, ImageDimension>,
    /// Each `def`'s register and value.
    pub(super) floats: BTreeMap<u32, [f32; 4]>,
    /// Each `defi`'s register and value.
    pub(super) ints: BTreeMap<u32, [i32; 4]>,
    /// Each `defb`'s register and value.
    pub(super) bools: BTreeMap<u32, bool>,
    /// Each colour output `oC#` an instruction writes.
    pub(super) colors: BTreeSet<u32>,
    /// Whether an instruction writes `oDepth`.
    pub(super) depth: bool,
}

impl Declarations {
    /// The declarations of `instructions`.
    pub(super) fn of(instructions: &[Instruction]) -> Result<Self, ShaderError> {
        let mut found = Self::default();
        for instruction in instructions {
            match instruction.opcode {
                opcode::DCL => found.dcl(instruction)?,
                opcode::DEF | opcode::DEFI | opcode::DEFB => found.def(instruction)?,
                _ => found.written(instruction),
            }
        }
        Ok(found)
    }

    /// Records the colour or depth output an instruction writes.
    fn written(&mut self, instruction: &Instruction) {
        let Some(destination) = instruction.params().first().copied() else {
            return;
        };
        match destination.register.kind {
            register_type::COLOROUT if destination.token & 0x8000_0000 != 0 => {
                self.colors.insert(destination.register.number);
            }
            register_type::DEPTHOUT => self.depth = true,
            _ => {}
        }
    }

    fn dcl(&mut self, instruction: &Instruction) -> Result<(), ShaderError> {
        let refuse = |what: String| unsupported(instruction, what);
        let (Some(&usage), Some(&token)) = (instruction.tokens.first(), instruction.tokens.get(1))
        else {
            return Err(refuse("a dcl with no register".into()));
        };
        let target = Param::read(token, None);
        let register = target.register;
        let semantic = Semantic {
            usage: usage & 0x1f,
            index: (usage >> 16) & 0xf,
            centroid: target.result_modifier() & 4 != 0,
            at: instruction.at,
        };
        match register.kind {
            register_type::INPUT => {
                self.inputs.insert(register.number, semantic);
            }
            register_type::OUTPUT => {
                self.outputs.insert(register.number, semantic);
            }
            register_type::MISCTYPE if register.number < 2 => {
                self.misc.insert(register.number);
            }
            register_type::SAMPLER => {
                // `D3DSAMPLER_TEXTURE_TYPE` in bits 27-30: 2D 2, cube 3, volume 4.
                let dimension = match (usage >> 27) & 0xf {
                    1 => ImageDimension::D1,
                    2 => ImageDimension::D2,
                    3 => ImageDimension::Cube,
                    4 => ImageDimension::D3,
                    other => return Err(refuse(format!("the texture type {other}"))),
                };
                self.samplers.insert(register.number, dimension);
            }
            other => return Err(refuse(format!("a dcl of register type {other}"))),
        }
        Ok(())
    }

    fn def(&mut self, instruction: &Instruction) -> Result<(), ShaderError> {
        let refuse = |what: &str| unsupported(instruction, what.to_owned());
        let Some(&token) = instruction.tokens.first() else {
            return Err(refuse("a definition with no register"));
        };
        let number = Param::read(token, None).register.number;
        let words = instruction.tokens.get(1..).unwrap_or_default();
        if instruction.opcode == opcode::DEFB {
            let value = words.first().is_some_and(|word| *word != 0);
            self.bools.insert(number, value);
            return Ok(());
        }
        let Ok(words) = <[u32; 4]>::try_from(words) else {
            return Err(refuse("a definition of other than four values"));
        };
        match instruction.opcode {
            opcode::DEF => {
                let value = words.map(f32::from_bits);
                if value.iter().any(|value| !value.is_finite()) {
                    return Err(refuse("a value that is not finite"));
                }
                self.floats.insert(number, value);
            }
            _ => {
                self.ints.insert(
                    number,
                    words.map(|word| i32::from_le_bytes(word.to_le_bytes())),
                );
            }
        }
        Ok(())
    }
}

/// A refusal of `instruction`.
pub(super) fn unsupported(instruction: &Instruction, what: String) -> ShaderError {
    ShaderError::Unsupported {
        at: instruction.at,
        instruction: name(instruction.opcode),
        what,
    }
}
