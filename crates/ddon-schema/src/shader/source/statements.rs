//! Statement and control-flow lowering from the effect AST to HLSL.

use super::expression;
use super::switch;
use super::{Dialect, Names, attribute};
use crate::Error;
use crate::shader::{Attribute, Expression, Statement};
use std::fmt::Write as _;

pub(super) fn indent(text: &mut String, depth: usize) {
    for _ in 0..depth {
        text.push_str("    ");
    }
}

pub(super) fn expression_text(expression: &Expression, names: &Names<'_>) -> Result<String, Error> {
    expression::write(expression, names)
}

/// A statement's body: a block in braces at `depth`, any other statement indented one more.
fn write_body(
    text: &mut String,
    body: &Statement,
    names: &Names<'_>,
    depth: usize,
) -> Result<(), Error> {
    write_statement(
        text,
        body,
        names,
        depth + usize::from(!matches!(body, Statement::Block { .. })),
    )
}

/// One statement and what it holds, each line indented `depth` levels.
pub(super) fn write_statement(
    text: &mut String,
    statement: &Statement,
    names: &Names<'_>,
    depth: usize,
) -> Result<(), Error> {
    indent(text, depth);
    match statement {
        Statement::Block { statements, .. } => {
            text.push_str("{\n");
            for inner in statements {
                write_statement(text, inner, names, depth + 1)?;
            }
            indent(text, depth);
            text.push_str("}\n");
        }
        Statement::Declaration {
            variable,
            initializer,
        } => {
            let local = names
                .body
                .locals
                .get(usize::from(*variable))
                .ok_or_else(|| names.refused(format!("local {variable} is absent")))?;
            text.push_str(&names.effect.declaration(local));
            if let Some(initializer) = initializer {
                let _ = write!(
                    text,
                    " = {}",
                    expression::write_initializer(initializer, names)?
                );
            } else if names.dialect == Dialect::Direct3D9
                && local.ctype == 5
                && (local.type_info >> 20) <= 1
                && local.attr & (0x400 | 0x800 | 0x2) == 0
            {
                let _ = write!(text, " = ({})0", names.effect.variable_type(local));
            }
            text.push_str(";\n");
        }
        Statement::Expression(expression) => {
            let _ = writeln!(text, "{};", expression_text(expression, names)?);
        }
        Statement::Case(Some(value)) => {
            let _ = writeln!(text, "case {value}:");
        }
        Statement::Case(None) => text.push_str("default:\n"),
        Statement::Break => text.push_str("break;\n"),
        Statement::Continue => text.push_str("continue;\n"),
        Statement::Discard => text.push_str("discard;\n"),
        Statement::Return(None) => text.push_str("return;\n"),
        Statement::Return(Some(value)) => {
            let _ = writeln!(text, "return {};", expression::write_return(value, names)?);
        }
        Statement::Empty => text.push_str(";\n"),
        control => write_control(text, control, names, depth)?,
    }
    Ok(())
}

/// A statement that holds others: `if`, `while`, `do`, `for` and `switch`, its first line
/// already indented; any other statement writes nothing here.
fn write_control(
    text: &mut String,
    statement: &Statement,
    names: &Names<'_>,
    depth: usize,
) -> Result<(), Error> {
    match statement {
        Statement::If {
            attribute: attr,
            condition,
            then,
            otherwise,
        } => {
            let _ = writeln!(
                text,
                "{}if ({})",
                attribute(attr.kind, attr.count),
                expression_text(condition, names)?
            );
            write_body(text, then, names, depth)?;
            if let Some(otherwise) = otherwise {
                indent(text, depth);
                text.push_str("else\n");
                write_body(text, otherwise, names, depth)?;
            }
        }
        Statement::While {
            attribute: attr,
            condition,
            body,
        } => {
            let _ = writeln!(
                text,
                "{}while ({})",
                attribute(attr.kind, attr.count),
                expression_text(condition, names)?
            );
            write_body(text, body, names, depth)?;
        }
        Statement::Do {
            attribute: attr,
            condition,
            body,
        } => {
            let _ = writeln!(text, "{}do", attribute(attr.kind, attr.count));
            write_body(text, body, names, depth)?;
            indent(text, depth);
            let _ = writeln!(text, "while ({});", expression_text(condition, names)?);
        }
        Statement::For {
            attribute: attr,
            initializers,
            condition,
            iterators,
            body,
        } => {
            let initializers = clauses(initializers, names)?;
            let iterators = clauses(iterators, names)?;
            let condition = condition
                .as_ref()
                .map(|condition| expression_text(condition, names))
                .transpose()?
                .unwrap_or_default();
            let _ = writeln!(
                text,
                "{}for ({initializers}; {condition}; {iterators})",
                attribute(attr.kind, attr.count)
            );
            write_body(text, body, names, depth)?;
        }
        Statement::Switch {
            attribute: attr,
            selector,
            body,
        } => write_switch(text, *attr, selector, body, names, depth)?,
        _ => {}
    }
    Ok(())
}

fn write_switch(
    text: &mut String,
    attr: Attribute,
    selector: &Expression,
    body: &Statement,
    names: &Names<'_>,
    depth: usize,
) -> Result<(), Error> {
    if names.dialect == Dialect::Direct3D9
        && let Some(branches) = switch::lower_switch(body)
    {
        return switch::write_lowered_switch(text, selector, &branches, names, depth);
    }
    let _ = writeln!(
        text,
        "{}switch ({})",
        attribute(attr.kind, attr.count),
        expression_text(selector, names)?
    );
    write_body(text, body, names, depth)
}

/// A `for`'s initializers or iterators, joined by commas, each without its `;`.
fn clauses(statements: &[Statement], names: &Names<'_>) -> Result<String, Error> {
    let mut parts = Vec::new();
    for statement in statements {
        let mut text = String::new();
        write_statement(&mut text, statement, names, 0)?;
        parts.push(text.trim_end().trim_end_matches(';').to_owned());
    }
    Ok(parts.join(", "))
}
