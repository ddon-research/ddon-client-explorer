//! A program written as one Direct3D 9 HLSL file: a pass's stage function and every function
//! it calls, each function slot resolved through a request's states as `sShader2::addShaderCRC`
//! follows it (the slot's state `crc`, its index bits naming the function the slot is set to).
//!
//! The file is `c0`'s reserve, every structure, the globals of all the functions merged, then
//! the functions with each callee before its caller and the entry last. The globals are
//! declared as one function's are ([`Global`]): the constant buffers' before the textures',
//! object by object in the order the program first reads them, then by offset. With `c0`
//! reserved and that order, the registers fxc gives are the programs' (SHADER-TREE-2: 60 of
//! 60 compiles whose constants have the programs' names).

use super::{Dialect, FunctionSource, Global, Role, direct3d9, text_of};
use crate::Error;
use crate::shader::{Effect, FUNCTION, FunctionBody, NOT_A_FUNCTION, TECHNIQUE, Variable};
use crate::shader_package::key::States;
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

/// What writing programs reads once for all of them: every function's body and every
/// structure.
pub struct ProgramWriter<'e> {
    effect: &'e Effect,
    bodies: BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: BTreeMap<usize, Vec<Variable>>,
    structures: String,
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
        let mut structures = String::new();
        for structure in self.struct_sources(Dialect::Direct3D9).values() {
            structures.push_str(structure);
        }
        ProgramWriter {
            effect: self,
            bodies: self.function_bodies(),
            structs: self.structures(),
            structures,
        }
    }
}

impl ProgramWriter<'_> {
    /// The program whose stage function is the object at `entry`, with each function slot
    /// resolved through `states`. Refused where a function it reaches does not write.
    pub fn program(&self, entry: usize, states: &States) -> Result<ProgramSource, Error> {
        let mut order = Vec::new();
        self.visit(entry, states, &mut BTreeSet::new(), &mut order, 0)?;
        let mut globals = Vec::new();
        let mut bodies = String::new();
        let mut unresolved = Vec::new();
        for (_, source) in &order {
            for global in &source.globals {
                if !globals.contains(global) {
                    globals.push(global.clone());
                }
            }
            bodies.push_str(&source.text);
            bodies.push('\n');
            unresolved.extend(source.unresolved.iter().cloned());
        }
        let globals = direct3d9::in_declaration_order(globals);
        let mut text = format!("{RESERVED_C0}\n{}", self.structures);
        for global in &globals {
            let _ = writeln!(text, "{}", global.declaration);
        }
        text.push('\n');
        text.push_str(&bodies);
        Ok(ProgramSource {
            text,
            functions: order.iter().map(|(index, _)| *index).collect(),
            globals,
            unresolved,
        })
    }

    /// Writes `index` after the functions it calls, each function slot resolved through
    /// `states` ([`FunctionSource::callees`]).
    fn visit(
        &self,
        index: usize,
        states: &States,
        seen: &mut BTreeSet<usize>,
        order: &mut Vec<(usize, FunctionSource)>,
        depth: usize,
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
        let source = self.effect.function_source_with(
            index,
            body,
            &self.structs,
            Dialect::Direct3D9,
            Some(states),
            if depth == 0 {
                Role::Entry
            } else {
                Role::Function
            },
        )?;
        for callee in &source.callees {
            self.visit(*callee, states, seen, order, depth + 1)?;
        }
        order.push((index, source));
        Ok(())
    }
}
