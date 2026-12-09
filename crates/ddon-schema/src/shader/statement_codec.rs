//! A function's statements (`nDraw::ST_*`, `nDrawShader.h`) and expressions (`nDraw::SQ_*`)
//! read and written sequentially in the PC layout (`rShader2::mapStatement`).

use super::statement::{
    Attribute, Expression, MAX_DEPTH, Sequence, Statement, ValueType, sequence,
};
use super::{count_at, expect_at, position, seek};
use crate::Error;
use crate::core::{Bits, bit_field, pack_bits, refused};
use binrw::{BinRead, BinResult, BinWrite};
use std::io::{Read, Seek, Write};

/// The refusal of a file offset past 32 bits in the PC layout.
const FAR: Error = Error::Invalid {
    what: "a file offset",
    why: "it does not fit the PC layout's 32 bits",
};

/// The refusal of a `Statement::Empty` where the format stores an absent pointer.
const EMPTY_UNWRAPPED: Error = Error::Invalid {
    what: "a statement",
    why: "Statement::Empty cannot be written where an absent statement is None",
};

const fn bits(name: &'static str, value: u32, width: u32) -> Bits {
    Bits { name, value, width }
}

fn nonzero_unused(at: u64, what: &'static str, found: u32) -> binrw::Error {
    refused(
        at,
        Error::Unexpected {
            what,
            at: crate::core::at(at),
            found: u64::from(found),
            expected: 0,
        },
    )
}

fn check_zero(at: u64, what: &'static str, found: u32) -> BinResult<()> {
    if found == 0 {
        Ok(())
    } else {
        Err(nonzero_unused(at, what, found))
    }
}

/// Reads a statement sequentially from the PC layout at the reader's position.
pub(super) fn read_statement<R: Read + Seek>(reader: &mut R, depth: usize) -> BinResult<Statement> {
    let here = position(reader)?;
    if depth > MAX_DEPTH {
        return Err(refused(
            here,
            Error::Invalid {
                what: "a function's statement",
                why: "the statements nest past 256 levels",
            },
        ));
    }
    let word = u32::read_le(reader)?;
    let attr = Attribute {
        kind: bit_field(word, 4, 4),
        count: bit_field(word, 8, 8),
    };
    match word & 0xf {
        1 => read_block(reader, attr, word, depth),
        2 => {
            check_zero(here, "ST_DECLARATION unused bits", word >> 18)?;
            let (slot, pointer) = read_slot(reader)?;
            Ok(Statement::Declaration {
                variable: bit_field(word, 4, 14),
                initializer: read_optional_expression(reader, slot, pointer)?,
            })
        }
        3 => Ok(Statement::Expression(read_expression_body(
            reader, here, word,
        )?)),
        4 => read_if(reader, here, attr, word, depth),
        kind @ (5 | 7 | 8) => read_expr_and_body(reader, here, kind, attr, word, depth),
        6 => read_for(reader, attr, word, depth),
        9 => read_case(reader, here, word),
        kind @ (10 | 12 | 13) => {
            check_zero(here, "a jump statement's unused bits", word >> 4)?;
            Ok(match kind {
                10 => Statement::Break,
                12 => Statement::Continue,
                _ => Statement::Discard,
            })
        }
        11 => {
            check_zero(here, "ST_RETURN unused bits", word >> 4)?;
            let (slot, pointer) = read_slot(reader)?;
            Ok(Statement::Return(read_optional_expression(
                reader, slot, pointer,
            )?))
        }
        kind => Err(refused(
            here,
            Error::Field {
                record: format!("a statement at 0x{here:x}"),
                field: "type",
                why: format!("{kind} is no STATEMENT_TYPE this reader knows"),
            },
        )),
    }
}

fn read_block<R: Read + Seek>(
    reader: &mut R,
    attribute: Attribute,
    word: u32,
    depth: usize,
) -> BinResult<Statement> {
    let count = usize::from(bit_field::<u16>(word, 16, 16));
    let slots = read_slots(reader, count)?;
    Ok(Statement::Block {
        attribute,
        statements: read_children(reader, &slots, depth)?,
    })
}

fn read_if<R: Read + Seek>(
    reader: &mut R,
    here: u64,
    attribute: Attribute,
    word: u32,
    depth: usize,
) -> BinResult<Statement> {
    check_zero(here, "ST_IF unused bits", word >> 16)?;
    let cond = read_slot(reader)?;
    let then = read_slot(reader)?;
    let otherwise = read_slot(reader)?;
    let condition = read_required_expression(reader, cond.0, cond.1, "ST_IF condition")?;
    let then = Box::new(read_child(reader, then.0, then.1, depth)?);
    let otherwise = if otherwise.1 == 0 {
        None
    } else {
        Some(Box::new(read_child(
            reader,
            otherwise.0,
            otherwise.1,
            depth,
        )?))
    };
    Ok(Statement::If {
        attribute,
        condition,
        then,
        otherwise,
    })
}

fn read_expr_and_body<R: Read + Seek>(
    reader: &mut R,
    here: u64,
    kind: u32,
    attribute: Attribute,
    word: u32,
    depth: usize,
) -> BinResult<Statement> {
    check_zero(here, "a control statement's unused bits", word >> 16)?;
    let expr = read_slot(reader)?;
    let body = read_slot(reader)?;
    let expression =
        read_required_expression(reader, expr.0, expr.1, "a loop or switch condition")?;
    let body = Box::new(read_child(reader, body.0, body.1, depth)?);
    Ok(match kind {
        5 => Statement::While {
            attribute,
            condition: expression,
            body,
        },
        7 => Statement::Do {
            attribute,
            condition: expression,
            body,
        },
        _ => Statement::Switch {
            attribute,
            selector: expression,
            body,
        },
    })
}

fn read_for<R: Read + Seek>(
    reader: &mut R,
    attribute: Attribute,
    word: u32,
    depth: usize,
) -> BinResult<Statement> {
    let init_num = usize::from(bit_field::<u8>(word, 16, 8));
    let iter_num = usize::from(bit_field::<u8>(word, 24, 8));
    let cond = read_slot(reader)?;
    let body = read_slot(reader)?;
    let init_slots = read_slots(reader, init_num)?;
    let iter_slots = read_slots(reader, iter_num)?;
    let condition = read_optional_expression(reader, cond.0, cond.1)?;
    let body = Box::new(read_child(reader, body.0, body.1, depth)?);
    let initializers = read_children(reader, &init_slots, depth)?;
    let iterators = read_children(reader, &iter_slots, depth)?;
    Ok(Statement::For {
        attribute,
        initializers,
        condition,
        iterators,
        body,
    })
}

fn read_case<R: Read + Seek>(reader: &mut R, here: u64, word: u32) -> BinResult<Statement> {
    check_zero(here, "ST_CASE unused bits", bit_field(word, 4, 27))?;
    let value = i32::read_le(reader)?;
    let is_default = word >> 31 != 0;
    if is_default {
        check_zero(here + 4, "ST_CASE default value", value.cast_unsigned())?;
    }
    Ok(Statement::Case((!is_default).then_some(value)))
}

fn read_slot<R: Read + Seek>(reader: &mut R) -> BinResult<(u64, u64)> {
    let slot = position(reader)?;
    let pointer = u64::from(u32::read_le(reader)?);
    Ok((slot, pointer))
}

fn read_slots<R: Read + Seek>(reader: &mut R, count: usize) -> BinResult<Vec<(u64, u64)>> {
    let mut slots = Vec::with_capacity(count);
    for _ in 0..count {
        slots.push(read_slot(reader)?);
    }
    Ok(slots)
}

fn read_child<R: Read + Seek>(
    reader: &mut R,
    slot: u64,
    pointer: u64,
    depth: usize,
) -> BinResult<Statement> {
    if pointer == 0 {
        return Ok(Statement::Empty);
    }
    expect_at("a child statement", slot, pointer, position(reader)?)?;
    read_statement(reader, depth + 1)
}

fn read_children<R: Read + Seek>(
    reader: &mut R,
    slots: &[(u64, u64)],
    depth: usize,
) -> BinResult<Vec<Statement>> {
    let mut children = Vec::with_capacity(slots.len());
    for &(slot, pointer) in slots {
        children.push(read_child(reader, slot, pointer, depth)?);
    }
    Ok(children)
}

fn read_optional_expression<R: Read + Seek>(
    reader: &mut R,
    slot: u64,
    pointer: u64,
) -> BinResult<Option<Expression>> {
    if pointer == 0 {
        return Ok(None);
    }
    expect_at("an expression", slot, pointer, position(reader)?)?;
    read_expression(reader).map(Some)
}

fn read_required_expression<R: Read + Seek>(
    reader: &mut R,
    slot: u64,
    pointer: u64,
    what: &'static str,
) -> BinResult<Expression> {
    if pointer == 0 {
        return Err(refused(
            slot,
            Error::Invalid {
                what,
                why: "the expression pointer is 0",
            },
        ));
    }
    expect_at(what, slot, pointer, position(reader)?)?;
    read_expression(reader)
}

fn read_expression<R: Read + Seek>(reader: &mut R) -> BinResult<Expression> {
    let here = position(reader)?;
    let word = u32::read_le(reader)?;
    if word & 0xf != 3 {
        return Err(refused(
            here,
            Error::Field {
                record: format!("an expression at 0x{here:x}"),
                field: "type",
                why: format!("{} is not STT_EXPRESSION", word & 0xf),
            },
        ));
    }
    read_expression_body(reader, here, word)
}

fn read_expression_body<R: Read + Seek>(
    reader: &mut R,
    here: u64,
    word: u32,
) -> BinResult<Expression> {
    let count = usize::try_from(word >> 4).unwrap_or(usize::MAX);
    let mut sequences = Vec::with_capacity(count);
    for _ in 0..count {
        let seq_at = position(reader)?;
        let raw = u32::read_le(reader)?;
        let unused = match raw & 0xf {
            8 => raw >> 20,
            9 => raw >> 24,
            _ => 0,
        };
        check_zero(seq_at, "a sequence's unused bits", unused)?;
        let parsed = sequence(raw).ok_or_else(|| {
            refused(
                seq_at,
                Error::Field {
                    record: format!("an expression at 0x{here:x}"),
                    field: "a sequence's type",
                    why: format!("{} is no SEQUENCE_TYPE this reader knows", raw & 0xf),
                },
            )
        })?;
        sequences.push(parsed);
    }
    Ok(Expression { sequences })
}

/// Writes a statement sequentially in the PC layout, patching all child pointers.
pub(super) fn write_statement<W: Write + Seek>(
    writer: &mut W,
    statement: &Statement,
) -> BinResult<()> {
    let here = position(writer)?;
    match statement {
        Statement::Block {
            attribute,
            statements,
        } => write_block(writer, here, *attribute, statements),
        Statement::Declaration {
            variable,
            initializer,
        } => {
            let word = pack_bits(&[
                bits("a statement's type", 2, 4),
                bits("ST_DECLARATION variable", (*variable).into(), 14),
            ])
            .map_err(|error| refused(here, error))?;
            word.write_le(writer)?;
            let slot = write_zero_slot(writer)?;
            if let Some(expr) = initializer {
                write_child_expression(writer, slot, expr)?;
            }
            Ok(())
        }
        Statement::Expression(expr) => write_expression(writer, expr),
        Statement::If {
            attribute,
            condition,
            then,
            otherwise,
        } => write_if(
            writer,
            here,
            *attribute,
            condition,
            then,
            otherwise.as_deref(),
        ),
        Statement::While {
            attribute,
            condition,
            body,
        } => write_expr_and_body(writer, here, 5, *attribute, condition, body),
        Statement::Do {
            attribute,
            condition,
            body,
        } => write_expr_and_body(writer, here, 7, *attribute, condition, body),
        Statement::Switch {
            attribute,
            selector,
            body,
        } => write_expr_and_body(writer, here, 8, *attribute, selector, body),
        Statement::For {
            attribute,
            initializers,
            condition,
            iterators,
            body,
        } => write_for(
            writer,
            here,
            *attribute,
            initializers,
            condition.as_ref(),
            iterators,
            body,
        ),
        Statement::Case(value) => {
            let (is_default, raw) = value.map_or((1u32, 0i32), |value| (0u32, value));
            (9u32 | (is_default << 31)).write_le(writer)?;
            raw.write_le(writer)
        }
        Statement::Break => 10u32.write_le(writer),
        Statement::Return(expr) => {
            11u32.write_le(writer)?;
            let slot = write_zero_slot(writer)?;
            if let Some(expr) = expr {
                write_child_expression(writer, slot, expr)?;
            }
            Ok(())
        }
        Statement::Continue => 12u32.write_le(writer),
        Statement::Discard => 13u32.write_le(writer),
        Statement::Empty => Err(refused(here, EMPTY_UNWRAPPED)),
    }
}

fn attr_header(kind: u32, attr: Attribute, extra: Bits) -> Result<u32, Error> {
    pack_bits(&[
        bits("a statement's type", kind, 4),
        bits("a statement's attrtype", attr.kind.into(), 4),
        bits("a statement's attrcount", attr.count.into(), 8),
        extra,
    ])
}

fn write_block<W: Write + Seek>(
    writer: &mut W,
    here: u64,
    attribute: Attribute,
    statements: &[Statement],
) -> BinResult<()> {
    let count: u16 = count_at(writer, statements.len(), "ST_BLOCK statement_num")?;
    let word = attr_header(
        1,
        attribute,
        bits("ST_BLOCK statement_num", count.into(), 16),
    )
    .map_err(|error| refused(here, error))?;
    word.write_le(writer)?;
    let slots = write_zero_slots(writer, statements.len())?;
    for (slot, child) in slots.into_iter().zip(statements) {
        write_child_statement(writer, slot, child)?;
    }
    Ok(())
}

fn write_if<W: Write + Seek>(
    writer: &mut W,
    here: u64,
    attribute: Attribute,
    condition: &Expression,
    then: &Statement,
    otherwise: Option<&Statement>,
) -> BinResult<()> {
    let word = attr_header(4, attribute, bits("ST_IF reserved", 0, 16))
        .map_err(|error| refused(here, error))?;
    word.write_le(writer)?;
    let cond_slot = write_zero_slot(writer)?;
    let then_slot = write_zero_slot(writer)?;
    let else_slot = write_zero_slot(writer)?;
    write_child_expression(writer, cond_slot, condition)?;
    write_child_statement(writer, then_slot, then)?;
    if let Some(other) = otherwise {
        if matches!(other, Statement::Empty) {
            return Err(refused(here, EMPTY_UNWRAPPED));
        }
        write_child_statement(writer, else_slot, other)?;
    }
    Ok(())
}

fn write_for<W: Write + Seek>(
    writer: &mut W,
    here: u64,
    attribute: Attribute,
    initializers: &[Statement],
    condition: Option<&Expression>,
    iterators: &[Statement],
    body: &Statement,
) -> BinResult<()> {
    let init_num: u8 = count_at(writer, initializers.len(), "ST_FOR initializer_num")?;
    let iter_num: u8 = count_at(writer, iterators.len(), "ST_FOR iterator_num")?;
    let word = pack_bits(&[
        bits("a statement's type", 6, 4),
        bits("a statement's attrtype", attribute.kind.into(), 4),
        bits("a statement's attrcount", attribute.count.into(), 8),
        bits("ST_FOR initializer_num", init_num.into(), 8),
        bits("ST_FOR iterator_num", iter_num.into(), 8),
    ])
    .map_err(|error| refused(here, error))?;
    word.write_le(writer)?;
    let cond_slot = write_zero_slot(writer)?;
    let body_slot = write_zero_slot(writer)?;
    let init_slots = write_zero_slots(writer, initializers.len())?;
    let iter_slots = write_zero_slots(writer, iterators.len())?;
    if let Some(expr) = condition {
        write_child_expression(writer, cond_slot, expr)?;
    }
    write_child_statement(writer, body_slot, body)?;
    for (slot, init) in init_slots.into_iter().zip(initializers) {
        write_child_statement(writer, slot, init)?;
    }
    for (slot, iter) in iter_slots.into_iter().zip(iterators) {
        write_child_statement(writer, slot, iter)?;
    }
    Ok(())
}

fn write_expr_and_body<W: Write + Seek>(
    writer: &mut W,
    here: u64,
    kind: u32,
    attribute: Attribute,
    expr: &Expression,
    body: &Statement,
) -> BinResult<()> {
    let word = attr_header(kind, attribute, bits("reserved", 0, 16))
        .map_err(|error| refused(here, error))?;
    word.write_le(writer)?;
    let expr_slot = write_zero_slot(writer)?;
    let body_slot = write_zero_slot(writer)?;
    write_child_expression(writer, expr_slot, expr)?;
    write_child_statement(writer, body_slot, body)
}

fn write_zero_slot<W: Write + Seek>(writer: &mut W) -> BinResult<u64> {
    let slot = position(writer)?;
    0u32.write_le(writer)?;
    Ok(slot)
}

fn write_zero_slots<W: Write + Seek>(writer: &mut W, count: usize) -> BinResult<Vec<u64>> {
    let mut slots = Vec::with_capacity(count);
    for _ in 0..count {
        slots.push(write_zero_slot(writer)?);
    }
    Ok(slots)
}

fn patch_slot<W: Write + Seek>(writer: &mut W, slot: u64, target: u64) -> BinResult<()> {
    let end = position(writer)?;
    let target = u32::try_from(target).map_err(|_| refused(slot, FAR))?;
    seek(writer, slot)?;
    target.write_le(writer)?;
    seek(writer, end)
}

fn write_child_statement<W: Write + Seek>(
    writer: &mut W,
    slot: u64,
    child: &Statement,
) -> BinResult<()> {
    if matches!(child, Statement::Empty) {
        return Ok(());
    }
    let at = position(writer)?;
    write_statement(writer, child)?;
    patch_slot(writer, slot, at)
}

fn write_child_expression<W: Write + Seek>(
    writer: &mut W,
    slot: u64,
    expr: &Expression,
) -> BinResult<()> {
    let at = position(writer)?;
    write_expression(writer, expr)?;
    patch_slot(writer, slot, at)
}

fn write_expression<W: Write + Seek>(writer: &mut W, expr: &Expression) -> BinResult<()> {
    let here = position(writer)?;
    let count: u32 = count_at(writer, expr.sequences.len(), "ST_EXPRESSION sequence_num")?;
    let word = pack_bits(&[
        bits("a statement's type", 3, 4),
        bits("ST_EXPRESSION sequence_num", count, 28),
    ])
    .map_err(|error| refused(here, error))?;
    word.write_le(writer)?;
    for seq in &expr.sequences {
        let seq_at = position(writer)?;
        let raw = pack_sequence(*seq).map_err(|error| refused(seq_at, error))?;
        raw.write_le(writer)?;
    }
    Ok(())
}

fn push_value_type(value: ValueType, fields: &mut Vec<Bits>) {
    fields.extend([
        bits("ValueType class", value.class.into(), 4),
        bits("ValueType data", value.data.into(), 4),
        bits("ValueType cols", value.cols.into(), 4),
        bits("ValueType rows", value.rows.into(), 4),
    ]);
}

/// Packs a [`Sequence`] into its 32-bit `nDraw::SQ_*` word, refusing out-of-range fields.
fn pack_sequence(seq: Sequence) -> Result<u32, Error> {
    let kind = sequence_kind(seq);
    let mut fields = vec![bits("SEQUENCE_TYPE", kind, 4)];
    match seq {
        Sequence::Variable { .. }
        | Sequence::Operator { .. }
        | Sequence::Subscript { .. }
        | Sequence::Immediate { .. }
        | Sequence::Function { .. }
        | Sequence::Method { .. }
        | Sequence::Intrinsic { .. } => push_call_or_value_sequence(seq, &mut fields),
        _ => push_cast_or_system_sequence(seq, &mut fields),
    }
    pack_bits(&fields)
}

fn push_call_or_value_sequence(seq: Sequence, fields: &mut Vec<Bits>) {
    match seq {
        Sequence::Variable { cbuffer, variable } => fields.extend([
            bits("SQ_VARIABLE cbuffer", cbuffer.into(), 16),
            bits("SQ_VARIABLE variable", variable.into(), 12),
        ]),
        Sequence::Operator {
            arguments,
            operator,
        } => fields.extend([
            bits("SQ_OPERATOR argument_num", arguments.into(), 12),
            bits("SQ_OPERATOR optype", operator.into(), 16),
        ]),
        Sequence::Subscript {
            count,
            components,
            cols,
            rows,
        } => {
            fields.push(bits("SQ_SUBSCRIPT ss_num", count.into(), 4));
            fields.extend(components.map(|c| bits("SQ_SUBSCRIPT component", c.into(), 4)));
            fields.push(bits("SQ_SUBSCRIPT col_num", cols.into(), 4));
            fields.push(bits("SQ_SUBSCRIPT row_num", rows.into(), 4));
        }
        Sequence::Immediate { value, offset } => {
            push_value_type(value, fields);
            fields.push(bits("SQ_IMMEDIATE offset", offset.into(), 12));
        }
        Sequence::Function {
            arguments,
            function,
        }
        | Sequence::Method {
            arguments,
            function,
        } => fields.extend([
            bits("SQ_FUNCTION argument_num", arguments.into(), 12),
            bits("SQ_FUNCTION function", function.into(), 16),
        ]),
        Sequence::Intrinsic {
            arguments,
            intrinsic,
        } => fields.extend([
            bits("SQ_INTRINSIC argument_num", arguments.into(), 12),
            bits("SQ_INTRINSIC intrinsic", intrinsic.into(), 16),
        ]),
        _ => {}
    }
}

fn push_cast_or_system_sequence(seq: Sequence, fields: &mut Vec<Bits>) {
    match seq {
        Sequence::Cast(value) => push_value_type(value, fields),
        Sequence::StructCast { class, hstruct } => fields.extend([
            bits("SQ_STRUCTCAST ctype", class.into(), 4),
            bits("SQ_STRUCTCAST hstruct", hstruct.into(), 16),
        ]),
        Sequence::Construct { arguments, value } => {
            fields.push(bits("SQ_CONSTRUCT argument_num", arguments.into(), 12));
            push_value_type(value, fields);
        }
        Sequence::Member { member, hstruct } => fields.extend([
            bits("SQ_MEMBER member", member.into(), 12),
            bits("SQ_MEMBER hstruct", hstruct.into(), 16),
        ]),
        Sequence::System {
            kind,
            object,
            texture,
        } => fields.extend([
            bits("SQ_SYSTEM sstype", kind.into(), 8),
            bits("SQ_SYSTEM hobject", object.into(), 10),
            bits("SQ_SYSTEM htexture", texture.into(), 10),
        ]),
        Sequence::DefaultArgument { function, argument } => fields.extend([
            bits("SQ_DEFAULTARG function", function.into(), 16),
            bits("SQ_DEFAULTARG arg_index", argument.into(), 12),
        ]),
        Sequence::ImmediateConstruct {
            arguments,
            array,
            value,
        } => {
            fields.push(bits(
                "SQ_IMMEDIATECONSTRUCT argument_num",
                arguments.into(),
                4,
            ));
            fields.push(bits("SQ_IMMEDIATECONSTRUCT array_num", array.into(), 8));
            push_value_type(value, fields);
        }
        _ => {}
    }
}

const fn sequence_kind(seq: Sequence) -> u32 {
    match seq {
        Sequence::Variable { .. } => 1,
        Sequence::Operator { .. } => 2,
        Sequence::Subscript { .. } => 3,
        Sequence::Immediate { .. } => 4,
        Sequence::Function { .. } => 5,
        Sequence::Method { .. } => 6,
        Sequence::Intrinsic { .. } => 7,
        Sequence::Cast(_) => 8,
        Sequence::StructCast { .. } => 9,
        Sequence::Construct { .. } => 10,
        Sequence::Member { .. } => 11,
        Sequence::System { .. } => 12,
        Sequence::DefaultArgument { .. } => 13,
        Sequence::ImmediateConstruct { .. } => 14,
    }
}
