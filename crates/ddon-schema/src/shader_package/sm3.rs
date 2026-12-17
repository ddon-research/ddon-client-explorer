//! A Direct3D 9 shader model 3 token stream decoded into instructions and their parameters
//! (`d3d9types.h`: `D3DSHADER_INSTRUCTION_OPCODE_TYPE`, `D3DSHADER_PARAM_REGISTER_TYPE`), and two
//! streams compared instruction by instruction.
//!
//! An instruction token holds the opcode in bits 0-15, its control in bits 16-23 (a
//! comparison, or a texture load's variant), its length in tokens in bits 24-27 and the
//! predicate flag in bit 28. A parameter token holds the register number in bits 0-10, the
//! register type in bits 28-30 and 11-12, and relative addressing in bit 13, which adds a
//! token naming the address register. A destination holds its write mask in bits 16-19, its
//! result modifier in bits 20-23 and its shift in bits 24-27; a source holds its swizzle in
//! bits 16-23, two bits per component, and its modifier in bits 24-27.
//!
//! `dcl` holds its usage token first and its register second; `def`, `defi` and `defb` hold
//! their register first and its values after it. A predicated instruction holds the predicate
//! register's source token after its destination.

pub mod canonical;
pub mod eval;
pub mod replace;

use super::program::ProgramError;

/// The end token.
const END: u32 = 0x0000_ffff;
/// A comment token's low half.
const COMMENT: u32 = 0xfffe;

/// The register types a parameter names (`D3DSHADER_PARAM_REGISTER_TYPE`).
pub mod register_type {
    /// `D3DSPR_TEMP`: `r#`.
    pub const TEMP: u32 = 0;
    /// `D3DSPR_INPUT`: `v#`.
    pub const INPUT: u32 = 1;
    /// `D3DSPR_CONST`: `c#`.
    pub const CONST: u32 = 2;
    /// `D3DSPR_ADDR`: `a0` in a vertex program.
    pub const ADDR: u32 = 3;
    /// `D3DSPR_RASTOUT`: `oPos`, `oFog` and `oPts` before shader model 3.
    pub const RASTOUT: u32 = 4;
    /// `D3DSPR_ATTROUT`: `oD#` before shader model 3.
    pub const ATTROUT: u32 = 5;
    /// `D3DSPR_OUTPUT`: `o#` in a vertex program of shader model 3.
    pub const OUTPUT: u32 = 6;
    /// `D3DSPR_CONSTINT`: `i#`.
    pub const CONSTINT: u32 = 7;
    /// `D3DSPR_COLOROUT`: `oC#`.
    pub const COLOROUT: u32 = 8;
    /// `D3DSPR_DEPTHOUT`: `oDepth`.
    pub const DEPTHOUT: u32 = 9;
    /// `D3DSPR_SAMPLER`: `s#`.
    pub const SAMPLER: u32 = 10;
    /// `D3DSPR_CONSTBOOL`: `b#`.
    pub const CONSTBOOL: u32 = 14;
    /// `D3DSPR_LOOP`: `aL`.
    pub const LOOP: u32 = 15;
    /// `D3DSPR_MISCTYPE`: `vPos` (0) and `vFace` (1).
    pub const MISCTYPE: u32 = 17;
    /// `D3DSPR_LABEL`: `l#`.
    pub const LABEL: u32 = 18;
    /// `D3DSPR_PREDICATE`: `p0`.
    pub const PREDICATE: u32 = 19;
}

/// The opcodes of shader model 3 (`D3DSHADER_INSTRUCTION_OPCODE_TYPE`).
pub mod opcode {
    /// `D3DSIO_NOP`.
    pub const NOP: u16 = 0;
    /// `D3DSIO_MOV`.
    pub const MOV: u16 = 1;
    /// `D3DSIO_ADD`.
    pub const ADD: u16 = 2;
    /// `D3DSIO_SUB`.
    pub const SUB: u16 = 3;
    /// `D3DSIO_MAD`.
    pub const MAD: u16 = 4;
    /// `D3DSIO_MUL`.
    pub const MUL: u16 = 5;
    /// `D3DSIO_RCP`.
    pub const RCP: u16 = 6;
    /// `D3DSIO_RSQ`.
    pub const RSQ: u16 = 7;
    /// `D3DSIO_DP3`.
    pub const DP3: u16 = 8;
    /// `D3DSIO_DP4`.
    pub const DP4: u16 = 9;
    /// `D3DSIO_MIN`.
    pub const MIN: u16 = 10;
    /// `D3DSIO_MAX`.
    pub const MAX: u16 = 11;
    /// `D3DSIO_SLT`.
    pub const SLT: u16 = 12;
    /// `D3DSIO_SGE`.
    pub const SGE: u16 = 13;
    /// `D3DSIO_EXP`.
    pub const EXP: u16 = 14;
    /// `D3DSIO_LOG`.
    pub const LOG: u16 = 15;
    /// `D3DSIO_LIT`.
    pub const LIT: u16 = 16;
    /// `D3DSIO_DST`.
    pub const DST: u16 = 17;
    /// `D3DSIO_LRP`.
    pub const LRP: u16 = 18;
    /// `D3DSIO_FRC`.
    pub const FRC: u16 = 19;
    /// `D3DSIO_M4x4`.
    pub const M4X4: u16 = 20;
    /// `D3DSIO_M4x3`.
    pub const M4X3: u16 = 21;
    /// `D3DSIO_M3x4`.
    pub const M3X4: u16 = 22;
    /// `D3DSIO_M3x3`.
    pub const M3X3: u16 = 23;
    /// `D3DSIO_M3x2`.
    pub const M3X2: u16 = 24;
    /// `D3DSIO_CALL`.
    pub const CALL: u16 = 25;
    /// `D3DSIO_CALLNZ`.
    pub const CALLNZ: u16 = 26;
    /// `D3DSIO_LOOP`.
    pub const LOOP: u16 = 27;
    /// `D3DSIO_RET`.
    pub const RET: u16 = 28;
    /// `D3DSIO_ENDLOOP`.
    pub const ENDLOOP: u16 = 29;
    /// `D3DSIO_LABEL`.
    pub const LABEL: u16 = 30;
    /// `D3DSIO_DCL`.
    pub const DCL: u16 = 31;
    /// `D3DSIO_POW`.
    pub const POW: u16 = 32;
    /// `D3DSIO_CRS`.
    pub const CRS: u16 = 33;
    /// `D3DSIO_SGN`.
    pub const SGN: u16 = 34;
    /// `D3DSIO_ABS`.
    pub const ABS: u16 = 35;
    /// `D3DSIO_NRM`.
    pub const NRM: u16 = 36;
    /// `D3DSIO_SINCOS`.
    pub const SINCOS: u16 = 37;
    /// `D3DSIO_REP`.
    pub const REP: u16 = 38;
    /// `D3DSIO_ENDREP`.
    pub const ENDREP: u16 = 39;
    /// `D3DSIO_IF`.
    pub const IF: u16 = 40;
    /// `D3DSIO_IFC`.
    pub const IFC: u16 = 41;
    /// `D3DSIO_ELSE`.
    pub const ELSE: u16 = 42;
    /// `D3DSIO_ENDIF`.
    pub const ENDIF: u16 = 43;
    /// `D3DSIO_BREAK`.
    pub const BREAK: u16 = 44;
    /// `D3DSIO_BREAKC`.
    pub const BREAKC: u16 = 45;
    /// `D3DSIO_MOVA`.
    pub const MOVA: u16 = 46;
    /// `D3DSIO_DEFB`.
    pub const DEFB: u16 = 47;
    /// `D3DSIO_DEFI`.
    pub const DEFI: u16 = 48;
    /// `D3DSIO_TEXKILL`.
    pub const TEXKILL: u16 = 65;
    /// `D3DSIO_TEX`: `texld`.
    pub const TEXLD: u16 = 66;
    /// `D3DSIO_EXPP`.
    pub const EXPP: u16 = 78;
    /// `D3DSIO_LOGP`.
    pub const LOGP: u16 = 79;
    /// `D3DSIO_CND`.
    pub const CND: u16 = 80;
    /// `D3DSIO_DEF`.
    pub const DEF: u16 = 81;
    /// `D3DSIO_CMP`.
    pub const CMP: u16 = 88;
    /// `D3DSIO_DP2ADD`.
    pub const DP2ADD: u16 = 90;
    /// `D3DSIO_DSX`.
    pub const DSX: u16 = 91;
    /// `D3DSIO_DSY`.
    pub const DSY: u16 = 92;
    /// `D3DSIO_TEXLDD`.
    pub const TEXLDD: u16 = 93;
    /// `D3DSIO_SETP`.
    pub const SETP: u16 = 94;
    /// `D3DSIO_TEXLDL`.
    pub const TEXLDL: u16 = 95;
    /// `D3DSIO_BREAKP`.
    pub const BREAKP: u16 = 96;
}

/// One instruction: its opcode, control, the predicate flag and its parameter tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instruction {
    /// The instruction token's byte offset in the stream.
    pub at: usize,
    /// Bits 0-15 of the instruction token ([`opcode`]).
    pub opcode: u16,
    /// Bits 16-23: a comparison (`ifc`, `breakc`, `setp`) or a texture load's variant.
    pub control: u32,
    /// Bit 28: the instruction writes only where the predicate register allows.
    pub predicated: bool,
    /// The tokens after the instruction token.
    pub tokens: Vec<u32>,
}

impl Instruction {
    /// The instruction's parameters in order, each with its relative-address token; none for
    /// `dcl`, `def`, `defi` and `defb`, whose tokens are not all parameters.
    pub fn params(&self) -> Vec<Param> {
        let mut params = Vec::new();
        if matches!(
            self.opcode,
            opcode::DCL | opcode::DEF | opcode::DEFI | opcode::DEFB
        ) {
            return params;
        }
        let mut tokens = self.tokens.iter();
        while let Some(&token) = tokens.next() {
            let relative = if token & 0x8000_2000 == 0x8000_2000 {
                tokens.next().copied()
            } else {
                None
            };
            params.push(Param::read(token, relative));
        }
        params
    }
}

/// A register: its type and number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Register {
    /// The register type ([`register_type`]).
    pub kind: u32,
    /// The register's number within its type.
    pub number: u32,
}

/// A parameter token read as a register with its modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param {
    /// The register the token names.
    pub register: Register,
    /// The parameter token.
    pub token: u32,
    /// The address register's token, for relative addressing.
    pub relative: Option<u32>,
}

impl Param {
    /// A parameter token's register.
    pub const fn read(token: u32, relative: Option<u32>) -> Self {
        Self {
            register: register_of(token),
            token,
            relative,
        }
    }

    /// A destination's write mask: the components it writes, in order.
    pub fn mask(self) -> Vec<usize> {
        (0..4)
            .filter(|component| self.token & (1 << (16 + component)) != 0)
            .collect()
    }

    /// A source's swizzle: the component each of x, y, z and w reads.
    pub fn swizzle(self) -> [usize; 4] {
        let swizzle = (self.token >> 16) & 0xff;
        [0, 1, 2, 3].map(|slot| usize::try_from((swizzle >> (slot * 2)) & 3).unwrap_or(0))
    }

    /// A source's modifier, bits 24-27: none 0, negate 1, abs 11, abs and negate 12, not 13.
    pub const fn source_modifier(self) -> u32 {
        (self.token >> 24) & 0xf
    }

    /// A destination's result modifier, bits 20-23: saturate 1, partial precision 2,
    /// centroid 4.
    pub const fn result_modifier(self) -> u32 {
        (self.token >> 20) & 0xf
    }

    /// A destination's shift, bits 24-27.
    pub const fn shift(self) -> u32 {
        (self.token >> 24) & 0xf
    }
}

/// The register type and number of a parameter token.
pub const fn register_of(token: u32) -> Register {
    Register {
        kind: ((token >> 28) & 7) | ((token >> 8) & 0x18),
        number: token & 0x7ff,
    }
}

/// The instructions of `code`, a token stream, without its version token, comments and end
/// token.
pub fn instructions(code: &[u8]) -> Result<Vec<Instruction>, ProgramError> {
    let tokens: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|token| u32::from_le_bytes(*token))
        .collect();
    let mut at = 1;
    let mut found = Vec::new();
    while let Some(&token) = tokens.get(at) {
        if token == END {
            break;
        }
        let length = if token & 0xffff == COMMENT {
            usize::try_from((token >> 16) & 0x7fff).unwrap_or(usize::MAX)
        } else {
            let length = usize::try_from((token >> 24) & 0xf).unwrap_or(usize::MAX);
            let operands = tokens
                .get(at + 1..at + 1 + length)
                .ok_or(ProgramError::Token {
                    at: at * 4,
                    why: "is an instruction whose operands run past the end token",
                })?;
            found.push(Instruction {
                at: at * 4,
                opcode: u16::try_from(token & 0xffff).unwrap_or(u16::MAX),
                control: (token >> 16) & 0xff,
                predicated: token & 0x1000_0000 != 0,
                tokens: operands.to_vec(),
            });
            length
        };
        at += 1 + length;
    }
    Ok(found)
}

/// How a program compiled from HLSL compares with the program it was decompiled from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comparison {
    /// The same bytes.
    ByteIdentical,
    /// The same instructions; the comments (the constant table) differ.
    InstructionIdentical,
    /// The instructions differ, first at `instruction`, of which `class` names the kind.
    Differs { instruction: usize, class: String },
}

/// Compares a recompiled program with its original.
pub fn compare(original: &[u8], compiled: &[u8]) -> Result<Comparison, ProgramError> {
    if original == compiled {
        return Ok(Comparison::ByteIdentical);
    }
    let (left, right) = (instructions(original)?, instructions(compiled)?);
    let first = left.iter().zip(&right).position(|(a, b)| {
        (a.opcode, a.control, a.predicated, &a.tokens)
            != (b.opcode, b.control, b.predicated, &b.tokens)
    });
    let first = match first {
        None if left.len() == right.len()
            && original.first_chunk::<4>() == compiled.first_chunk::<4>() =>
        {
            return Ok(Comparison::InstructionIdentical);
        }
        None => left.len().min(right.len()),
        Some(first) => first,
    };
    let class = match (left.get(first), right.get(first)) {
        (Some(a), Some(b)) if a.opcode != b.opcode => {
            format!(
                "{} where the original has {}",
                name(b.opcode),
                name(a.opcode)
            )
        }
        (Some(a), Some(_)) => format!("the operands of {}", name(a.opcode)),
        (Some(_), None) => "fewer instructions".to_owned(),
        (None, _) => "more instructions".to_owned(),
    };
    Ok(Comparison::Differs {
        instruction: first,
        class,
    })
}

/// An opcode's assembly name, or `opcode N` for one shader model 3 does not have.
pub fn name(opcode: u16) -> String {
    let known = match opcode {
        0 => "nop",
        1 => "mov",
        2 => "add",
        3 => "sub",
        4 => "mad",
        5 => "mul",
        6 => "rcp",
        7 => "rsq",
        8 => "dp3",
        9 => "dp4",
        10 => "min",
        11 => "max",
        12 => "slt",
        13 => "sge",
        14 => "exp",
        15 => "log",
        16 => "lit",
        17 => "dst",
        18 => "lrp",
        19 => "frc",
        20 => "m4x4",
        21 => "m4x3",
        22 => "m3x4",
        23 => "m3x3",
        24 => "m3x2",
        25 => "call",
        26 => "callnz",
        27 => "loop",
        28 => "ret",
        29 => "endloop",
        30 => "label",
        31 => "dcl",
        32 => "pow",
        33 => "crs",
        34 => "sgn",
        35 => "abs",
        36 => "nrm",
        37 => "sincos",
        38 => "rep",
        39 => "endrep",
        40 => "if",
        41 => "ifc",
        42 => "else",
        43 => "endif",
        44 => "break",
        45 => "breakc",
        46 => "mova",
        47 => "defb",
        48 => "defi",
        65 => "texkill",
        66 => "texld",
        87 => "texdepth",
        78 => "expp",
        79 => "logp",
        80 => "cnd",
        81 => "def",
        91 => "dsx",
        92 => "dsy",
        88 => "cmp",
        90 => "dp2add",
        93 => "texldd",
        94 => "setp",
        95 => "texldl",
        96 => "breakp",
        _ => return format!("opcode {opcode}"),
    };
    known.to_owned()
}
