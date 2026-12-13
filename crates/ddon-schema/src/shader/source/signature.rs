//! A function's signature in HLSL: each argument's semantic and default, as the function's
//! role in a program has them.

use super::{
    Dialect, Names, Stage,
    direct3d9::{SemanticPool, semantic_with_pool},
    literal, semantic, text_of, value_type_name,
};
use crate::Error;
use crate::shader::{ValueType, Variable};
use std::collections::BTreeMap;

/// Where a function is written: as a program's entry, whose arguments are the stage's
/// inputs, or as any other function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Entry,
    Impl,
    Function,
}

/// An argument's semantic: [`semantic`]'s, except that a Direct3D 9 entry's `bool` input
/// that names none is the face register, `VFACE`, and entry arguments lower through `pool`
/// when provided.
pub(super) fn argument_semantic(
    argument: &Variable,
    dialect: Dialect,
    role: Role,
    stage: Option<Stage>,
    pool: Option<&mut SemanticPool>,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> String {
    // `nDraw::CLASS_TYPE` scalar and `nDraw::DATA_TYPE` bool; `VARIABLE_ATTRIBUTE`'s `out`
    // and `inout`.
    let bool_input = argument.ctype == 2
        && argument.type_info & 0xf == 3
        && argument.attr & (0x400 | 0x800) == 0;
    // inferred: a pixel entry's bool input without a semantic is the face the pixel is on,
    // the only bool input shader model 3 has.
    if role == Role::Entry
        && dialect == Dialect::Direct3D9
        && stage != Some(Stage::Vertex)
        && argument.sname.is_none()
        && bool_input
    {
        return " : VFACE".to_owned();
    }
    match (dialect, role, pool) {
        (Dialect::Direct3D9, Role::Entry, Some(pool)) => {
            semantic_with_pool(argument, pool, structs)
        }
        (_, Role::Impl, _) => String::new(),
        _ => semantic(argument, dialect),
    }
}

/// An argument's default as HLSL writes it after its declaration, ` = <value>`, from the
/// argument's `pinitvalues`; empty where it has none. A caller may then leave the argument
/// out. HLSL writes a default only for a scalar, a vector or a matrix: a structure's or an
/// array's is left out, and a call that leaves such an argument out does not compile.
/// Refused for a default with fewer words than its type holds.
pub(super) fn default_value(argument: &Variable, names: &Names<'_>) -> Result<String, Error> {
    let Some(words) = &argument.initial_values else {
        return Ok(String::new());
    };
    let info = argument.type_info;
    let nibble = |from: u32| u8::try_from((info >> from) & 0xf).unwrap_or_default();
    let value = ValueType {
        class: argument.ctype,
        data: nibble(0),
        cols: nibble(4),
        rows: nibble(8),
    };
    let count = usize::from(value.cols.max(1)) * usize::from(value.rows.max(1));
    let refused = || {
        names.refused(format!(
            "the default of argument {} does not write",
            argument.name.as_ref().map_or_else(String::new, text_of)
        ))
    };
    if !matches!(value.class, 2..=4) || info >> 20 > 1 {
        return Ok(String::new());
    }
    let literals: Vec<String> = words
        .get(..count)
        .ok_or_else(refused)?
        .iter()
        .map(|word| literal(value.data, *word))
        .collect();
    Ok(match literals.as_slice() {
        [one] if value.class == 2 => format!(" = {one}"),
        _ => format!(" = {}({})", value_type_name(value), literals.join(", ")),
    })
}
