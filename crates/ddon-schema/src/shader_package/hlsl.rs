//! HLSL from a Direct3D 9 shader model 3 token stream: each constant and sampler declared with
//! its constant table's name, type and register (`register(cN)`, `register(sN)`), the inputs
//! and outputs as `main`'s parameters by their semantics, and each instruction as one HLSL
//! statement on the registers it reads and writes. An instruction, register or modifier the
//! decompiler does not write is refused by name, never guessed.

mod annot;
mod dag;
mod dag_emit;
mod dag_live;
mod idiom;
mod induction;
mod matrix;
mod rounding;
mod schedule;
mod statement;

use super::program::{
    Constant, ProgramError, RegisterSet, Stage, StructMember, TypeInfo, read_token_stream,
};
use super::sm3::{self, Instruction, Param, Register};
pub use super::sm3::{Comparison, compare};
pub use annot::decompile_with_effect;
use std::collections::BTreeMap;
use std::fmt::Write;
use thiserror::Error;

/// Why a program does not decompile.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum HlslError {
    #[error(transparent)]
    Stream(#[from] ProgramError),
    #[error("the token at byte {at:#x} is {what}, which the decompiler does not write")]
    Unsupported { at: usize, what: String },
}

use super::sm3::register_type as kind;

/// `dcl`'s usages (`D3DDECLUSAGE`), by value.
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

/// A `main` parameter: an input or output register with its semantic and width.
#[derive(Clone, Debug)]
struct Signature {
    semantic: String,
    width: usize,
}

/// What a register reads as in HLSL: a name with its width, or a literal from `def`.
#[derive(Clone, Debug)]
enum Value {
    Named { name: String, width: usize },
    Literal(Vec<String>),
}

/// A constant-table matrix row resolved from a float constant register.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MatrixRow {
    pub(super) base_reg: u16,
    pub(super) expr: String,
    pub(super) rows: usize,
    pub(super) cols: usize,
    pub(super) row: usize,
}

/// A program being decompiled: what its declarations and `dcl`s say of each register.
struct Program<'a> {
    stage: Stage,
    constants: &'a [Constant],
    literals: BTreeMap<Register, Vec<String>>,
    literal_bits: BTreeMap<Register, Vec<u32>>,
    inputs: BTreeMap<Register, Signature>,
    outputs: BTreeMap<Register, Signature>,
    /// Each sampler's texture type from its `dcl`: 1 1D, 2 2D, 3 cube, 4 volume.
    samplers: BTreeMap<u32, u32>,
    temps: std::collections::BTreeSet<u32>,
    /// Whether an instruction writes the address register `a0`.
    address: bool,
    /// Loop-counter aliases (`iN`) substituting `a0.<c>` within induced loops.
    addr_aliases: [Option<String>; 4],
}

/// Decompiles `code`, a shader model 3 token stream, to HLSL with an entry point `main`.
pub fn decompile(code: &[u8]) -> Result<String, HlslError> {
    let stream = read_token_stream(code)?;
    if stream.version.major != 3 {
        return Err(HlslError::Unsupported {
            at: 0,
            what: format!("the version {}", stream.version),
        });
    }
    let constants = stream
        .constants
        .as_ref()
        .map_or(&[][..], |table| &table.constants);
    let instructions = sm3::instructions(code)?;
    let mut program = Program {
        stage: stream.version.stage,
        constants,
        literals: BTreeMap::new(),
        literal_bits: BTreeMap::new(),
        inputs: BTreeMap::new(),
        outputs: BTreeMap::new(),
        samplers: BTreeMap::new(),
        temps: std::collections::BTreeSet::new(),
        address: false,
        addr_aliases: [None, None, None, None],
    };
    for instruction in &instructions {
        program.declare(instruction)?;
    }
    let body = program.statements(&instructions)?;
    program.render(&body)
}

impl Program<'_> {
    /// Records what `dcl`, `def`, `defi` and `defb` say, and every register an instruction
    /// writes.
    fn declare(&mut self, instruction: &Instruction) -> Result<(), HlslError> {
        let unsupported = |what: String| HlslError::Unsupported {
            at: instruction.at,
            what,
        };
        let param = |slot: usize| {
            instruction
                .tokens
                .get(slot)
                .map(|token| Param::read(*token, None))
                .ok_or_else(|| unsupported("an instruction with too few parameters".into()))
        };
        match instruction.opcode {
            // dcl
            31 => self.dcl(instruction)?,
            // def, defi, defb
            81 | 48 | 47 => {
                let register = param(0)?.register;
                let words = instruction.tokens.get(1..).unwrap_or_default();
                let literal = match instruction.opcode {
                    81 => words
                        .iter()
                        .map(|word| float(*word))
                        .collect::<Option<Vec<_>>>()
                        .ok_or_else(|| unsupported("a def of a value that is not finite".into()))?,
                    48 => words
                        .iter()
                        .map(|word| i32::from_le_bytes(word.to_le_bytes()).to_string())
                        .collect(),
                    _ => words.iter().map(|word| (*word != 0).to_string()).collect(),
                };
                self.literals.insert(register, literal);
                self.literal_bits.insert(register, words.to_vec());
            }
            _ => {
                if let Some(token) = instruction.tokens.first()
                    && token & 0x8000_0000 != 0
                {
                    let register = sm3::register_of(*token);
                    match register.kind {
                        kind::TEMP => {
                            self.temps.insert(register.number);
                        }
                        kind::ADDR => self.address = true,
                        kind::COLOROUT => {
                            self.outputs.entry(register).or_insert(Signature {
                                semantic: format!("COLOR{}", register.number),
                                width: 4,
                            });
                        }
                        kind::DEPTHOUT => {
                            self.outputs.entry(register).or_insert(Signature {
                                semantic: "DEPTH".into(),
                                width: 1,
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }

    /// Records what one `dcl` says of its register: an input's or output's semantic and width,
    /// a sampler's texture type.
    fn dcl(&mut self, instruction: &Instruction) -> Result<(), HlslError> {
        let unsupported = |what: String| HlslError::Unsupported {
            at: instruction.at,
            what,
        };
        let target = instruction
            .tokens
            .get(1)
            .map(|token| Param::read(*token, None))
            .ok_or_else(|| unsupported("a dcl with no register".into()))?;
        let usage = instruction.tokens.first().copied().unwrap_or_default();
        let register = target.register;
        let width = target.mask().last().map_or(4, |last| last + 1);
        match register.kind {
            kind::INPUT | kind::OUTPUT => {
                let name = USAGES
                    .get(usize::try_from(usage & 0x1f).unwrap_or(usize::MAX))
                    .ok_or_else(|| unsupported(format!("the usage {}", usage & 0x1f)))?;
                let centroid = if target.result_modifier() & 4 != 0 {
                    "_centroid"
                } else {
                    ""
                };
                let semantic = format!("{name}{}{centroid}", (usage >> 16) & 0xf);
                let map = if register.kind == kind::INPUT {
                    &mut self.inputs
                } else {
                    &mut self.outputs
                };
                map.insert(register, Signature { semantic, width });
            }
            kind::SAMPLER => {
                self.samplers.insert(register.number, (usage >> 27) & 0xf);
            }
            kind::MISCTYPE => {
                let semantic = match register.number {
                    0 => "VPOS",
                    1 => "VFACE",
                    other => return Err(unsupported(format!("the misc register {other}"))),
                };
                let width = if register.number == 0 { 2 } else { 1 };
                self.inputs.insert(
                    register,
                    Signature {
                        semantic: semantic.to_owned(),
                        width,
                    },
                );
            }
            other => return Err(unsupported(format!("a dcl of register type {other}"))),
        }
        Ok(())
    }

    /// The register's HLSL name, or the literal `def` gives it.
    fn value(&self, register: Register, at: usize) -> Result<Value, HlslError> {
        let named = |name: String, width: usize| Ok(Value::Named { name, width });
        let n = register.number;
        match register.kind {
            kind::TEMP => named(format!("r{n}"), 4),
            kind::ADDR => named(format!("a{n}"), 4),
            kind::INPUT | kind::MISCTYPE => {
                let width = self.inputs.get(&register).map_or(4, |input| input.width);
                let name = match (register.kind, n) {
                    (kind::MISCTYPE, 0) => "vPos".to_owned(),
                    (kind::MISCTYPE, _) => "vFace".to_owned(),
                    _ => format!("v{n}"),
                };
                named(name, width)
            }
            kind::OUTPUT => named(
                format!("o{n}"),
                self.outputs.get(&register).map_or(4, |output| output.width),
            ),
            kind::COLOROUT => named(format!("oC{n}"), 4),
            kind::DEPTHOUT => named("oDepth".into(), 1),
            kind::CONST | kind::CONSTINT | kind::CONSTBOOL | kind::SAMPLER => {
                if let Some(literal) = self.literals.get(&register) {
                    return Ok(Value::Literal(literal.clone()));
                }
                if register.kind == kind::SAMPLER && self.unnamed_sampler(n) {
                    return named(format!("s{n}"), 4);
                }
                self.bound(register).ok_or_else(|| HlslError::Unsupported {
                    at,
                    what: format!(
                        "register {}{n}, which neither the constant table nor a def names",
                        prefix(register.kind)
                    ),
                })
            }
            other => Err(HlslError::Unsupported {
                at,
                what: format!("a register of type {other}"),
            }),
        }
    }

    /// Whether sampler `number` has a `dcl` and no constant of the table names it: it is
    /// declared and read as `s<number>`.
    fn unnamed_sampler(&self, number: u32) -> bool {
        self.samplers.contains_key(&number)
            && self
                .bound(Register {
                    kind: kind::SAMPLER,
                    number,
                })
                .is_none()
    }

    /// The constant of the table that holds `register`, as the expression that reads it.
    fn bound(&self, register: Register) -> Option<Value> {
        let set = match register.kind {
            kind::CONST => RegisterSet::Float4,
            kind::CONSTINT => RegisterSet::Int4,
            kind::CONSTBOOL => RegisterSet::Bool,
            _ => RegisterSet::Sampler,
        };
        let number = u16::try_from(register.number).ok()?;
        let constant = self.constants.iter().find(|constant| {
            constant.register_set == set
                && constant.index <= number
                && number < constant.index.saturating_add(constant.count)
        })?;
        let offset = usize::from(number - constant.index);
        access(
            constant.name.clone(),
            constant.type_info,
            &constant.members,
            offset,
        )
    }

    /// Resolves `register` to its enclosing row-major float matrix and row index, if any.
    pub(super) fn matrix_row(&self, register: Register) -> Option<MatrixRow> {
        if register.kind != kind::CONST || self.literals.contains_key(&register) {
            return None;
        }
        let number = u16::try_from(register.number).ok()?;
        let constant = self.constants.iter().find(|constant| {
            constant.register_set == RegisterSet::Float4
                && constant.index <= number
                && number < constant.index.saturating_add(constant.count)
        })?;
        let offset = usize::from(number - constant.index);
        access_matrix(
            constant.index,
            constant.name.clone(),
            constant.type_info,
            &constant.members,
            offset,
        )
    }

    /// A constant read at `param`'s register plus the address register `relative` names:
    /// an element of the array of the constant table that holds the register.
    fn relative(&self, param: Param, relative: u32, at: usize) -> Result<Value, HlslError> {
        let unsupported = |what: String| HlslError::Unsupported { at, what };
        let address = Param::read(relative, None);
        if address.register.kind != kind::ADDR || param.register.kind != kind::CONST {
            return Err(unsupported(format!(
                "a relative read of register type {} through register type {}",
                param.register.kind, address.register.kind
            )));
        }
        let number = u16::try_from(param.register.number).unwrap_or(u16::MAX);
        let constant = self
            .constants
            .iter()
            .find(|constant| {
                constant.register_set == RegisterSet::Float4
                    && constant.index <= number
                    && number < constant.index.saturating_add(constant.count)
                    && constant.type_info.elements > 1
            })
            .ok_or_else(|| {
                unsupported(format!(
                    "a relative read of c{number}, which no array in the constant table holds"
                ))
            })?;
        let component = address.swizzle()[0];
        let letter = ['x', 'y', 'z', 'w'][component];
        let alias = (address.register.number == 0)
            .then(|| self.addr_aliases.get(component).and_then(Option::as_ref))
            .flatten();
        let addr_expr = alias.map_or_else(
            || format!("a{}.{letter}", address.register.number),
            Clone::clone,
        );
        let offset = usize::from(number - constant.index);
        let name = if constant.type_info.class == 2 {
            let rows = usize::from(constant.type_info.rows.max(1));
            let int_addr = if alias.is_some() {
                addr_expr
            } else {
                format!("(int){addr_expr}")
            };
            let combined = if offset == 0 {
                int_addr
            } else {
                format!("({int_addr} + {offset})")
            };
            if rows == 1 {
                format!("{}[{combined}][0]", constant.name)
            } else {
                format!(
                    "{}[{combined} / {rows}][{combined} % {rows}]",
                    constant.name
                )
            }
        } else if offset == 0 {
            format!("{}[{addr_expr}]", constant.name)
        } else {
            format!("{}[{addr_expr} + {offset}]", constant.name)
        };
        let width = match constant.type_info.class {
            0 => 1,
            _ => usize::from(constant.type_info.columns.clamp(1, 4)),
        };
        Ok(Value::Named { name, width })
    }

    /// The declarations and `main` around `body`.
    fn render(&self, body: &[String]) -> Result<String, HlslError> {
        let mut text = String::new();
        for constant in self.constants {
            let _ = writeln!(text, "{}", declaration(constant)?);
        }
        let mut unnamed = 0;
        for (number, texture) in &self.samplers {
            if self.unnamed_sampler(*number) {
                let (function, _) = statement::coordinates(*texture);
                let ty = function.replace("tex", "sampler");
                let _ = writeln!(text, "{ty} s{number} : register(s{number});");
                unnamed += 1;
            }
        }
        if !self.constants.is_empty() || unnamed > 0 {
            text.push('\n');
        }
        let mut parameters = Vec::new();
        for (register, input) in &self.inputs {
            let Value::Named { name, .. } = self.value(*register, 0)? else {
                continue;
            };
            parameters.push(format!(
                "in {} {name} : {}",
                vector(input.width),
                input.semantic
            ));
        }
        for (register, output) in &self.outputs {
            let Value::Named { name, .. } = self.value(*register, 0)? else {
                continue;
            };
            parameters.push(format!(
                "out {} {name} : {}",
                vector(output.width),
                output.semantic
            ));
        }
        let _ = writeln!(text, "void main({})\n{{", parameters.join(", "));
        if self.address {
            text.push_str("    float4 a0;\n");
        }
        for temp in &self.temps {
            let _ = writeln!(text, "    float4 r{temp};");
        }
        for line in body {
            let _ = writeln!(text, "{line}");
        }
        text.push_str("}\n");
        Ok(text)
    }
}

/// A register type's assembly prefix.
const fn prefix(kind: u32) -> &'static str {
    match kind {
        kind::CONSTINT => "i",
        kind::CONSTBOOL => "b",
        kind::SAMPLER => "s",
        _ => "c",
    }
}

/// `float` or `floatN`.
fn vector(width: usize) -> String {
    if width == 1 {
        "float".to_owned()
    } else {
        format!("float{width}")
    }
}

/// A float's bits as an HLSL literal, `None` for a value that is not finite.
fn float(bits: u32) -> Option<String> {
    let value = f32::from_bits(bits);
    value.is_finite().then(|| format!("{value:?}"))
}

/// The registers one value of a type takes (an element of an array), and each one's width.
fn shape(info: TypeInfo, members: &[StructMember]) -> (usize, usize) {
    match info.class {
        0 => (1, 1),
        2 => (
            usize::from(info.rows.max(1)),
            usize::from(info.columns.clamp(1, 4)),
        ),
        5 => (
            members
                .iter()
                .map(|member| registers(member.type_info, &[]))
                .sum::<usize>()
                .max(1),
            4,
        ),
        _ => (1, usize::from(info.columns.clamp(1, 4))),
    }
}

/// The registers every element of a type takes.
fn registers(info: TypeInfo, members: &[StructMember]) -> usize {
    shape(info, members).0 * usize::from(info.elements.max(1))
}

/// The expression that reads the register `offset` registers into a value of a type named
/// `name`: an element, a member, a matrix row.
fn access(
    mut name: String,
    info: TypeInfo,
    members: &[StructMember],
    offset: usize,
) -> Option<Value> {
    let (per, width) = shape(info, members);
    if info.elements > 1 {
        let _ = write!(name, "[{}]", offset / per);
    }
    let mut within = offset % per;
    match info.class {
        2 => {
            let _ = write!(name, "[{within}]");
        }
        5 => {
            for member in members {
                let size = registers(member.type_info, &[]);
                if within < size {
                    return access(
                        format!("{name}.{}", member.name),
                        member.type_info,
                        &[],
                        within,
                    );
                }
                within -= size;
            }
            return None;
        }
        _ => {}
    }
    Some(Value::Named { name, width })
}

fn access_matrix(
    base_reg: u16,
    mut name: String,
    info: TypeInfo,
    members: &[StructMember],
    offset: usize,
) -> Option<MatrixRow> {
    let (per, _) = shape(info, members);
    let elem = offset / per;
    if info.elements > 1 {
        let _ = write!(name, "[{elem}]");
    }
    let elem_reg = base_reg.checked_add(u16::try_from(elem * per).ok()?)?;
    let mut within = offset % per;
    match info.class {
        2 if info.kind == 3 => Some(MatrixRow {
            base_reg: elem_reg,
            expr: name,
            rows: usize::from(info.rows.max(1)),
            cols: usize::from(info.columns.clamp(1, 4)),
            row: within,
        }),
        5 => {
            let mut member_reg = elem_reg;
            for member in members {
                let size = registers(member.type_info, &[]);
                if within < size {
                    return access_matrix(
                        member_reg,
                        format!("{name}.{}", member.name),
                        member.type_info,
                        &[],
                        within,
                    );
                }
                within -= size;
                member_reg = member_reg.checked_add(u16::try_from(size).ok()?)?;
            }
            None
        }
        _ => None,
    }
}

/// A type's HLSL spelling, but for a struct, which [`declaration`] declares.
fn type_name(info: TypeInfo) -> Option<String> {
    let scalar = match info.kind {
        1 => "bool",
        2 => "int",
        3 => "float",
        10 => "sampler",
        11 => "sampler1D",
        12 => "sampler2D",
        13 => "sampler3D",
        14 => "samplerCUBE",
        _ => return None,
    };
    let array = if info.elements > 1 {
        format!("[{}]", info.elements)
    } else {
        String::new()
    };
    let ty = match info.class {
        0 | 4 => scalar.to_owned(),
        1 => format!("{scalar}{}", info.columns),
        2 => format!("row_major {scalar}{}x{}", info.rows, info.columns),
        _ => return None,
    };
    Some(format!("{ty}\u{0}{array}"))
}

/// A constant's declaration with its type, register and initial value; a struct's type is
/// declared before it as `<name>_t`.
fn declaration(constant: &Constant) -> Result<String, HlslError> {
    let unsupported = |what: &str| HlslError::Unsupported {
        at: 0,
        what: format!("the constant {}, {what}", constant.name),
    };
    let info = constant.type_info;
    let mut prelude = String::new();
    let spelled = if info.class == 5 {
        let _ = writeln!(prelude, "struct {}_t\n{{", constant.name);
        for member in &constant.members {
            let spelled = type_name(member.type_info).ok_or_else(|| {
                unsupported("with a member of a type the decompiler does not declare")
            })?;
            let (ty, array) = spelled.split_once('\u{0}').unwrap_or((&spelled, ""));
            let _ = writeln!(prelude, "    {ty} {}{array};", member.name);
        }
        prelude.push_str("};\n");
        let array = if info.elements > 1 {
            format!("[{}]", info.elements)
        } else {
            String::new()
        };
        format!("{}_t\u{0}{array}", constant.name)
    } else {
        type_name(info).ok_or_else(|| unsupported("of a type the decompiler does not declare"))?
    };
    let (ty, array) = spelled.split_once('\u{0}').unwrap_or((&spelled, ""));
    let ty = format!("{prelude}{ty}");
    let array = array.to_owned();
    let register = match constant.register_set {
        RegisterSet::Bool => "b",
        RegisterSet::Int4 => "i",
        RegisterSet::Float4 => "c",
        RegisterSet::Sampler => "s",
        RegisterSet::Other(_) => return Err(unsupported("in a register set of no name")),
    };
    let mut text = format!(
        "{ty} {}{array} : register({register}{})",
        constant.name, constant.index
    );
    if let Some(default) = constant.default.as_ref().filter(|_| info.class != 5) {
        let _ = write!(
            text,
            " = {}",
            initial(constant, default)
                .ok_or_else(|| unsupported("whose initial value is not finite"))?
        );
    }
    text.push(';');
    Ok(text)
}

/// A constant's initial value from its registers' words: each register's first `columns`
/// words, every element and row in turn, zeros past the registers the table gives.
fn initial(constant: &Constant, words: &[u32]) -> Option<String> {
    let info = constant.type_info;
    let per = if info.class == 2 {
        usize::from(info.rows.max(1))
    } else {
        1
    };
    let width = if info.class == 0 {
        1
    } else {
        usize::from(info.columns.clamp(1, 4))
    };
    let mut values = Vec::new();
    for register in 0..per * usize::from(info.elements.max(1)) {
        for component in 0..width {
            let word = words.get(register * 4 + component).copied().unwrap_or(0);
            values.push(match info.kind {
                1 => (word != 0).to_string(),
                2 => i32::from_le_bytes(word.to_le_bytes()).to_string(),
                _ => float(word)?,
            });
        }
    }
    Some(match values.as_slice() {
        [one] => one.clone(),
        _ => format!("{{ {} }}", values.join(", ")),
    })
}
