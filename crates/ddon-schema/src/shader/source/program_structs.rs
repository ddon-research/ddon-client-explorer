//! Reachable structure collection and Direct3D 9 structure emission for [`ProgramWriter`].

use super::Dialect;
use super::direct3d9::{SemanticPool, SemanticRole, write_struct};
use super::program::{INDEX_BITS, ProgramWriter};
use super::wrapper::{self, EntryWrap};
use crate::shader::{CBUFFER, Expression, Sequence, Statement, Variable};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Visiting,
    Emitted,
}

impl ProgramWriter<'_> {
    /// Pre-renders structures directly used as `entry` input or output parameters so they
    /// share semantic pools with bare entry parameters without colliding.
    #[expect(
        clippy::too_many_arguments,
        reason = "pre-renders entry input/output structs under bridge and legacy wrap modes"
    )]
    pub(super) fn render_entry_structs(
        &self,
        entry: usize,
        in_pool: &mut SemanticPool,
        out_pool: &mut SemanticPool,
        wrap: EntryWrap,
        stage: Option<super::Stage>,
        is_bridge: bool,
        has_packed_vs_inputs: bool,
    ) -> BTreeMap<usize, String> {
        let mut rendered = BTreeMap::new();
        let Some(Ok(body)) = self.bodies.get(&entry) else {
            return rendered;
        };
        let mut out_slots = Vec::new();
        if let Some(slot) = struct_index(&body.ret) {
            out_slots.push(slot);
        }
        let mut in_slots = Vec::new();
        for argument in body.locals.iter().take(usize::from(body.arguments)) {
            let Some(slot) = struct_index(argument) else {
                continue;
            };
            let is_out = argument.attr & 0x400 != 0 && argument.attr & 0x800 == 0;
            if is_out {
                out_slots.push(slot);
            } else {
                in_slots.push(slot);
            }
        }
        for slot in in_slots {
            if (out_slots.contains(&slot) && !wrap.wraps_vertex_output() && !is_bridge)
                || rendered.contains_key(&slot)
            {
                continue;
            }
            if let Some(members) = self.structs.get(&slot) {
                let text =
                    if is_bridge && (stage == Some(super::Stage::Pixel) || has_packed_vs_inputs) {
                        write_struct(
                            self.effect,
                            slot,
                            members,
                            Dialect::Tree,
                            None,
                            &self.structs,
                        )
                    } else {
                        wrapper::render_entry_in_struct(
                            self.effect,
                            slot,
                            members,
                            in_pool,
                            wrap,
                            &self.structs,
                        )
                    };
                rendered.insert(slot, text);
            }
        }
        for slot in out_slots {
            if rendered.contains_key(&slot) {
                continue;
            }
            if let Some(members) = self.structs.get(&slot) {
                let text = if is_bridge && stage == Some(super::Stage::Vertex) {
                    write_struct(
                        self.effect,
                        slot,
                        members,
                        Dialect::Tree,
                        None,
                        &self.structs,
                    )
                } else {
                    wrapper::render_entry_out_struct(
                        self.effect,
                        slot,
                        members,
                        out_pool,
                        wrap,
                        &self.structs,
                    )
                };
                rendered.insert(slot, text);
            }
        }
        rendered
    }

    /// Direct3D 9 declarations of every structure reachable from `order`'s functions and
    /// nested member types, each dependency emitted before the structure that embeds it.
    pub(super) fn reachable_structures(
        &self,
        order: &[(usize, super::FunctionSource)],
        entry_struct_sources: &BTreeMap<usize, String>,
        other_role: SemanticRole,
    ) -> String {
        let mut roots = BTreeSet::new();
        for (index, _) in order {
            let Some(Ok(body)) = self.bodies.get(index) else {
                continue;
            };
            if let Some(slot) = struct_index(&body.ret) {
                roots.insert(slot);
            }
            for local in &body.locals {
                if let Some(slot) = struct_index(local) {
                    roots.insert(slot);
                }
            }
            if let Some(statement) = &body.statement {
                self.collect_statement_structs(statement, &mut roots);
            }
        }
        let mut out = String::new();
        let mut state = BTreeMap::new();
        for slot in roots {
            self.emit_struct_closure(slot, &mut state, &mut out, entry_struct_sources, other_role);
        }
        out
    }

    fn collect_statement_structs(&self, statement: &Statement, roots: &mut BTreeSet<usize>) {
        let mut stack = vec![statement];
        while let Some(stmt) = stack.pop() {
            match stmt {
                Statement::Block { statements, .. } => {
                    stack.extend(statements.iter());
                }
                Statement::Declaration {
                    initializer: Some(expr),
                    ..
                }
                | Statement::Expression(expr)
                | Statement::Return(Some(expr)) => {
                    self.collect_expression_structs(expr, roots);
                }
                Statement::If {
                    condition,
                    then,
                    otherwise,
                    ..
                } => {
                    self.collect_expression_structs(condition, roots);
                    stack.push(then);
                    if let Some(other) = otherwise {
                        stack.push(other);
                    }
                }
                Statement::While {
                    condition, body, ..
                }
                | Statement::Do {
                    condition, body, ..
                }
                | Statement::Switch {
                    selector: condition,
                    body,
                    ..
                } => {
                    self.collect_expression_structs(condition, roots);
                    stack.push(body);
                }
                Statement::For {
                    initializers,
                    condition,
                    iterators,
                    body,
                    ..
                } => {
                    if let Some(expr) = condition {
                        self.collect_expression_structs(expr, roots);
                    }
                    stack.extend(initializers.iter());
                    stack.extend(iterators.iter());
                    stack.push(body);
                }
                Statement::Declaration {
                    initializer: None, ..
                }
                | Statement::Case(_)
                | Statement::Break
                | Statement::Continue
                | Statement::Discard
                | Statement::Return(None)
                | Statement::Empty => {}
            }
        }
    }

    fn collect_expression_structs(&self, expression: &Expression, roots: &mut BTreeSet<usize>) {
        for sequence in &expression.sequences {
            match *sequence {
                Sequence::Variable { cbuffer, variable } if cbuffer != 0 => {
                    let Some(object) = self.effect.object(usize::from(cbuffer)) else {
                        continue;
                    };
                    if object.kind != CBUFFER {
                        continue;
                    }
                    let Some(buffer) = object.constant_buffer() else {
                        continue;
                    };
                    if let Some(member) = buffer.variables.get(usize::from(variable))
                        && let Some(slot) = struct_index(member)
                    {
                        roots.insert(slot);
                    }
                }
                Sequence::StructCast { hstruct, .. } | Sequence::Member { hstruct, .. } => {
                    roots.insert(usize::from(hstruct));
                }
                Sequence::ImmediateConstruct { value, .. } if value.class == 5 => {
                    let slot = usize::from(value.data)
                        | (usize::from(value.cols) << 4)
                        | (usize::from(value.rows) << 8);
                    roots.insert(slot);
                }
                _ => {}
            }
        }
    }

    fn emit_struct_closure(
        &self,
        slot: usize,
        state: &mut BTreeMap<usize, VisitState>,
        out: &mut String,
        entry_struct_sources: &BTreeMap<usize, String>,
        other_role: SemanticRole,
    ) {
        if state.contains_key(&slot) {
            return;
        }
        let Some(members) = self.structs.get(&slot) else {
            return;
        };
        state.insert(slot, VisitState::Visiting);
        for member in members {
            if let Some(dep) = struct_index(member) {
                self.emit_struct_closure(dep, state, out, entry_struct_sources, other_role);
            }
        }
        state.insert(slot, VisitState::Emitted);
        if let Some(source) = entry_struct_sources.get(&slot) {
            out.push_str(source);
        } else {
            let mut pool = SemanticPool::new(other_role);
            out.push_str(&write_struct(
                self.effect,
                slot,
                members,
                Dialect::Direct3D9,
                Some(&mut pool),
                &self.structs,
            ));
        }
    }
}

/// The structure object index of `variable` when `variable` holds a structure (`ctype == 5`).
fn struct_index(variable: &Variable) -> Option<usize> {
    if variable.ctype == 5 {
        usize::try_from(variable.type_info & INDEX_BITS).ok()
    } else {
        None
    }
}
