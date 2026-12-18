//! A package's programs: each list's stage, where each program lies in the body, and the
//! Direct3D 9 token stream a PC program is (`d3d9types.h`, `d3dx9shader.h`).
//!
//! A token stream is little-endian 32-bit tokens. The first is the version token: `0xFFFE`
//! (vertex) or `0xFFFF` (pixel) in the high half, the major and minor shader model in the low
//! bytes. The last is the end token `0x0000FFFF`. From shader model 2 on, each instruction
//! token holds in bits 24-27 how many tokens follow it; a comment token holds `0xFFFE` in its
//! low half and its length in tokens in bits 16-30. A comment whose first token is the
//! four-character code `CTAB` is the constant table, `D3DXSHADER_CONSTANTTABLE`: `Size`,
//! `Creator`, `Version`, `Constants`, `ConstantInfo`, `Flags` and `Target`, every offset
//! counted from the table's start (after the code), then `Constants`
//! `D3DXSHADER_CONSTANTINFO`s of `Name` (an offset), `RegisterSet`, `RegisterIndex`,
//! `RegisterCount` and `Reserved` (`u16` each), `TypeInfo` and `DefaultValue`.

use super::{Package, Program};
use thiserror::Error;

/// The stage a package's list holds programs for (`nDraw::SHADER_TYPE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// `vs_list`.
    Vertex,
    /// `ps_list`.
    Pixel,
    /// `gs_list`.
    Geometry,
}

impl Stage {
    /// The stage's short name as a shader target spells it: `vs`, `ps`, `gs`.
    pub const fn short(self) -> &'static str {
        match self {
            Self::Vertex => "vs",
            Self::Pixel => "ps",
            Self::Geometry => "gs",
        }
    }
}

impl std::fmt::Display for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Vertex => "vertex",
            Self::Pixel => "pixel",
            Self::Geometry => "geometry",
        })
    }
}

/// Error returned when converting a [`Stage`] that has no [`crate::shader::Stage`] counterpart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("shader package stage {0} has no effect source stage")]
pub struct UnsupportedSourceStage(pub Stage);

impl From<crate::shader::Stage> for Stage {
    fn from(stage: crate::shader::Stage) -> Self {
        match stage {
            crate::shader::Stage::Vertex => Self::Vertex,
            crate::shader::Stage::Pixel => Self::Pixel,
        }
    }
}

impl TryFrom<Stage> for crate::shader::Stage {
    type Error = UnsupportedSourceStage;

    fn try_from(stage: Stage) -> Result<Self, Self::Error> {
        match stage {
            Stage::Vertex => Ok(Self::Vertex),
            Stage::Pixel => Ok(Self::Pixel),
            Stage::Geometry => Err(UnsupportedSourceStage(stage)),
        }
    }
}

/// One program of a package, with its place: its index over every list (vertex, then pixel,
/// then geometry), its list's stage and its offset in the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listed<'a> {
    pub index: usize,
    pub stage: Stage,
    /// The program's offset in the body, its `pcode`.
    pub offset: u64,
    pub program: &'a Program,
}

/// A token stream's version token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    /// `Vertex` or `Pixel`.
    pub stage: Stage,
    pub major: u8,
    pub minor: u8,
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}_{}_{}", self.stage.short(), self.major, self.minor)
    }
}

/// A Direct3D 9 token stream: its version and its constant table, if it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenStream {
    pub version: Version,
    pub constants: Option<ConstantTable>,
}

/// `D3DXSHADER_CONSTANTTABLE` with its strings and constants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantTable {
    /// `Creator`: the compiler that built the program.
    pub creator: String,
    /// `Target`: the shader target, such as `vs_3_0`.
    pub target: String,
    /// `Flags`: the compile flags the table records.
    pub flags: u32,
    pub constants: Vec<Constant>,
}

/// `D3DXSHADER_CONSTANTINFO`: one constant and the registers it is bound to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constant {
    pub name: String,
    pub register_set: RegisterSet,
    /// `RegisterIndex`: the first register.
    pub index: u16,
    /// `RegisterCount`: how many registers.
    pub count: u16,
    /// `TypeInfo`: the constant's type.
    pub type_info: TypeInfo,
    /// `DefaultValue`: the registers' initial values, four 32-bit words per register, when
    /// the table has them.
    pub default: Option<Vec<u32>>,
    /// A struct's members (`StructMemberInfo`), in order; empty for any other type.
    pub members: Vec<StructMember>,
}

/// One member of a struct constant: its name and type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructMember {
    pub name: String,
    pub type_info: TypeInfo,
}

/// `D3DXSHADER_TYPEINFO`: `Class`, `Type`, `Rows`, `Columns`, `Elements` and `StructMembers`
/// (`u16` each), then `StructMemberInfo`, whose members are not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeInfo {
    /// `D3DXPARAMETER_CLASS`: 0 scalar, 1 vector, 2 row-major matrix, 3 column-major
    /// matrix, 4 object, 5 struct.
    pub class: u16,
    /// `D3DXPARAMETER_TYPE`: 1 bool, 2 int, 3 float, 10-14 the samplers.
    pub kind: u16,
    pub rows: u16,
    pub columns: u16,
    /// `Elements`: an array's length, 1 for a single value.
    pub elements: u16,
    pub struct_members: u16,
}

/// `D3DXREGISTER_SET`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterSet {
    /// `D3DXRS_BOOL`, 0.
    Bool,
    /// `D3DXRS_INT4`, 1.
    Int4,
    /// `D3DXRS_FLOAT4`, 2.
    Float4,
    /// `D3DXRS_SAMPLER`, 3.
    Sampler,
    /// Another value.
    Other(u16),
}

impl RegisterSet {
    const fn of(value: u16) -> Self {
        match value {
            0 => Self::Bool,
            1 => Self::Int4,
            2 => Self::Float4,
            3 => Self::Sampler,
            other => Self::Other(other),
        }
    }
}

impl std::fmt::Display for RegisterSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bool => f.write_str("bool"),
            Self::Int4 => f.write_str("int4"),
            Self::Float4 => f.write_str("float4"),
            Self::Sampler => f.write_str("sampler"),
            Self::Other(value) => write!(f, "{value}"),
        }
    }
}

/// Why bytes are not a Direct3D 9 token stream, or why a program is not replaced.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ProgramError {
    #[error("{0} bytes are not a whole number of 32-bit tokens")]
    NotTokens(usize),
    #[error("the version token {0:#010x} names neither a vertex nor a pixel program")]
    NoVersion(u32),
    #[error("the token at byte {at:#x} {why}")]
    Token { at: usize, why: &'static str },
    #[error("the stream does not end with the end token 0x0000ffff")]
    NoEnd,
    #[error("the constant table {0}")]
    ConstantTable(&'static str),
    #[error("the package has no program {index}; it has {count}")]
    NoProgram { index: usize, count: usize },
    #[error("program {index} is a {stage} program; the file is a {found} program")]
    OtherStage {
        index: usize,
        stage: Stage,
        found: Stage,
    },
    #[error("program {index} is a Direct3D 9 token stream; the file is not: {why}")]
    NotTokenStream { index: usize, why: Box<Self> },
}

/// The end token.
const END: u32 = 0x0000_ffff;
/// A comment token's low half.
const COMMENT: u32 = 0xfffe;
/// `CTAB`.
const CTAB: u32 = u32::from_le_bytes(*b"CTAB");
/// `D3DXSHADER_CONSTANTTABLE`'s size.
const TABLE_SIZE: usize = 28;
/// `D3DXSHADER_CONSTANTINFO`'s size.
const INFO_SIZE: usize = 20;

/// Reads `code` as a Direct3D 9 token stream: its version, a whole walk of its tokens to the
/// end token, and its constant table.
pub fn read_token_stream(code: &[u8]) -> Result<TokenStream, ProgramError> {
    if code.is_empty() || !code.len().is_multiple_of(4) {
        return Err(ProgramError::NotTokens(code.len()));
    }
    let tokens: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|token| u32::from_le_bytes(*token))
        .collect();
    let first = tokens[0];
    let stage = match first >> 16 {
        0xfffe => Stage::Vertex,
        0xffff => Stage::Pixel,
        _ => return Err(ProgramError::NoVersion(first)),
    };
    let [minor, major, ..] = first.to_le_bytes();
    let version = Version {
        stage,
        major,
        minor,
    };
    if tokens.last() != Some(&END) {
        return Err(ProgramError::NoEnd);
    }
    let mut constants = None;
    let mut at = 1;
    // Before shader model 2 an instruction does not hold its length: only the ends are read.
    while major >= 2 && at < tokens.len() {
        let token = tokens[at];
        let rest = if token == END {
            if at + 1 == tokens.len() {
                break;
            }
            return Err(ProgramError::Token {
                at: at * 4,
                why: "ends the stream before its last token",
            });
        } else if token & 0xffff == COMMENT {
            let length = usize::try_from((token >> 16) & 0x7fff).unwrap_or(usize::MAX);
            let body = tokens.get(at + 1..).unwrap_or_default();
            if body.len() <= length {
                return Err(ProgramError::Token {
                    at: at * 4,
                    why: "is a comment that runs past the end token",
                });
            }
            if length > 0 && body[0] == CTAB && constants.is_none() {
                let start = (at + 2) * 4;
                constants = Some(constant_table(&code[start..(at + 1 + length) * 4])?);
            }
            length
        } else if token & 0x8000_0000 != 0 {
            return Err(ProgramError::Token {
                at: at * 4,
                why: "has its top bit set, which no instruction has",
            });
        } else {
            usize::try_from((token >> 24) & 0xf).unwrap_or(usize::MAX)
        };
        at += 1 + rest;
    }
    if major >= 2 && at + 1 != tokens.len() {
        return Err(ProgramError::Token {
            at: at.min(tokens.len()) * 4,
            why: "is an instruction whose operands run past the end token",
        });
    }
    Ok(TokenStream { version, constants })
}

/// `D3DXSHADER_CONSTANTTABLE` from its bytes, the comment after `CTAB`.
fn constant_table(table: &[u8]) -> Result<ConstantTable, ProgramError> {
    let word = |at: usize| -> Result<u32, ProgramError> {
        table
            .get(at..at + 4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            .ok_or(ProgramError::ConstantTable("runs past its comment"))
    };
    let half = |at: usize| -> Result<u16, ProgramError> {
        table
            .get(at..at + 2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
            .ok_or(ProgramError::ConstantTable("runs past its comment"))
    };
    let offset = |at: usize| -> Result<usize, ProgramError> {
        usize::try_from(word(at)?).map_err(|_| ProgramError::ConstantTable("has a wide offset"))
    };
    if offset(0)? != TABLE_SIZE {
        return Err(ProgramError::ConstantTable(
            "does not start with its size, 28",
        ));
    }
    let count = offset(12)?;
    let info = offset(16)?;
    let mut constants = Vec::new();
    for slot in 0..count {
        let at = info + slot * INFO_SIZE;
        constants.push(Constant {
            name: text(table, offset(at)?)?,
            register_set: RegisterSet::of(half(at + 4)?),
            index: half(at + 6)?,
            count: half(at + 8)?,
            type_info: type_info(table, offset(at + 12)?)?,
            members: members(table, offset(at + 12)?)?,
            default: match offset(at + 16)? {
                0 => None,
                values => Some(
                    (0..usize::from(half(at + 8)?) * 4)
                        .map(|slot| word(values + slot * 4))
                        .collect::<Result<_, _>>()?,
                ),
            },
        });
    }
    Ok(ConstantTable {
        creator: text(table, offset(4)?)?,
        target: text(table, offset(24)?)?,
        flags: word(20)?,
        constants,
    })
}

/// The members of the struct whose `D3DXSHADER_TYPEINFO` is at `at`: `StructMemberInfo`
/// points at `StructMembers` pairs of `Name` and `TypeInfo` offsets.
fn members(table: &[u8], at: usize) -> Result<Vec<StructMember>, ProgramError> {
    let info = type_info(table, at)?;
    if info.class != 5 {
        return Ok(Vec::new());
    }
    let word = |at: usize| -> Result<usize, ProgramError> {
        table
            .get(at..at + 4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            .and_then(|word| usize::try_from(word).ok())
            .ok_or(ProgramError::ConstantTable(
                "has a struct member past its comment",
            ))
    };
    let list = word(at + 12)?;
    (0..usize::from(info.struct_members))
        .map(|slot| {
            Ok(StructMember {
                name: text(table, word(list + slot * 8)?)?,
                type_info: type_info(table, word(list + slot * 8 + 4)?)?,
            })
        })
        .collect()
}

/// `D3DXSHADER_TYPEINFO` at `at` in `table`.
fn type_info(table: &[u8], at: usize) -> Result<TypeInfo, ProgramError> {
    let half = |slot: usize| -> Result<u16, ProgramError> {
        table
            .get(at + slot * 2..at + slot * 2 + 2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
            .ok_or(ProgramError::ConstantTable("has a type past its comment"))
    };
    Ok(TypeInfo {
        class: half(0)?,
        kind: half(1)?,
        rows: half(2)?,
        columns: half(3)?,
        elements: half(4)?,
        struct_members: half(5)?,
    })
}

/// The NUL-terminated text at `at` in `table`.
fn text(table: &[u8], at: usize) -> Result<String, ProgramError> {
    let bytes = table.get(at..).ok_or(ProgramError::ConstantTable(
        "names a string past its comment",
    ))?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or(ProgramError::ConstantTable("has a string with no NUL"))?;
    Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
}

impl Package {
    /// Every program with its place, vertex first, then pixel, then geometry.
    pub fn listed(&self) -> Vec<Listed<'_>> {
        let mut offset = 0u64;
        let lists = [
            (Stage::Vertex, &self.vertex),
            (Stage::Pixel, &self.pixel),
            (Stage::Geometry, &self.geometry),
        ];
        let mut listed = Vec::new();
        for (stage, programs) in lists {
            for program in programs {
                listed.push(Listed {
                    index: listed.len(),
                    stage,
                    offset,
                    program,
                });
                offset += u64::try_from(program.code.len()).unwrap_or(u64::MAX);
            }
        }
        listed
    }

    /// Gives program `index` (over every list, as [`Package::listed`] counts) the bytes
    /// `code`. When the program it replaces is a Direct3D 9 token stream, `code` must be one of
    /// the same stage; a program in another form takes the bytes as they are.
    pub fn replace(&mut self, index: usize, code: Vec<u8>) -> Result<(), ProgramError> {
        let count = self.vertex.len() + self.pixel.len() + self.geometry.len();
        let (stage, program) = self
            .vertex
            .iter_mut()
            .map(|program| (Stage::Vertex, program))
            .chain(self.pixel.iter_mut().map(|program| (Stage::Pixel, program)))
            .chain(
                self.geometry
                    .iter_mut()
                    .map(|program| (Stage::Geometry, program)),
            )
            .nth(index)
            .ok_or(ProgramError::NoProgram { index, count })?;
        if read_token_stream(&program.code).is_ok() {
            let found = read_token_stream(&code).map_err(|why| ProgramError::NotTokenStream {
                index,
                why: Box::new(why),
            })?;
            if found.version.stage != stage {
                return Err(ProgramError::OtherStage {
                    index,
                    stage,
                    found: found.version.stage,
                });
            }
        }
        program.code = code;
        Ok(())
    }
}
