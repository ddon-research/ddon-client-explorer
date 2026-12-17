//! A program written as one Direct3D 9 HLSL file: a pass's stage function and every function
//! it calls, each function slot resolved through a request's states as `sShader2::addShaderCRC`
//! follows it (the slot's state `crc`, its index bits naming the function the slot is set to).
//!
//! The file is `c0`'s reserve, every structure reachable from the program's functions, the
//! globals of all the functions merged, then the functions with each callee before its caller
//! and the entry last. The globals are declared as one function's are ([`Global`]): the
//! constant buffers' before the textures', object by object in the order the program first
//! reads them, then by offset. With `c0` reserved and that order, the registers fxc gives are
//! the programs' (SHADER-TREE-2: 60 of 60 compiles whose constants have the programs' names).

use super::{
    Dialect, FunctionSource, Global, Role,
    bridge::{self, BridgeRequest},
    bridge_input::PackedVertexInputs,
    bridge_tex,
    direct3d9::{self, SemanticPool, SemanticRole, write_struct},
    text_of,
    wrapper::{self, EntryWrap},
};
use crate::Error;
use crate::shader::{
    CBUFFER, Effect, Expression, FUNCTION, FunctionBody, NOT_A_FUNCTION, Sequence, Statement,
    TECHNIQUE, Variable,
};
use crate::shader_package::key::States;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// The declaration that keeps `c0` free: every program of the PC client leaves it unused, and
/// fxc leaves an unread global out of the constant table.
pub const RESERVED_C0: &str = "float4 __reserved0 : register(c0);";

/// The bits of a state's `crc` that index the effect file's table.
const INDEX_BITS: u32 = 0xfff;

/// The deepest chain of calls a program follows.
const MAX_DEPTH: usize = 64;

/// The refusal of a call chain deeper than a program follows.
pub const CALL_CYCLE: Error = Error::Invalid {
    what: "a program's calls",
    why: "they chain deeper than 64 functions",
};

/// A program written as HLSL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramSource {
    /// The whole file.
    pub text: String,
    /// The functions written, by their index in the object table, each callee before its
    /// caller and the entry last.
    pub functions: Vec<usize>,
    /// The globals the program declares, in their order.
    pub globals: Vec<Global>,
    /// What the text names without resolving it.
    pub unresolved: Vec<String>,
}

/// The stage a pass's program runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Vertex,
    Pixel,
}

impl Stage {
    /// The short name, `vs` or `ps`.
    pub const fn short(self) -> &'static str {
        match self {
            Self::Vertex => "vs",
            Self::Pixel => "ps",
        }
    }

    /// The shader model 3 target, `vs_3_0` or `ps_3_0`.
    pub const fn target(self) -> &'static str {
        match self {
            Self::Vertex => "vs_3_0",
            Self::Pixel => "ps_3_0",
        }
    }
}

/// One stage of a technique's pass and the function it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassStage {
    /// The technique's index in the object table.
    pub technique: usize,
    /// The pass's place in the technique.
    pub pass: usize,
    pub stage: Stage,
    /// The entry function's index in the object table.
    pub entry: usize,
}

/// What writing programs reads once for all of them: every function's body, every
/// structure, and each pass entry's stage.
pub struct ProgramWriter<'e> {
    effect: &'e Effect,
    bodies: BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: BTreeMap<usize, Vec<Variable>>,
    entry_stages: BTreeMap<usize, Stage>,
}

impl Effect {
    /// The function a call to the function at `slot` runs under `states`: the function the
    /// slot's state `crc` names by its index bits, or the slot itself where those name no
    /// function.
    pub fn slot_function(&self, slot: usize, states: &States) -> Result<usize, Error> {
        let crc = states.crc(slot)?;
        let index = usize::try_from(crc & INDEX_BITS).unwrap_or(slot);
        Ok(match self.object(index) {
            Some(object) if object.kind == FUNCTION => index,
            _ => slot,
        })
    }

    /// Each technique's passes' vertex and pixel stages, in the table's order: the technique,
    /// the pass, the stage and its entry function, each handle's object found by its id.
    /// Refused where a technique's passes do not read or a handle names no object.
    pub fn pass_stages(&self) -> Result<Vec<PassStage>, Error> {
        let mut stages = Vec::new();
        for (technique, object) in self.objects.iter().enumerate() {
            let Some(object) = object.as_ref().filter(|object| object.kind == TECHNIQUE) else {
                continue;
            };
            for (pass, read) in object.passes()?.iter().enumerate() {
                for (stage, handle) in [
                    (Stage::Vertex, read.vs_handle),
                    (Stage::Pixel, read.ps_handle),
                ] {
                    if handle != 0 {
                        stages.push(PassStage {
                            technique,
                            pass,
                            stage,
                            entry: self.object_index_by_handle(handle)?,
                        });
                    }
                }
            }
        }
        Ok(stages)
    }

    /// The name of the object at `index`, `object<index>` where it has none.
    pub fn name_of(&self, index: usize) -> String {
        self.object(index)
            .and_then(|object| object.name.as_ref())
            .map_or_else(|| format!("object{index}"), text_of)
    }

    /// A writer of this effect's programs in Direct3D 9 HLSL.
    pub fn program_writer(&self) -> ProgramWriter<'_> {
        let mut entry_stages = BTreeMap::new();
        if let Ok(stages) = self.pass_stages() {
            for pass_stage in stages {
                entry_stages
                    .entry(pass_stage.entry)
                    .or_insert(pass_stage.stage);
            }
        }
        ProgramWriter {
            effect: self,
            bodies: self.function_bodies(),
            structs: self.structures(),
            entry_stages,
        }
    }
}

impl ProgramWriter<'_> {
    /// The program whose stage function is the object at `entry`, with each function slot
    /// resolved through `states`. Refused where a function it reaches does not write.
    pub fn program(&self, entry: usize, states: &States) -> Result<ProgramSource, Error> {
        self.program_with_stage(entry, None, states, None)
    }

    /// The program whose stage function is the object at `entry` in `stage`, with each
    /// function slot resolved through `states`. Refused where a function it reaches does not
    /// write.
    pub fn program_for_stage(
        &self,
        entry: usize,
        stage: Stage,
        states: &States,
    ) -> Result<ProgramSource, Error> {
        self.program_with_stage(entry, Some(stage), states, None)
    }

    /// The program whose stage function is the object at `entry` in `stage`, with each
    /// function slot resolved through `states` and optional Direct3D 9 shader-bridge
    /// transformations applied from `bridge`.
    pub fn program_for_request(
        &self,
        entry: usize,
        stage: Stage,
        states: &States,
        bridge: Option<&BridgeRequest<'_>>,
    ) -> Result<ProgramSource, Error> {
        self.program_with_stage(entry, Some(stage), states, bridge)
    }

    fn program_with_stage(
        &self,
        entry: usize,
        explicit_stage: Option<Stage>,
        states: &States,
        bridge: Option<&BridgeRequest<'_>>,
    ) -> Result<ProgramSource, Error> {
        let stage = explicit_stage.or_else(|| self.entry_stages.get(&entry).copied());
        let (in_role, out_role, other_role) = stage_semantic_roles(stage);
        let is_bridge = bridge.is_some() && matches!(stage, Some(Stage::Vertex | Stage::Pixel));
        let has_packed_vs_inputs = self.has_packed_vs_inputs(stage, bridge);
        let wrap = self.detect_wrap(entry, stage, is_bridge);
        let mut in_pool = SemanticPool::new(in_role);
        let mut out_pool = SemanticPool::new(out_role);
        let entry_struct_sources = self.render_entry_structs(
            entry,
            &mut in_pool,
            &mut out_pool,
            wrap,
            stage,
            is_bridge,
            has_packed_vs_inputs,
        );
        let decode_modes = RefCell::new(BTreeSet::new());
        let mut order = Vec::new();
        let mut events = BTreeMap::new();
        self.visit(
            entry,
            states,
            &mut BTreeSet::new(),
            &mut order,
            &mut events,
            0,
            stage,
            &mut in_pool,
            &mut out_pool,
            wrap,
            is_bridge,
            is_bridge.then_some(&decode_modes),
        )?;
        let (mut globals, mut bodies, unresolved) = if is_bridge {
            let globals = direct3d9::collect_preorder_globals(entry, &events);
            let (_, bodies, unresolved) = collect_order_body(&order);
            (globals, bodies, unresolved)
        } else {
            collect_order_body(&order)
        };
        self.emit_program_wrappers(
            entry,
            stage,
            states,
            bridge,
            wrap,
            &order,
            &mut in_pool,
            &mut globals,
            &mut bodies,
        )?;
        let globals = if is_bridge {
            direct3d9::in_program_declaration_order(globals, self.effect)
        } else {
            direct3d9::in_declaration_order(globals)
        };
        let structures = self.reachable_structures(&order, &entry_struct_sources, other_role);
        let text = assemble_program_text(&structures, &globals, &decode_modes.borrow(), &bodies);
        Ok(ProgramSource {
            text,
            functions: order.iter().map(|(index, _)| *index).collect(),
            globals,
            unresolved,
        })
    }

    fn has_packed_vs_inputs(
        &self,
        stage: Option<Stage>,
        bridge: Option<&BridgeRequest<'_>>,
    ) -> bool {
        stage == Some(Stage::Vertex)
            && bridge
                .is_some_and(|b| PackedVertexInputs::build(self.effect, b.head.layouts).is_some())
    }

    fn detect_wrap(&self, entry: usize, stage: Option<Stage>, is_bridge: bool) -> EntryWrap {
        if is_bridge {
            return EntryWrap::None;
        }
        match self.bodies.get(&entry) {
            Some(Ok(body)) => EntryWrap::detect(stage, body, &self.structs),
            _ => EntryWrap::None,
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "dispatches bridge or legacy entry wrapper emission"
    )]
    fn emit_program_wrappers(
        &self,
        entry: usize,
        stage: Option<Stage>,
        states: &States,
        bridge: Option<&BridgeRequest<'_>>,
        wrap: EntryWrap,
        order: &[(usize, FunctionSource)],
        in_pool: &mut SemanticPool,
        globals: &mut Vec<Global>,
        bodies: &mut String,
    ) -> Result<(), Error> {
        let Some(Ok(body)) = self.bodies.get(&entry) else {
            return Ok(());
        };
        if let Some(b) = bridge
            && matches!(stage, Some(Stage::Vertex | Stage::Pixel))
        {
            bridge::emit_bridge_entry(
                bodies,
                self.effect,
                entry,
                stage,
                body,
                &self.bodies,
                &self.structs,
                globals,
                states,
                b,
            )?;
        } else if wrap.is_wrapped() {
            wrapper::emit_entry_wrapper(
                bodies,
                self.effect,
                entry,
                body,
                &self.bodies,
                &self.structs,
                order,
                in_pool,
                wrap,
            )?;
        }
        Ok(())
    }
}

fn collect_order_body(order: &[(usize, FunctionSource)]) -> (Vec<Global>, String, Vec<String>) {
    let mut globals = Vec::new();
    let mut seen_globals = BTreeSet::new();
    let mut bodies = String::new();
    let mut unresolved = Vec::new();
    for (_, source) in order {
        for global in &source.globals {
            let key = (
                global.owner,
                global.object,
                global.offset,
                &global.declaration,
            );
            if seen_globals.insert(key) {
                globals.push(global.clone());
            }
        }
        bodies.push_str(&source.text);
        bodies.push('\n');
        unresolved.extend(source.unresolved.iter().cloned());
    }
    (globals, bodies, unresolved)
}

impl ProgramWriter<'_> {
    /// Pre-renders structures directly used as `entry` input or output parameters so they
    /// share semantic pools with bare entry parameters without colliding.
    #[expect(
        clippy::too_many_arguments,
        reason = "pre-renders entry input/output structs under bridge and legacy wrap modes"
    )]
    fn render_entry_structs(
        &self,
        entry: usize,
        in_pool: &mut SemanticPool,
        out_pool: &mut SemanticPool,
        wrap: EntryWrap,
        stage: Option<Stage>,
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
                let text = if is_bridge && (stage == Some(Stage::Pixel) || has_packed_vs_inputs) {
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
                let text = if is_bridge && stage == Some(Stage::Vertex) {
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
    fn reachable_structures(
        &self,
        order: &[(usize, FunctionSource)],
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

    /// Writes `index` after the functions it calls, each function slot resolved through
    /// `states` ([`FunctionSource::callees`]).
    #[expect(
        clippy::too_many_arguments,
        reason = "recursive visit carries stage, bridge flags, global events, and entry semantic pools"
    )]
    fn visit(
        &self,
        index: usize,
        states: &States,
        seen: &mut BTreeSet<usize>,
        order: &mut Vec<(usize, FunctionSource)>,
        events: &mut BTreeMap<usize, Vec<super::GlobalEvent>>,
        depth: usize,
        stage: Option<Stage>,
        in_pool: &mut SemanticPool,
        out_pool: &mut SemanticPool,
        wrap: EntryWrap,
        is_bridge: bool,
        decode_modes: Option<&RefCell<BTreeSet<u8>>>,
    ) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(CALL_CYCLE);
        }
        if !seen.insert(index) {
            return Ok(());
        }
        let body = match self.bodies.get(&index) {
            Some(Ok(body)) => body,
            Some(Err(error)) => return Err(error.clone()),
            None => return Err(NOT_A_FUNCTION),
        };
        let (source, fn_events) = if depth == 0 && !wrap.is_wrapped() && !is_bridge {
            self.effect.function_source_events(
                index,
                body,
                &self.structs,
                Dialect::Direct3D9,
                Some(states),
                Role::Entry,
                stage,
                Some(in_pool),
                Some(out_pool),
                is_bridge,
                decode_modes,
            )?
        } else if depth == 0 {
            let (inner, fn_events) = self.effect.function_source_events(
                index,
                body,
                &self.structs,
                Dialect::Direct3D9,
                Some(states),
                Role::Impl,
                stage,
                None,
                None,
                is_bridge,
                decode_modes,
            )?;
            (
                wrapper::into_impl(inner, &self.effect.name_of(index)),
                fn_events,
            )
        } else {
            self.effect.function_source_events(
                index,
                body,
                &self.structs,
                Dialect::Direct3D9,
                Some(states),
                Role::Function,
                None,
                None,
                None,
                is_bridge,
                decode_modes,
            )?
        };
        events.insert(index, fn_events);
        for callee in &source.callees {
            self.visit(
                *callee,
                states,
                seen,
                order,
                events,
                depth + 1,
                stage,
                in_pool,
                out_pool,
                wrap,
                is_bridge,
                decode_modes,
            )?;
        }
        order.push((index, source));
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Visiting,
    Emitted,
}

/// The structure object index of `variable` when `variable` holds a structure (`ctype == 5`).
fn struct_index(variable: &Variable) -> Option<usize> {
    if variable.ctype == 5 {
        usize::try_from(variable.type_info & INDEX_BITS).ok()
    } else {
        None
    }
}

const fn stage_semantic_roles(stage: Option<Stage>) -> (SemanticRole, SemanticRole, SemanticRole) {
    match stage {
        Some(Stage::Vertex) => (
            SemanticRole::VertexInput,
            SemanticRole::VertexOutput,
            SemanticRole::General,
        ),
        Some(Stage::Pixel) => (
            SemanticRole::PixelInput,
            SemanticRole::PixelOutput,
            SemanticRole::PixelInput,
        ),
        None => (
            SemanticRole::General,
            SemanticRole::General,
            SemanticRole::General,
        ),
    }
}

fn assemble_program_text(
    structures: &str,
    globals: &[Global],
    decode_modes: &BTreeSet<u8>,
    bodies: &str,
) -> String {
    let mut helpers = String::new();
    bridge_tex::emit_decode_helpers(&mut helpers, decode_modes);
    let mut text = format!("{RESERVED_C0}\n{structures}");
    for global in globals {
        let _ = writeln!(text, "{}", global.declaration);
    }
    text.push('\n');
    if !helpers.is_empty() {
        text.push_str(&helpers);
        text.push('\n');
    }
    text.push_str(bodies);
    text
}
