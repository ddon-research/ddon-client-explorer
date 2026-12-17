//! An expression's postfix sequence turned into HLSL text, each operator's operands
//! parenthesized by `nDraw::OP_INFO`'s priority and direction.

use super::direct3d9::{Dimension, Texture};
use super::{Dialect, Names, Unresolved, value_type_name};
use crate::Error;
use crate::shader::{Expression, Sequence};
use std::fmt::Write as _;

/// The priority of a name, a literal or a call: nothing binds tighter.
const ATOM: u8 = 17;
/// The priority of a member, a swizzle or an index (`.`, `[]`, `()`).
const POSTFIX: u8 = 16;
/// The priority of a prefix operator and a cast.
const PREFIX: u8 = 15;

/// One operator of `nDraw::OPERATOR_TYPE`: its spelling, `OP_INFO`'s priority and whether it
/// groups right to left.
struct OpInfo {
    spelling: &'static str,
    priority: u8,
    right_to_left: bool,
}

/// `nDraw::OP_INFO`'s row for `optype`.
const fn op_info(optype: u16) -> Option<OpInfo> {
    let (spelling, priority, right_to_left) = match optype {
        143 | 145 => ("++", 15, true),
        142 | 144 => ("--", 15, true),
        126 => ("~", 15, true),
        33 => ("!", 15, true),
        151 => ("+", 15, true),
        152 => ("-", 15, true),
        42 => ("*", 14, false),
        47 => ("/", 14, false),
        37 => ("%", 14, false),
        43 => ("+", 13, false),
        45 => ("-", 13, false),
        146 => ("<<", 12, false),
        147 => (">>", 12, false),
        60 => ("<", 11, false),
        62 => (">", 11, false),
        139 => ("<=", 11, false),
        138 => (">=", 11, false),
        136 => ("==", 10, false),
        137 => ("!=", 10, false),
        38 => ("&", 9, false),
        94 => ("^", 8, false),
        124 => ("|", 7, false),
        140 => ("&&", 6, false),
        141 => ("||", 5, false),
        63 => ("?", 4, false),
        58 => (":", 4, false),
        61 => ("=", 3, true),
        129 => ("*=", 3, true),
        128 => ("/=", 3, true),
        133 => ("%=", 3, true),
        131 => ("+=", 3, true),
        130 => ("-=", 3, true),
        148 => ("<<=", 3, true),
        149 => (">>=", 3, true),
        132 => ("&=", 3, true),
        135 => ("^=", 3, true),
        134 => ("|=", 3, true),
        44 => (",", 2, false),
        91 => ("[", 16, false),
        123 => ("{", 16, false),
        _ => return None,
    };
    Some(OpInfo {
        spelling,
        priority,
        right_to_left,
    })
}

/// How many operands an operator takes: its `argument_num` where the sequence gives one,
/// otherwise one for a prefix or postfix operator, three for `?:` and two for the rest.
const fn operator_arity(optype: u16, arguments: u16) -> u16 {
    if arguments != 0 {
        return arguments;
    }
    match optype {
        143 | 142 | 145 | 144 | 126 | 33 | 151 | 152 => 1,
        _ => 2,
    }
}

/// `OP_INC` and `OP_DEC`, written after their operand.
const POSTFIX_OPERATORS: [u16; 2] = [143, 142];

/// `nDraw::FUNCTION_INFO`'s names, by `nDraw::FUNCTION_TYPE` from 1.
const FUNCTION_NAMES: [&str; 109] = [
    "",
    "abs",
    "acos",
    "all",
    "any",
    "asfloat",
    "asin",
    "asint",
    "asuint",
    "atan",
    "atan2",
    "ceil",
    "clamp",
    "clip",
    "cos",
    "cosh",
    "cross",
    "D3DCOLORtoUBYTE4",
    "ddx",
    "ddy",
    "degrees",
    "determinant",
    "distance",
    "dot",
    "exp",
    "exp2",
    "faceforward",
    "floor",
    "fmod",
    "frac",
    "frexp",
    "fwidth",
    "GetRenderTargetSampleCount",
    "GetRenderTargetSamplePosition",
    "isfinite",
    "isinf",
    "isnan",
    "ldexp",
    "length",
    "lerp",
    "lit",
    "log",
    "log10",
    "log2",
    "max",
    "min",
    "modf",
    "mul",
    "noise",
    "normalize",
    "pow",
    "radians",
    "reflect",
    "refract",
    "round",
    "rsqrt",
    "saturate",
    "sign",
    "sin",
    "sincos",
    "sinh",
    "smoothstep",
    "sqrt",
    "step",
    "tan",
    "tanh",
    "mix",
    "mod",
    "fract",
    "dFdx",
    "dFdy",
    "inversesqrt",
    "tex1D",
    "tex1Dbias",
    "tex1Dgrad",
    "tex1Dlod",
    "tex1Dproj",
    "tex2D",
    "tex2Dbias",
    "tex2Dgrad",
    "tex2Dlod",
    "tex2Dproj",
    "tex3D",
    "tex3Dbias",
    "tex3Dgrad",
    "tex3Dlod",
    "tex3Dproj",
    "texCUBE",
    "texCUBEbias",
    "texCUBEgrad",
    "texCUBElod",
    "texCUBEproj",
    "transpose",
    "trunc",
    "texDepth2D_precise",
    "Sample",
    "SampleBias",
    "SampleCmp",
    "SampleCmpLevelZero",
    "SampleGrad",
    "SampleLevel",
    "Load",
    "GetSamplePosition",
    "GetDimensions",
    "Gather",
    "CalculateLevelOfDetail",
    "CalculateLevelOfDetailUnclamped",
    "Append",
    "RestartStrip",
];

/// The name of intrinsic `id` (`nDraw::FUNCTION_INFO`), `None` past the table.
pub fn intrinsic_name(id: u16) -> Option<&'static str> {
    FUNCTION_NAMES
        .get(usize::from(id).checked_sub(1)?)
        .copied()
        .filter(|name| !name.is_empty())
}

/// A value on the stack: its text and the priority of its outermost operator.
struct Operand {
    text: String,
    priority: u8,
}

impl Operand {
    const fn atom(text: String) -> Self {
        Self {
            text,
            priority: ATOM,
        }
    }

    /// The text, parenthesized when its operator binds looser than `priority`, or as loose
    /// and `tie` says so.
    fn at(&self, priority: u8, tie: bool) -> String {
        if self.priority < priority || (tie && self.priority == priority) {
            format!("({})", self.text)
        } else {
            self.text.clone()
        }
    }
}

/// The values `expression` leaves, its sequence read in postfix order.
fn evaluate(expression: &Expression, names: &Names<'_>) -> Result<Vec<Operand>, Error> {
    let mut stack: Vec<Operand> = Vec::new();
    for sequence in &expression.sequences {
        let operand = step(*sequence, &mut stack, names)?;
        stack.push(operand);
    }
    Ok(stack)
}

/// `expression` as HLSL text: it leaves one value.
pub(super) fn write(expression: &Expression, names: &Names<'_>) -> Result<String, Error> {
    match <[Operand; 1]>::try_from(evaluate(expression, names)?) {
        Ok([operand]) => Ok(operand.text),
        Err(stack) => Err(names.refused(format!(
            "an expression leaves {} values, not one: {:?}",
            stack.len(),
            expression.sequences
        ))),
    }
}

/// A declaration's initializer: one value, or an array's elements in braces.
pub(super) fn write_initializer(
    expression: &Expression,
    names: &Names<'_>,
) -> Result<String, Error> {
    let values = evaluate(expression, names)?;
    match values.as_slice() {
        [] => Err(names.refused("an initializer leaves no value".to_owned())),
        [value] => Ok(value.text.clone()),
        values => Ok(format!("{{{}}}", joined(values))),
    }
}

/// A `return` expression: in Direct3D 9, a brace-list literal for a scalar, vector or matrix
/// return type is written as a type constructor (`float4(...)`) rather than `{...}`.
pub(super) fn write_return(expression: &Expression, names: &Names<'_>) -> Result<String, Error> {
    if names.dialect == Dialect::Tree {
        return write_initializer(expression, names);
    }
    let values = evaluate(expression, names)?;
    let ret = &names.body.ret;
    let numeric_ret = matches!(ret.ctype, 2..=4) && (ret.type_info >> 20) <= 1;
    match values.as_slice() {
        [] => Err(names.refused("an initializer leaves no value".to_owned())),
        [value] => {
            if numeric_ret && value.text.starts_with('{') && value.text.ends_with('}') {
                let inner = &value.text[1..value.text.len() - 1];
                Ok(format!("{}({inner})", names.effect.variable_type(ret)))
            } else {
                Ok(value.text.clone())
            }
        }
        values if numeric_ret => Ok(format!(
            "{}({})",
            names.effect.variable_type(ret),
            joined(values)
        )),
        values => Ok(format!("{{{}}}", joined(values))),
    }
}

/// The `count` operands on top of the stack, in order.
fn pop(stack: &mut Vec<Operand>, count: u16, names: &Names<'_>) -> Result<Vec<Operand>, Error> {
    let count = usize::from(count);
    let from = stack.len().checked_sub(count).ok_or_else(|| {
        names.refused(format!(
            "a sequence takes {count} operands and the stack holds fewer"
        ))
    })?;
    Ok(stack.split_off(from))
}

fn joined(operands: &[Operand]) -> String {
    operands
        .iter()
        .map(|operand| operand.at(3, false))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The value one sequence word leaves on the stack, its operands taken off it.
fn step(sequence: Sequence, stack: &mut Vec<Operand>, names: &Names<'_>) -> Result<Operand, Error> {
    Ok(match sequence {
        Sequence::Variable { cbuffer, variable } => {
            Operand::atom(names.variable(cbuffer, variable)?)
        }
        Sequence::Immediate { value, offset } => {
            let text = names.immediate(value, offset)?;
            let priority = if text.starts_with('-') { PREFIX } else { ATOM };
            Operand { text, priority }
        }
        Sequence::Operator {
            arguments,
            operator,
        } => {
            let operands = pop(stack, operator_arity(operator, arguments), names)?;
            operator_text(operator, &operands, names)?
        }
        Sequence::Subscript {
            count, components, ..
        } => {
            let [object] = single(pop(stack, 1, names)?, names)?;
            let swizzle = swizzle(count, components, sequence);
            Operand {
                text: format!("{}.{swizzle}", object.at(POSTFIX, false)),
                priority: POSTFIX,
            }
        }
        Sequence::Function { .. } | Sequence::Intrinsic { .. } | Sequence::Method { .. } => {
            call(sequence, stack, names)?
        }
        Sequence::Cast(value) => {
            let [operand] = single(pop(stack, 1, names)?, names)?;
            cast(&value_type_name(value), &operand)
        }
        Sequence::StructCast { hstruct, .. } => {
            let [operand] = single(pop(stack, 1, names)?, names)?;
            cast(&names.object_name(hstruct), &operand)
        }
        Sequence::Construct { arguments, value } => {
            let operands = pop(stack, arguments, names)?;
            if names.dialect == Dialect::Direct3D9
                && operands.len() == 1
                && matches!(value.class, 3 | 4)
            {
                cast(&value_type_name(value), &operands[0])
            } else {
                Operand::atom(format!("{}({})", value_type_name(value), joined(&operands)))
            }
        }
        Sequence::Member { member, hstruct } => {
            let [object] = single(pop(stack, 1, names)?, names)?;
            Operand {
                text: format!(
                    "{}.{}",
                    object.at(POSTFIX, false),
                    names.member(hstruct, member)?
                ),
                priority: POSTFIX,
            }
        }
        Sequence::System {
            kind,
            object,
            texture,
        } => Operand::atom(names.system(kind, object, texture)),
        Sequence::DefaultArgument { function, argument } => {
            Operand::atom(names.unresolved(Unresolved::DefaultArgument { function, argument }))
        }
        Sequence::ImmediateConstruct { arguments, .. } => {
            let operands = pop(stack, u16::from(arguments), names)?;
            Operand::atom(format!("{{{}}}", joined(&operands)))
        }
    })
}

/// A call: of the effect's function, of an intrinsic, or of an object's method, whose object
/// is the operand before its arguments.
fn call(sequence: Sequence, stack: &mut Vec<Operand>, names: &Names<'_>) -> Result<Operand, Error> {
    let unnamed =
        |what: &str, id: u16| names.refused(format!("{what} {id} is not in FUNCTION_INFO"));
    Ok(match sequence {
        Sequence::Function {
            arguments,
            function,
        } => {
            let operands = pop(stack, arguments, names)?;
            Operand::atom(format!(
                "{}({})",
                names.callee(function)?,
                joined(&operands)
            ))
        }
        Sequence::Intrinsic {
            arguments,
            intrinsic,
        } => {
            let operands = pop(stack, arguments, names)?;
            let name = intrinsic_name(intrinsic).ok_or_else(|| unnamed("intrinsic", intrinsic))?;
            Operand::atom(format!("{name}({})", joined(&operands)))
        }
        Sequence::Method {
            arguments,
            function,
        } => {
            let mut operands = pop(stack, arguments.saturating_add(1), names)?;
            let object = operands.remove(0);
            if names.dialect == Dialect::Direct3D9
                && let Some(texture) = names.texture(&object.text)
            {
                return texture_call(function, &texture, &operands, names).map(Operand::atom);
            }
            let name = intrinsic_name(function).ok_or_else(|| unnamed("method", function))?;
            Operand {
                text: format!(
                    "{}.{name}({})",
                    object.at(POSTFIX, false),
                    joined(&operands)
                ),
                priority: POSTFIX,
            }
        }
        _ => return Err(names.refused(format!("{sequence:?} is not a call"))),
    })
}

/// `nDraw::FUNCTION_TYPE`'s `SampleCmpLevelZero`.
const SAMPLE_CMP_LEVEL_ZERO: u16 = 99;
/// `nDraw::FUNCTION_TYPE`'s `Load`.
const LOAD: u16 = 102;
/// The sampler a `Load` reads its texture through: `Load` names none.
// inferred: the name of the sampler a Direct3D 9 `Load` reads through.
const LOAD_SAMPLER: &str = "__load";

/// A texture's sampling method in Direct3D 9: `Sample`, `SampleBias`, `SampleGrad` and
/// `SampleLevel` as `tex*`, `tex*bias`, `tex*grad` and `tex*lod` through the combined sampler
/// of the method's sampler and the texture; `Sample`'s texel offset added to the coordinates
/// in units of the texture's inverse size. A 2D texture's `SampleCmpLevelZero` is `tex2Dlod`
/// with the reference depth in the third coordinate, and its `Load` `tex2Dlod` at the texel's
/// centre and mip level ([`load`]). Any other method is refused.
fn texture_call(
    method: u16,
    texture: &Texture,
    operands: &[Operand],
    names: &Names<'_>,
) -> Result<String, Error> {
    let refused = || {
        names.refused(format!(
            "method {} of {} has no Direct3D 9 form here",
            intrinsic_name(method).unwrap_or("?"),
            texture.name
        ))
    };
    if names.bridge_tex
        && names
            .slots
            .is_some_and(|states| states.crc(usize::from(texture.index)) == Ok(0))
        && let Some(literal) =
            super::bridge_tex::unbound_texture_literal(names.effect, texture.index)
    {
        return Ok(if method == SAMPLE_CMP_LEVEL_ZERO {
            format!("{literal}.x")
        } else {
            literal
        });
    }
    if method == LOAD {
        return load(texture, operands, names)
            .map(|expr| maybe_decode_sample(expr, texture, names))
            .ok_or_else(refused);
    }
    let [sampler, coordinates, rest @ ..] = operands else {
        return Err(refused());
    };
    if method == SAMPLE_CMP_LEVEL_ZERO {
        let [compare] = rest else {
            return Err(refused());
        };
        if texture.dimension != Dimension::Two {
            return Err(refused());
        }
        let sampler = names.combined_sampler(&sampler.text, texture);
        // inferred: a depth texture's comparison in Direct3D 9 reads the reference depth from
        // the coordinates' third component.
        return Ok(format!(
            "tex2Dlod({sampler}, float4({}, {}, 0)).x",
            coordinates.at(3, false),
            compare.at(3, false)
        ));
    }
    let suffix = texture.dimension.suffix();
    let sampler = names.combined_sampler(&sampler.text, texture);
    let uv = coordinates.at(3, false);
    let offset_mask = match texture.dimension {
        Dimension::One => ".x",
        Dimension::Two => ".xy",
        Dimension::Three | Dimension::Cube => ".xyz",
    };
    let offset = |offset: &Operand| {
        format!(
            "{} + {} * {}{offset_mask}",
            coordinates.at(13, false),
            offset.at(14, false),
            names.inverse_size(texture)
        )
    };
    let padded = |uv: &str, last: &Operand| {
        let padding = ", 0".repeat(3 - texture.dimension.coordinates());
        format!("float4({uv}{padding}, {})", last.at(3, false))
    };
    let raw_sample = match (method, rest) {
        (96, []) => format!("tex{suffix}({sampler}, {uv})"),
        (96, [by]) => format!("tex{suffix}({sampler}, {})", offset(by)),
        (97, [bias]) => format!("tex{suffix}bias({sampler}, {})", padded(&uv, bias)),
        (101, [level]) => format!("tex{suffix}lod({sampler}, {})", padded(&uv, level)),
        (101, [level, by]) => format!("tex{suffix}lod({sampler}, {})", padded(&offset(by), level)),
        (100, [x, y]) => format!(
            "tex{suffix}grad({sampler}, {uv}, {}, {})",
            x.at(3, false),
            y.at(3, false)
        ),
        _ => return Err(refused()),
    };
    Ok(maybe_decode_sample(raw_sample, texture, names))
}

fn maybe_decode_sample(expr: String, texture: &Texture, names: &Names<'_>) -> String {
    if names.bridge_tex
        && let Some(modes) = names.decode_modes
        && let Some(mode) = super::bridge_tex::decode_mode_of(names.slots, texture.index)
    {
        return super::bridge_tex::wrap_texture_sample(&expr, mode, &mut modes.borrow_mut());
    }
    expr
}

/// A 2D texture's `Load(location)` or `Load(location, offset)` in Direct3D 9: `tex2Dlod`
/// through the texture's `__load` sampler at the texel's centre, `(location.xy [+ offset] +
/// 0.5)` in units of the texture's inverse size, and the mip level `location.z`. `None` for
/// any other dimension or count of operands.
fn load(texture: &Texture, operands: &[Operand], names: &Names<'_>) -> Option<String> {
    if texture.dimension != Dimension::Two {
        return None;
    }
    let (location, offset) = match operands {
        [location] => (location, String::new()),
        [location, offset] => (location, format!(" + {}", offset.at(13, true))),
        _ => return None,
    };
    let sampler = names.combined_sampler(LOAD_SAMPLER, texture);
    let location = location.at(POSTFIX, false);
    Some(format!(
        "tex2Dlod({sampler}, float4(({location}.xy{offset} + 0.5) * {}.xy, 0, {location}.z))",
        names.inverse_size(texture)
    ))
}

fn single(operands: Vec<Operand>, names: &Names<'_>) -> Result<[Operand; 1], Error> {
    <[Operand; 1]>::try_from(operands)
        .map_err(|_| names.refused("a sequence takes one operand".to_owned()))
}

fn cast(type_name: &str, operand: &Operand) -> Operand {
    Operand {
        text: format!("({type_name}){}", operand.at(PREFIX, false)),
        priority: PREFIX,
    }
}

/// A subscript's components: `xyzw` of a vector, `_mRC` of a matrix (row and column from 0).
fn swizzle(count: u8, components: [u8; 4], sequence: Sequence) -> String {
    let Sequence::Subscript { cols, rows, .. } = sequence else {
        return String::new();
    };
    let take = usize::from(count.min(4));
    if rows <= 1 {
        components[..take]
            .iter()
            .map(|component| {
                ["x", "y", "z", "w"]
                    .get(usize::from(*component))
                    .copied()
                    .unwrap_or("?")
            })
            .collect()
    } else {
        let cols = cols.max(1);
        components[..take]
            .iter()
            .fold(String::new(), |mut text, component| {
                let _ = write!(text, "_m{}{}", component / cols, component % cols);
                text
            })
    }
}

/// An operator applied to its operands.
fn operator_text(optype: u16, operands: &[Operand], names: &Names<'_>) -> Result<Operand, Error> {
    let info = op_info(optype)
        .ok_or_else(|| names.refused(format!("operator {optype} is not in OP_INFO")))?;
    let p = info.priority;
    Ok(match (optype, operands) {
        (91, [array, index]) => Operand {
            text: format!("{}[{}]", array.at(POSTFIX, false), index.text),
            priority: POSTFIX,
        },
        (123, operands) => Operand::atom(format!("{{{}}}", joined(operands))),
        (63, [condition, choices]) => Operand {
            text: format!("{} ? {}", condition.at(p, true), choices.at(p, false)),
            priority: p,
        },
        (_, [operand]) if POSTFIX_OPERATORS.contains(&optype) => Operand {
            text: format!("{}{}", operand.at(POSTFIX, false), info.spelling),
            priority: p,
        },
        (_, [operand]) => Operand {
            text: format!("{}{}", info.spelling, operand.at(p, false)),
            priority: p,
        },
        (_, [left, right]) => Operand {
            text: format!(
                "{} {} {}",
                left.at(p, info.right_to_left),
                info.spelling,
                right.at(p, !info.right_to_left)
            ),
            priority: p,
        },
        _ => {
            return Err(names.refused(format!(
                "operator {} takes {} operands",
                info.spelling,
                operands.len()
            )));
        }
    })
}
