//! A function of the effect file written as HLSL from its statements: its signature from its
//! return value and arguments, its locals' declarations, and its expressions with the names
//! the effect gives the variables, functions and structures they use.
//!
//! The writer prints what the tree holds and names what it cannot resolve: a sequence that
//! reads a texture's system value or a default argument is written as an identifier that says
//! so ([`FunctionSource::unresolved`]), so the text shows where the tree stops.

pub(crate) mod direct3d9;
mod expression;
mod program;
mod signature;
mod switch;
mod vertex_wrap;
mod wrapper;

use super::{CBUFFER, Effect, Expression, FUNCTION, FunctionBody, Statement, ValueType, Variable};
use crate::shader_package::key::States;
use crate::{Error, Text};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub use direct3d9::{Global, Owner};
use direct3d9::{SemanticPool, SemanticRole, semantic_with_pool, write_struct};
pub use expression::intrinsic_name;
pub use program::{CALL_CYCLE, PassStage, ProgramSource, ProgramWriter, RESERVED_C0, Stage};
use signature::{Role, argument_semantic, default_value};

/// The HLSL a function is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// The tree as it reads: constant buffers' variables by their names, a texture sampled
    /// through its methods (`tBaseMap.Sample(SSPoint, uv)`).
    Tree,
    /// Shader model 3 for Direct3D 9: a packed variable (`VARIABLE_ATTRIBUTE` 0x8000) read
    /// from its buffer's `<buffer>__packed<register>` vector, a texture sampled through the
    /// sampler `<sampler>__<texture>` with the `tex*` intrinsics, and each global the
    /// function reads declared in [`FunctionSource::globals`].
    Direct3D9,
}

/// A function written as HLSL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionSource {
    /// The function's text: its signature and its body.
    pub text: String,
    /// What the text names without resolving it, in the order met.
    pub unresolved: Vec<String>,
    /// In [`Dialect::Direct3D9`], the globals the function reads, in the order the writer
    /// declares them ([`Global`]); empty in [`Dialect::Tree`].
    pub globals: Vec<Global>,
    /// The functions the text calls, by their index in the object table, in the order first
    /// called; in a program each function slot resolved to the function it is set to.
    pub callees: Vec<usize>,
}

/// An effect written as HLSL ([`Effect::effect_source`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectSource {
    /// The structures and the functions that write, in the effect's order.
    pub text: String,
    /// How many functions the effect holds.
    pub functions: usize,
    /// How many of the written functions name what the tree does not resolve.
    pub unresolved: usize,
    /// Each function refused: `object <index>: <why>`.
    pub refusals: Vec<String>,
}

/// A sequence the writer names without resolving it.
#[derive(Clone, Copy)]
enum Unresolved {
    DefaultArgument { function: u16, argument: u16 },
}

/// What a function's expressions name: its locals, its immediates, the effect's objects, and
// the functions it calls.
pub(super) struct Names<'n> {
    effect: &'n Effect,
    function: &'n str,
    body: &'n FunctionBody,

    structs: &'n BTreeMap<usize, Vec<Variable>>,
    unresolved: RefCell<Vec<String>>,
    dialect: Dialect,
    /// The globals the function reads.
    globals: RefCell<Vec<Global>>,
    /// The effect objects the expressions name (textures, samplers), by the text written.
    objects: RefCell<BTreeMap<String, u16>>,
    /// In a program, the request's states, through which a call to a function slot names the
    /// function the slot is set to; `None` for a function written alone.
    slots: Option<&'n States>,
    /// The functions called, in the order first called.
    callees: RefCell<Vec<usize>>,
}

impl Names<'_> {
    fn refused(&self, why: String) -> Error {
        Error::Field {
            record: format!("function {}", self.function),
            field: "its statements",
            why,
        }
    }

    fn object_name(&self, index: u16) -> String {
        self.effect.object_name(index)
    }

    /// `SQ_VARIABLE`: with `cbuffer` 0 a local; otherwise the effect's object at that index,
    /// a constant buffer's variable or, for any other object (a texture, a sampler), the
    /// object itself.
    fn variable(&self, cbuffer: u16, variable: u16) -> Result<String, Error> {
        let absent = || self.refused(format!("variable {variable} of object {cbuffer} is absent"));
        if cbuffer == 0 {
            return self
                .body
                .locals
                .get(usize::from(variable))
                .and_then(|variable| variable.name.as_ref())
                .map(text_of)
                .ok_or_else(absent);
        }
        let object = self
            .effect
            .object(usize::from(cbuffer))
            .ok_or_else(absent)?;
        match object.constant_buffer() {
            Some(buffer) if object.kind == CBUFFER => {
                let member = buffer
                    .variables
                    .get(usize::from(variable))
                    .ok_or_else(absent)?;
                let name = member.name.as_ref().map(text_of).ok_or_else(absent)?;
                Ok(match self.dialect {
                    Dialect::Tree => name,
                    Dialect::Direct3D9 => self.buffer_variable(cbuffer, member, name),
                })
            }
            _ => {
                let name = object.name.as_ref().map(text_of).ok_or_else(absent)?;
                self.objects.borrow_mut().insert(name.clone(), cbuffer);
                Ok(name)
            }
        }
    }

    fn immediate(&self, value: ValueType, offset: u16) -> Result<String, Error> {
        let count = usize::from(value.cols.max(1)) * usize::from(value.rows.max(1));
        let start = usize::from(offset);
        let words = self
            .body
            .immediates
            .get(start..start + count)
            .ok_or_else(|| self.refused(format!("immediate {offset} lies past the immediates")))?;
        let literals: Vec<String> = words
            .iter()
            .map(|word| literal(value.data, *word))
            .collect();
        Ok(match literals.as_slice() {
            [one] if value.class <= 2 => one.clone(),
            _ => format!("{}({})", value_type_name(value), literals.join(", ")),
        })
    }

    /// `SQ_FUNCTION`'s callee: the effect's function object at that index.
    fn callee(&self, function: u16) -> Result<String, Error> {
        let function = match self.slots {
            Some(states) => self.effect.slot_function(usize::from(function), states)?,
            None => usize::from(function),
        };
        let name = self
            .effect
            .object(function)
            .filter(|object| object.kind == FUNCTION)
            .and_then(|object| object.name.as_ref())
            .map(text_of)
            .ok_or_else(|| self.refused(format!("call {function} names no function")))?;
        let mut callees = self.callees.borrow_mut();
        if !callees.contains(&function) {
            callees.push(function);
        }
        Ok(name)
    }

    fn member(&self, hstruct: u16, member: u16) -> Result<String, Error> {
        self.structs
            .get(&usize::from(hstruct))
            .and_then(|members| members.get(usize::from(member)))
            .and_then(|member| member.name.as_ref())
            .map(text_of)
            .ok_or_else(|| {
                self.refused(format!("member {member} of structure {hstruct} is absent"))
            })
    }

    /// A system sequence (`nDraw::SYSTEM_SEQUENCE_TYPE`): `SST_FLOAT_ONE` and `SST_FLOAT_ZERO`
    /// as their values, a texture's sampler as the texture's object, the rest named.
    fn system(&self, kind: u8, object: u16, texture: u16) -> String {
        match kind {
            11 => "1.0".to_owned(),
            12 => "0.0".to_owned(),
            1 => self.object_name(object),
            _ => {
                let name = format!(
                    "__system{kind}_{}_{}",
                    self.object_name(object),
                    self.object_name(texture)
                );
                self.unresolved.borrow_mut().push(name.clone());
                name
            }
        }
    }

    fn unresolved(&self, what: Unresolved) -> String {
        let Unresolved::DefaultArgument { function, argument } = what;
        let name = format!("__default_{}_{argument}", self.object_name(function));
        self.unresolved.borrow_mut().push(name.clone());
        name
    }
}

/// A name as text, its bytes read as UTF-8.
fn text_of(name: &Text) -> String {
    String::from_utf8_lossy(name.as_bytes()).into_owned()
}

/// One immediate word as a literal of its data type.
fn literal(data: u8, word: u32) -> String {
    match data {
        3 => (if word == 0 { "false" } else { "true" }).to_owned(),
        4 => word.cast_signed().to_string(),
        5 => word.to_string(),
        _ => {
            let value = f32::from_bits(word);
            if value.is_finite() {
                format!("{value:?}")
            } else {
                format!("asfloat(0x{word:08x})")
            }
        }
    }
}

/// `nDraw::DATA_TYPE`'s spellings, by value.
const DATA_NAMES: [&str; 9] = [
    "undefined",
    "float",
    "half",
    "bool",
    "int",
    "uint",
    "double",
    "string",
    "void",
];

/// The HLSL spelling of a value type: `float`, `float3`, `float4x4`.
fn value_type_name(value: ValueType) -> String {
    let data = DATA_NAMES
        .get(usize::from(value.data))
        .copied()
        .unwrap_or("undefined");
    match value.class {
        1 => "void".to_owned(),
        3 => format!("{data}{}", value.cols),
        4 => format!("{data}{}x{}", value.rows, value.cols),
        _ => data.to_owned(),
    }
}

/// `nDraw::TEXTURE_TYPE`'s sampler spellings, by value.
const SAMPLER_NAMES: [&str; 10] = [
    "sampler",
    "sampler1D",
    "sampler2D",
    "sampler3D",
    "sampler1D",
    "sampler2D",
    "samplerCUBE",
    "samplerCUBE",
    "sampler2D",
    "sampler2D",
];

/// `nDraw::VARIABLE_ATTRIBUTE`'s qualifiers written before a type, in the writer's order.
const QUALIFIERS: [(u32, &str); 9] = [
    (0x1, "extern "),
    (0x2, "const "),
    (0x4, "nointerpolation "),
    (0x10, "uniform "),
    (0x40, "static "),
    (0x800, "inout "),
    (0x400, "out "),
    (0x2000, "row_major "),
    (0x4000, "column_major "),
];

impl Effect {
    /// The name of the object at `index`, `object<index>` where it has none.
    fn object_name(&self, index: u16) -> String {
        self.object(usize::from(index))
            .and_then(|object| object.name.as_ref())
            .map_or_else(|| format!("object{index}"), text_of)
    }

    /// Every structure written as an HLSL declaration in `dialect`, its members with their
    /// semantics, by the structure's index in the object table.
    pub fn struct_sources(&self, dialect: Dialect) -> BTreeMap<usize, String> {
        let structs = self.struct_members();
        structs
            .iter()
            .map(|(&slot, members)| {
                let mut pool = (dialect == Dialect::Direct3D9)
                    .then(|| SemanticPool::new(SemanticRole::General));
                let text = write_struct(self, slot, members, dialect, pool.as_mut(), &structs);
                (slot, text)
            })
            .collect()
    }

    /// A variable's type: its value type, its structure's name or its object's kind.
    pub(crate) fn variable_type(&self, variable: &Variable) -> String {
        let info = variable.type_info;
        let nibble = |from: u32| u8::try_from((info >> from) & 0xf).unwrap_or_default();
        match variable.ctype {
            5 => self.object_name(u16::try_from(info & 0xfff).unwrap_or_default()),
            6 => SAMPLER_NAMES
                .get(usize::from(nibble(16)))
                .copied()
                .unwrap_or("sampler")
                .to_owned(),
            class => value_type_name(ValueType {
                class,
                data: nibble(0),
                cols: nibble(4),
                rows: nibble(8),
            }),
        }
    }

    /// A variable declared: its qualifiers, type, name and array length.
    fn declaration(&self, variable: &Variable) -> String {
        let mut text = String::new();
        let inout = variable.attr & 0x800 != 0;
        for (bit, qualifier) in QUALIFIERS {
            if variable.attr & bit != 0 && !(inout && bit == 0x400) {
                text.push_str(qualifier);
            }
        }
        let _ = write!(
            text,
            "{} {}",
            self.variable_type(variable),
            variable.name.as_ref().map_or_else(String::new, text_of)
        );
        let elements = variable.type_info >> 20;
        if variable.ctype != 5 && variable.ctype != 6 && elements > 1 {
            let _ = write!(text, "[{elements}]");
        }
        text
    }
}

/// A semantic as HLSL writes it: the name, in Direct3D 9 its shader model 3 name, and the
/// index after it when not 0.
pub(super) fn semantic(variable: &Variable, dialect: Dialect) -> String {
    variable.sname.as_ref().map_or_else(String::new, |sname| {
        let sname = text_of(sname);
        let sname = match dialect {
            Dialect::Tree => sname,
            Dialect::Direct3D9 => direct3d9::semantic(&sname).to_owned(),
        };
        if variable.sindex == 0 {
            format!(" : {sname}")
        } else {
            format!(" : {sname}{}", variable.sindex)
        }
    })
}

/// `nDraw::STATEMENT_ATTRIBUTE_INFO`'s names, by `nDraw::STATEMENT_ATTRIBUTE_TYPE` from 1.
const ATTRIBUTE_NAMES: [&str; 17] = [
    "unroll",
    "loop",
    "flatten",
    "branch",
    "call",
    "forcecase",
    "isolate",
    "maxvertexcount",
    "domain",
    "partitioning",
    "outputtopology",
    "patchconstantfunc",
    "outputcontrolpoints",
    "earlydepthstencil",
    "instance",
    "maxtessfactor",
    "numthreads",
];

/// A statement's attribute line: `[unroll]`, `[unroll(4)]`; empty for none.
fn attribute(kind: u8, count: u8) -> String {
    let Some(name) = usize::from(kind)
        .checked_sub(1)
        .and_then(|index| ATTRIBUTE_NAMES.get(index))
    else {
        return String::new();
    };
    if count == 0 {
        format!("[{name}] ")
    } else {
        format!("[{name}({count})] ")
    }
}

impl Effect {
    /// Each structure's members, by the structure's index in the object table.
    fn structures(&self) -> BTreeMap<usize, Vec<Variable>> {
        self.struct_members()
    }

    /// The function at object index `slot` written as HLSL from `body`. Refused where an
    /// expression does not leave one value or names what the effect does not hold.
    pub fn function_source(
        &self,
        slot: usize,
        body: &FunctionBody,
        dialect: Dialect,
    ) -> Result<FunctionSource, Error> {
        let structs = self.structures();
        self.function_source_with(
            slot,
            body,
            &structs,
            dialect,
            None,
            Role::Function,
            None,
            None,
            None,
        )
    }

    /// The whole effect written as HLSL in `dialect`, in one text: each structure after a
    /// `// structure <index>` line, then each function after a `// object <index>` line and
    /// its globals' `// global <global>` lines; with the counts and each refusal.
    pub fn effect_source(&self, dialect: Dialect) -> EffectSource {
        let mut text = String::new();
        for (slot, structure) in self.struct_sources(dialect) {
            let _ = writeln!(text, "// structure {slot}\n{structure}");
        }
        let sources = self.function_sources(dialect);
        let mut refusals = Vec::new();
        let mut unresolved = 0;
        for (slot, source) in &sources {
            match source {
                Ok(source) => {
                    unresolved += usize::from(!source.unresolved.is_empty());
                    let _ = writeln!(text, "// object {slot}");
                    for global in &source.globals {
                        let _ = writeln!(text, "// global {global}");
                    }
                    let _ = writeln!(text, "{}", source.text);
                }
                Err(error) => refusals.push(format!("object {slot}: {error}")),
            }
        }
        EffectSource {
            text,
            functions: sources.len(),
            unresolved,
            refusals,
        }
    }

    /// Every function written as HLSL in `dialect`, by its index in the object table.
    pub fn function_sources(
        &self,
        dialect: Dialect,
    ) -> BTreeMap<usize, Result<FunctionSource, Error>> {
        let structs = self.structures();
        self.function_bodies()
            .into_iter()
            .map(|(slot, body)| {
                let source = body.and_then(|body| {
                    self.function_source_with(
                        slot,
                        &body,
                        &structs,
                        dialect,
                        None,
                        Role::Function,
                        None,
                        None,
                        None,
                    )
                });
                (slot, source)
            })
            .collect()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal writer entry sharing stage and entry semantic pools"
    )]
    fn function_source_with(
        &self,
        slot: usize,
        body: &FunctionBody,
        structs: &BTreeMap<usize, Vec<Variable>>,
        dialect: Dialect,
        slots: Option<&States>,
        role: Role,
        stage: Option<Stage>,
        mut in_pool: Option<&mut SemanticPool>,
        mut out_pool: Option<&mut SemanticPool>,
    ) -> Result<FunctionSource, Error> {
        let object = self.object(slot).ok_or(super::NOT_A_FUNCTION)?;
        let name = object.name.as_ref().map_or_else(String::new, text_of);
        let names = Names {
            effect: self,
            function: &name,
            body,
            structs,
            unresolved: RefCell::new(Vec::new()),
            dialect,
            globals: RefCell::new(Vec::new()),
            objects: RefCell::new(BTreeMap::new()),
            slots,
            callees: RefCell::new(Vec::new()),
        };
        let arguments: Vec<String> = body
            .locals
            .iter()
            .take(usize::from(body.arguments))
            .map(|argument| {
                let is_out = argument.attr & 0x400 != 0 && argument.attr & 0x800 == 0;
                let pool = if is_out {
                    out_pool.as_deref_mut()
                } else {
                    in_pool.as_deref_mut()
                };
                Ok(format!(
                    "{}{}{}",
                    names.effect.declaration(argument),
                    argument_semantic(argument, dialect, role, stage, pool, structs),
                    default_value(argument, &names)?
                ))
            })
            .collect::<Result<_, Error>>()?;
        // A function that returns nothing has no value a semantic could name, and fxc refuses
        // one on it: its return value's semantic is left out. In a Direct3D 9 entry returning
        // a struct, semantics live on the struct's members rather than the return signature.
        let returns = names.effect.variable_type(&body.ret);
        let ret_semantic = if returns == "void"
            || role == Role::Impl
            || (dialect == Dialect::Direct3D9 && role == Role::Entry && body.ret.ctype == 5)
        {
            String::new()
        } else if dialect == Dialect::Direct3D9
            && role == Role::Entry
            && let Some(pool) = out_pool
        {
            semantic_with_pool(&body.ret, pool, structs)
        } else {
            semantic(&body.ret, dialect)
        };
        let mut text = format!("{returns} {name}({}){ret_semantic}\n", arguments.join(", "));
        match &body.statement {
            Some(Statement::Block { statements, .. }) => {
                text.push_str("{\n");
                for statement in statements {
                    write_statement(&mut text, statement, &names, 1)?;
                }
                text.push_str("}\n");
            }
            Some(statement) => {
                text.push_str("{\n");
                write_statement(&mut text, statement, &names, 1)?;
                text.push_str("}\n");
            }
            None => text.push_str(";\n"),
        }
        Ok(FunctionSource {
            text,
            unresolved: names.unresolved.into_inner(),
            globals: direct3d9::in_declaration_order(names.globals.into_inner()),
            callees: names.callees.into_inner(),
        })
    }
}

fn indent(text: &mut String, depth: usize) {
    for _ in 0..depth {
        text.push_str("    ");
    }
}

fn expression_text(expression: &Expression, names: &Names<'_>) -> Result<String, Error> {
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
fn write_statement(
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
    attr: super::Attribute,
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
