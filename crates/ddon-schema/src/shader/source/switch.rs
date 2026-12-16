//! Direct3D 9 lowering of `switch` statements to `if` / `else if` / `else` chains.

use super::{Names, statements::expression_text, write_statement};
use crate::Error;
use crate::shader::{Expression, Statement};
use std::fmt::Write as _;

/// One branch of a lowered `switch` statement.
pub(super) enum SwitchBranch<'s> {
    Cases {
        values: Vec<i32>,
        body: Vec<&'s Statement>,
    },
    Default {
        body: Vec<&'s Statement>,
    },
}

/// Decomposes a `Statement::Switch` body into sequential `if` / `else if` / `else` branches
/// when every case ends with a top-level `break` (or falls straight through an empty label) and
/// no nested `break` targets the `switch`.
pub(super) fn lower_switch(body: &Statement) -> Option<Vec<SwitchBranch<'_>>> {
    let Statement::Block { statements, .. } = body else {
        return None;
    };
    let mut branches = Vec::new();
    let mut index = 0;
    while index < statements.len() {
        let mut labels = Vec::new();
        while let Some(Statement::Case(label)) = statements.get(index) {
            labels.push(*label);
            index += 1;
        }
        if labels.is_empty() {
            return None;
        }
        let start = index;
        while index < statements.len() && !matches!(statements[index], Statement::Case(_)) {
            index += 1;
        }
        let mut slice: Vec<&Statement> = statements[start..index].iter().collect();
        let ended_with_break = matches!(slice.last(), Some(Statement::Break));
        if ended_with_break {
            slice.pop();
        } else if index < statements.len() {
            return None;
        }
        if slice.iter().any(|stmt| contains_switch_break(stmt)) {
            return None;
        }
        if labels.iter().any(Option::is_none) {
            if !labels.iter().all(Option::is_none) {
                return None;
            }
            branches.push(SwitchBranch::Default { body: slice });
        } else {
            let values = labels.into_iter().flatten().collect();
            branches.push(SwitchBranch::Cases {
                values,
                body: slice,
            });
        }
    }
    Some(branches)
}

fn contains_switch_break(statement: &Statement) -> bool {
    match statement {
        Statement::Break => true,
        Statement::Block { statements, .. } => statements.iter().any(contains_switch_break),
        Statement::If {
            then, otherwise, ..
        } => contains_switch_break(then) || otherwise.as_deref().is_some_and(contains_switch_break),
        Statement::While { .. }
        | Statement::For { .. }
        | Statement::Do { .. }
        | Statement::Switch { .. }
        | Statement::Declaration { .. }
        | Statement::Expression(_)
        | Statement::Case(_)
        | Statement::Return(_)
        | Statement::Continue
        | Statement::Discard
        | Statement::Empty => false,
    }
}

/// Writes a lowered `switch` as a scoped `{ int __sw = (int)(selector); if ... else if ... }`
/// chain.
pub(super) fn write_lowered_switch(
    text: &mut String,
    selector: &Expression,
    branches: &[SwitchBranch<'_>],
    names: &Names<'_>,
    depth: usize,
) -> Result<(), Error> {
    let indent = |text: &mut String, d: usize| {
        for _ in 0..d {
            text.push_str("    ");
        }
    };
    let selector_text = expression_text(selector, names)?;
    text.push_str("{\n");
    indent(text, depth + 1);
    let _ = writeln!(text, "int __sw = (int)({selector_text});");
    let mut first = true;
    let mut default_body: Option<&[&Statement]> = None;
    for branch in branches {
        match branch {
            SwitchBranch::Cases { values, body } => {
                let cond = values
                    .iter()
                    .map(|value| format!("__sw == {value}"))
                    .collect::<Vec<_>>()
                    .join(" || ");
                indent(text, depth + 1);
                if first {
                    let _ = writeln!(text, "if ({cond})");
                    first = false;
                } else {
                    let _ = writeln!(text, "else if ({cond})");
                }
                indent(text, depth + 1);
                text.push_str("{\n");
                for stmt in body {
                    write_statement(text, stmt, names, depth + 2)?;
                }
                indent(text, depth + 1);
                text.push_str("}\n");
            }
            SwitchBranch::Default { body } => {
                default_body = Some(body);
            }
        }
    }
    if let Some(body) = default_body
        && !body.is_empty()
    {
        if first {
            for stmt in body {
                write_statement(text, stmt, names, depth + 1)?;
            }
        } else {
            indent(text, depth + 1);
            text.push_str("else\n");
            indent(text, depth + 1);
            text.push_str("{\n");
            for stmt in body {
                write_statement(text, stmt, names, depth + 2)?;
            }
            indent(text, depth + 1);
            text.push_str("}\n");
        }
    }
    indent(text, depth);
    text.push_str("}\n");
    Ok(())
}
