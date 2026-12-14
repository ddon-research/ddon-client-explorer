//! Reads a `loadData` (or `loadCore`, or a nested class's `load`) body as the sequence of values
//! it takes from the stream: each statement that reads is recognized by its shape, and a body
//! with a read the generator does not recognize is refused with that statement, never guessed.

mod embedded;
mod framed;
mod inlined;
mod members;

pub(crate) use framed::{Compared, Framed};

use super::source::Source;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// What one read takes from the stream: the schema's field kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    U8,
    S8,
    Bool,
    /// `readU32() != 0`: a bool stored in four bytes.
    Bool32,
    U16,
    S16,
    U32,
    S32,
    F32,
    U64,
    Vector3,
    String,
    /// `res_ptr<T>`: a class name and, when it is not empty, a path.
    Resource,
    /// `cBitSet<N>`: a word count and the words.
    Words,
    /// `readDataArray` of an array of scalars: a `u32` count and that many values of `element`.
    Values {
        element: Box<Kind>,
    },
    /// A counted list of records of `element`: a `u32` count and each record's reads.
    List {
        element: String,
        fields: Vec<Read>,
    },
    /// An `rTbl2` table of `class` embedded in the record: its version, head, count and
    /// records, as the class's own file holds them.
    Table {
        class: String,
    },
    /// `readMtArrayEx` of an array of `base`: a `u32` count, then per element the `u32` DTI id
    /// of its class (`base` or a class derived from it) and that class's reads.
    Classes {
        base: String,
        variants: Vec<Variant>,
    },
    /// `readData` of a `cScopedPtr<base>`: the `u32` DTI id of the object's class (`base` or a
    /// class derived from it) and that class's reads, or `MtObject`'s id for no object.
    Object {
        base: String,
        variants: Vec<Variant>,
    },
}

/// One class a [`Kind::Classes`] element may be: its name, its DTI id, its `load`'s reads, and
/// the files its declaration and its `load` come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Variant {
    pub(crate) class: String,
    pub(crate) id: u32,
    pub(crate) fields: Vec<Read>,
    pub(crate) sources: Vec<String>,
}

/// One read: the member it fills, its kind and the member's offset in the record class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Read {
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) offset: Option<usize>,
}

/// Where a body's statements store: the record's class, the names that denote the record, and
/// the path and offset of the record inside the outermost one.
#[derive(Debug, Clone)]
pub(crate) struct Frame {
    pub(crate) class: String,
    pub(crate) receivers: Vec<String>,
    /// Whether a bare `mName` is the record's member (a method of the record's own class).
    pub(crate) bare_members: bool,
    pub(crate) prefix: String,
    pub(crate) offset: Option<usize>,
    /// The resource class, whose `static const` values a loop's bound may name.
    pub(crate) resource: String,
}

/// A statement with its nested block, if it opens one.
#[derive(Debug, Clone)]
enum Stmt {
    Line(String),
    Block {
        head: String,
        body: Vec<Stmt>,
        tail: String,
    },
}

/// A block statement's parts, with the statements after it (an `else` that goes with it).
#[derive(Debug, Clone, Copy)]
struct Block<'a> {
    head: &'a str,
    body: &'a [Stmt],
    tail: &'a str,
    next: &'a [Stmt],
}

/// What a `loadCore` body reads around the records.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Core {
    /// The values before the record count.
    pub(crate) head: Vec<Read>,
}

/// Why a body could not be read.
pub(crate) type Refusal = String;

/// The patterns statements are recognized by.
#[derive(Debug)]
pub(crate) struct Shapes {
    read_data: Regex,
    read_class: Regex,
    read_array: Regex,
    read_array_ex: Regex,
    base_load: Regex,
    read_values: Regex,
    assign_read: Regex,
    temp_read: Regex,
    discard_read: Regex,
    assign_temp: Regex,
    held: Regex,
    raw_read: Regex,
    load: Regex,
    load_root: Regex,
    string_read: Regex,
    for_loop: Regex,
    do_while: Regex,
    counter: Regex,
    new_element: Regex,
    add_element: Regex,
    path: Regex,
    count_value: Regex,
    default_core: Regex,
    setter: Regex,
    local: Regex,
    reference: Regex,
    inlined: inlined::Shapes,
    framed: framed::Shapes,
}

impl Shapes {
    pub(crate) fn get() -> Result<&'static Self, regex::Error> {
        static SHAPES: OnceLock<Result<Shapes, regex::Error>> = OnceLock::new();
        SHAPES.get_or_init(Self::new).as_ref().map_err(Clone::clone)
    }

    pub(crate) fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            read_data: Regex::new(r"^nDDOIO::readData\((\w+), (.+)\);$")?,
            read_class: Regex::new(r"^nDDOIO::readClass\((\w+), (.+)\);$")?,
            read_array: Regex::new(r"^nDDOIO::readMtArray\((\w+), (.+)\);$")?,
            read_array_ex: Regex::new(r"^nDDOIO::readMtArrayEx\((\w+), (.+)\);$")?,
            base_load: Regex::new(r"^this->(?:::)?([\w:]+)::load\((\w+)\);$")?,
            read_values: Regex::new(r"^nDDOIO::readDataArray\((\w+), ([^,]+), [\w:]+\);$")?,
            assign_read: Regex::new(r"^([\w>.\[\]-]+) = (\w+)\.read(\w+)\(\)( != 0)?;$")?,
            temp_read: Regex::new(
                r"^(?:const )?[\w:]+ (\w+) = (\w+)\.(?:::MtDataReader::)?read(\w+)\(\)( != 0)?;$",
            )?,
            discard_read: Regex::new(r"^(\w+)\.read(\w+)\(\);$")?,
            assign_temp: Regex::new(
                r"^([\w>.\[\]-]+) = (?:static_cast<[\w ]+>\()?(\w+)\)?( != 0)?;$",
            )?,
            held: Regex::new(r"^[\w:]+(?: [\w:]+)?\* (\w+) = &(.+);$")?,
            raw_read: Regex::new(
                r"^\w+\.read\((?:static_cast<void\*>\()?(&?[\w>.\[\]-]+)\)?, (\w+) \* 4u\);$",
            )?,
            load: Regex::new(r"^(.+?)(?:->|\.)(load|loadData)\((\w+)\);$")?,
            load_root: Regex::new(r"^(?:\w+ = )?(.+?)->loadRoot\(\w+\);$")?,
            string_read: Regex::new(r"^\w+\.readString\((\w+), (\d+)u\);$")?,
            for_loop: Regex::new(
                r"^for \((?:const )?[\w ]+? (\w+) = (\d+)u?; (\w+) < ([\w:]+); (?:\+\+(\w+)|(\w+)\+\+)\) \{$",
            )?,
            do_while: Regex::new(r"^\} while \(\+\+(\w+) < (\w+)\);$")?,
            counter: Regex::new(r"^[\w ]+ (\w+) = 0;$")?,
            new_element: Regex::new(r"^([\w:]+)\* (\w+) = new \(\d+u\) ([\w:]+);$")?,
            add_element: Regex::new(r"^\w+->add(\w+)\((\w+)\);$")?,
            path: Regex::new(r"^(?:(\w+)->)?(\w+)((?:\.\w+|\[\w+\])*)$")?,
            count_value: Regex::new(r"readDataValue\((\w+), (\w+)\);$")?,
            default_core: Regex::new(
                r"^return (?:this->)?(?:::)?rTbl2<[\w:]+>::loadCore\(\w+\);$",
            )?,
            setter: Regex::new(r"^(\w+)->(set\w+)\((\w+)\.read(\w+)\(\)( != 0)?\);$")?,
            local: Regex::new(r"^([\w:]+(?: [\w:]+)?) (\w+);$")?,
            reference: Regex::new(r"^[\w:]+(?:&|\*) (\w+) = (\w+->[\w.\[\]]+);$")?,
            inlined: inlined::Shapes::new()?,
            framed: framed::Shapes::new()?,
        })
    }
}

/// Builds the statement tree of a body's lines.
fn tree(lines: &[String]) -> Vec<Stmt> {
    /// A block's statements to its closing brace: the brace's line, and the head of the
    /// `else` it opens, if it does.
    fn block(lines: &mut std::slice::Iter<'_, String>) -> (Vec<Stmt>, String, Option<String>) {
        let mut body = Vec::new();
        while let Some(line) = lines.next() {
            let line = line.trim();
            if line.starts_with('}') {
                if let Some(head) = line
                    .strip_prefix("} else ")
                    .filter(|head| head.ends_with('{'))
                {
                    let head = format!("else {}", head.trim_end_matches('{').trim());
                    return (body, String::new(), Some(head));
                }
                return (body, line.to_owned(), None);
            }
            if line.ends_with('{') {
                // An `if` and each `else` after it are blocks side by side.
                let mut head = line.to_owned();
                loop {
                    let (inner, tail, otherwise) = block(lines);
                    body.push(Stmt::Block {
                        head,
                        body: inner,
                        tail,
                    });
                    match otherwise {
                        Some(next) => head = next,
                        None => break,
                    }
                }
            } else if !line.is_empty() {
                body.push(Stmt::Line(line.to_owned()));
            }
        }
        (body, String::new(), None)
    }
    block(&mut lines.iter()).0
}

/// Whether a statement or block reads from the stream.
fn reads(stmt: &Stmt) -> bool {
    match stmt {
        // Any call that names a read or a load, so that a shape the generator does not know is
        // refused rather than skipped.
        Stmt::Line(line) => {
            line.contains("read")
                || line.contains("load")
                || line.contains("Read")
                || line.contains("Load")
                || line.contains("refill")
                || line.contains("mSeekPt")
                || inlined::touches_reader(line)
        }
        Stmt::Block { head, body, tail } => {
            reads(&Stmt::Line(head.clone()))
                || reads(&Stmt::Line(tail.clone()))
                || body.iter().any(reads)
        }
    }
}

/// The interpreter of one class's bodies.
pub(crate) struct Interpreter<'s> {
    pub(crate) source: &'s Source,
    pub(crate) shapes: &'s Shapes,
}

/// One body's state: what it has read, and its temporaries.
#[derive(Debug, Clone, Default)]
struct State {
    out: Vec<Read>,
    /// A temporary holding a read: its index in `out`.
    temps: BTreeMap<String, usize>,
    /// `T* heldN = &member;`
    held: BTreeMap<String, String>,
    /// A loop counter declared before a `do` loop.
    counter: Option<String>,
    /// A block already read with the statement before it (an inlined `res_ptr`, the slow
    /// path of an inlined read).
    skip: Option<String>,
    /// Declared locals and their types: `f32 time;`.
    locals: BTreeMap<String, String>,
    /// `T& data = pData->mX;`, `T* p = pData->mX;`: a name for a member path.
    aliases: BTreeMap<String, String>,
    /// What an inlined read's statements have named: the reader's buffer pointer, its size.
    reader: inlined::Reader,
}

/// A member path resolved against its class: its full name, type and offset.
struct Place {
    name: String,
    ty: Option<String>,
    /// An array member's element type.
    array: Option<String>,
    offset: Option<usize>,
}

const DEPTH: usize = 8;

impl Interpreter<'_> {
    /// The reads of a record's `loadData`, in the record's frame.
    pub(crate) fn body(&self, frame: &Frame, lines: &[String]) -> Result<Vec<Read>, Refusal> {
        if lines.iter().any(|line| line.contains("DDON_STUB")) {
            return Err("loadData is a stub".to_owned());
        }
        let mut state = State::default();
        self.block(frame, &tree(lines), &mut state, 0)?;
        if state.reader.pending.is_some() {
            return Err("a load from the buffer that the seek never moves past".to_owned());
        }
        if state.out.is_empty() {
            return Err("loadData reads nothing".to_owned());
        }
        Ok(state.out)
    }

    /// The head a `loadCore` override reads before the record count, provided it then reads the
    /// records as the default `loadCore` does and nothing after them.
    pub(crate) fn core(&self, frame: &Frame, lines: &[String]) -> Result<Core, Refusal> {
        let stmts = tree(lines);
        let mut flat = Vec::new();
        flatten(&stmts, &mut flat);
        let at = flat.iter().position(|stmt| match stmt {
            Stmt::Line(line) => {
                self.shapes.count_value.is_match(line) || self.shapes.default_core.is_match(line)
            }
            Stmt::Block { .. } => false,
        });
        let Some(at) = at else {
            return Err("loadCore reads no record count".to_owned());
        };
        let mut state = State::default();
        for stmt in &flat[..at] {
            self.stmt(frame, stmt, &flat, &mut state, 0)?;
        }
        let rest = &flat[at + 1..];
        let Stmt::Line(count) = &flat[at] else {
            return Err("loadCore reads no record count".to_owned());
        };
        if !self.shapes.default_core.is_match(count) {
            let mut lines = Vec::new();
            members::collect_lines(rest, &mut lines);
            let records = |line: &String| line.contains("loadData(r, &");
            if !lines.iter().any(records) {
                return Err("loadCore reads no records after the count".to_owned());
            }
            let other = lines
                .iter()
                .find(|line| !records(line) && reads(&Stmt::Line((*line).clone())));
            if let Some(other) = other {
                return Err(format!("loadCore reads around the records: `{other}`"));
            }
        }
        Ok(Core { head: state.out })
    }

    fn block(
        &self,
        frame: &Frame,
        stmts: &[Stmt],
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        for (index, stmt) in stmts.iter().enumerate() {
            self.stmt(frame, stmt, &stmts[index + 1..], state, depth)?;
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per statement shape, each a few lines"
    )]
    fn stmt(
        &self,
        frame: &Frame,
        stmt: &Stmt,
        next: &[Stmt],
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let shapes = self.shapes;
        let line = match stmt {
            Stmt::Line(line) => line.trim_start_matches("::"),
            Stmt::Block { head, body, tail } => {
                let head = aliased(head, state);
                let block = Block {
                    head: &head,
                    body,
                    tail,
                    next,
                };
                return self.control(frame, block, state, depth);
            }
        };
        let line = &aliased(line, state);
        if let Some(found) = shapes.counter.captures(line) {
            state.counter = Some(found[1].to_owned());
        }
        if self.names(frame, line, state)? || self.inlined(line, state)? || !reads(stmt) {
            return Ok(());
        }
        if let Some(found) = shapes.read_data.captures(line) {
            if let Some(ty) = state.locals.get(&found[2]) {
                // A local the value is read into: its declared type selects the overload.
                let kind = self
                    .kind_of(ty)
                    .ok_or_else(|| format!("readData of `{ty}` (`{}`)", &found[2]))?;
                state.temps.insert(found[2].to_owned(), state.out.len());
                state.out.push(Read {
                    name: found[2].to_owned(),
                    kind,
                    offset: None,
                });
                return Ok(());
            }
            // `readData(r, cResource*&)`: a class name and, when it is not empty, a path, read
            // into any resource pointer cast to it; `readData(r, MT_STR, N)`: a string to its
            // NUL (`MtDataReader::readString`), whatever `N` keeps.
            let resource = found[2]
                .strip_prefix("reinterpret_cast<cResource*&>(")
                .and_then(|path| path.strip_suffix(')'));
            let string = found[2]
                .rsplit_once(", ")
                .filter(|(_, size)| size.trim_end_matches('u').parse::<usize>().is_ok())
                .map(|(path, _)| path);
            let special = resource
                .map(|path| (path, Kind::Resource))
                .or_else(|| string.map(|path| (path, Kind::String)));
            if let Some((path, kind)) = special {
                let place = self.place(frame, path)?;
                state.out.push(Read {
                    name: place.name,
                    kind,
                    offset: place.offset,
                });
                return Ok(());
            }
            let place = self.place(frame, &found[2])?;
            return self.typed(frame, &place, state, depth);
        }
        if let Some(found) = shapes.setter.captures(line)
            && frame.receivers.iter().any(|receiver| *receiver == found[1])
        {
            // `pData->setX(in.readF32())`: the value goes through the record's setter.
            let kind = read_kind(&found[4], found.get(5).is_some())
                .ok_or_else(|| format!("`{line}`: an unknown read"))?;
            state.out.push(Read {
                name: format!("{}{}()", frame.prefix, &found[2]),
                kind,
                offset: None,
            });
            return Ok(());
        }
        if let Some(found) = shapes.load_root.captures(line) {
            return self.embedded(frame, &found[1], state);
        }
        if let Some(found) = shapes.read_class.captures(line) {
            let place = self.place(frame, &found[2])?;
            return self.member_load(frame, &place, "load", state, depth);
        }
        if let Some(found) = shapes.read_array.captures(line) {
            let place = self.place(frame, &found[2])?;
            return self.list(frame, &place, state, depth);
        }
        if let Some(found) = shapes.read_array_ex.captures(line) {
            let place = self.place(frame, &found[2])?;
            return self.classes(frame, &place, state, depth);
        }
        if let Some(found) = shapes.base_load.captures(line) {
            // `this->Base::load(r)`: a base class's own load, into the same record.
            return self.base_load(frame, &found[1], state, depth);
        }
        if let Some(found) = shapes.read_values.captures(line) {
            let place = self.place(frame, &found[2])?;
            return self.values(place, state);
        }
        if let Some(found) = shapes.temp_read.captures(line) {
            let kind = read_kind(&found[3], found.get(4).is_some())
                .ok_or_else(|| format!("`{line}`: an unknown read"))?;
            state.temps.insert(found[1].to_owned(), state.out.len());
            state.out.push(Read {
                name: found[1].to_owned(),
                kind,
                offset: None,
            });
            return Ok(());
        }
        if let Some(found) = shapes.assign_read.captures(line) {
            let place = self.place(frame, &found[1])?;
            // A read stored in a `bool` member is converted to it (`mIsFeature =
            // r.readU8();`): a bool of the read's width.
            let into_bool =
                place.ty.as_deref() == Some("bool") && matches!(&found[3], "U8" | "U32");
            let kind = read_kind(&found[3], found.get(4).is_some() || into_bool)
                .ok_or_else(|| format!("`{line}`: an unknown read"))?;
            state.out.push(Read {
                name: place.name,
                kind,
                offset: place.offset,
            });
            return Ok(());
        }
        if let Some(found) = shapes.discard_read.captures(line) {
            let kind =
                read_kind(&found[2], false).ok_or_else(|| format!("`{line}`: an unknown read"))?;
            state.out.push(Read {
                name: "(unused)".to_owned(),
                kind,
                offset: None,
            });
            return Ok(());
        }
        if let Some(found) = shapes.raw_read.captures(line) {
            // `&member` itself, or a pointer held to it.
            let member = match found[1].strip_prefix('&') {
                Some(member) => member.to_owned(),
                None => state
                    .held
                    .get(&found[1])
                    .cloned()
                    .ok_or_else(|| format!("`{line}`: no held member"))?,
            };
            let last = state.out.len().checked_sub(1);
            if state.temps.get(&found[2]).copied() != last {
                return Err(format!("`{line}`: its count is not the read before it"));
            }
            let place = self.place(frame, &member)?;
            if let Some(read) = state.out.last_mut() {
                *read = Read {
                    name: place.name,
                    kind: Kind::Words,
                    offset: place.offset,
                };
            }
            return Ok(());
        }
        if let Some(found) = shapes.load.captures(line) {
            let target = &found[1];
            if frame.receivers.iter().any(|receiver| receiver == target) {
                return self.record_load(frame, &found[2], state, depth);
            }
            let place = self.place(frame, target)?;
            return self.member_load(frame, &place, &found[2], state, depth);
        }
        if let Some(found) = shapes.string_read.captures(line) {
            let resource = matches!(next.first(), Some(Stmt::Block { head, .. })
                if head.starts_with(&format!("if ({}[0] != ", &found[1])));
            if resource {
                return self.resource(frame, &found[1], next, state);
            }
            // `MtDataReader::readString(buf, max)` reads to the NUL whatever `max` keeps.
            state.temps.insert(found[1].to_owned(), state.out.len());
            state.out.push(Read {
                name: found[1].to_owned(),
                kind: Kind::String,
                offset: None,
            });
            return Ok(());
        }
        Err(format!("`{line}`: a read the generator does not recognize"))
    }

    /// `T* held = &member;`, `T& alias = member;`, `T local;` and `member = temp;`: no read,
    /// but they name what was read.
    fn names(&self, frame: &Frame, line: &str, state: &mut State) -> Result<bool, Refusal> {
        if let Some(found) = self.shapes.held.captures(line) {
            state.held.insert(found[1].to_owned(), found[2].to_owned());
            return Ok(true);
        }
        if let Some(found) = self.shapes.reference.captures(line) {
            state
                .aliases
                .insert(found[1].to_owned(), found[2].to_owned());
            return Ok(true);
        }
        if let Some(found) = self.shapes.local.captures(line)
            && &found[1] != "return"
        {
            state
                .locals
                .insert(found[2].to_owned(), found[1].to_owned());
            return Ok(true);
        }
        if let Some(found) = self.shapes.assign_temp.captures(line)
            && let Some(index) = state.temps.get(&found[2]).copied()
        {
            let target = &found[1];
            let compared = found.get(3).is_some();
            if compared && let Some(read) = state.out.get_mut(index) {
                read.kind = match read.kind {
                    Kind::U8 | Kind::Bool => Kind::Bool,
                    Kind::U32 | Kind::Bool32 => Kind::Bool32,
                    _ => return Err(format!("`{line}`: a bool of another width")),
                };
            }
            if self.is_local(frame, target, state) {
                // `v1 = t0;`: another temporary for the same value.
                state.temps.insert(target.to_owned(), index);
                return Ok(true);
            }
            let place = self.place(frame, target)?;
            if let Some(read) = state.out.get_mut(index) {
                read.name = place.name;
                read.offset = place.offset;
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Whether `target` is a local name rather than one of the record's members.
    fn is_local(&self, frame: &Frame, target: &str, state: &State) -> bool {
        let plain = target
            .chars()
            .all(|char| char.is_alphanumeric() || char == '_');
        plain
            && (state.locals.contains_key(target)
                || state.temps.contains_key(target)
                || !(frame.bare_members && self.source.member_of(&frame.class, target).is_some()))
    }
}

/// The line with each alias written as the member path it names: `ptr->mX` as
/// `pData->mA[0].mX`, `data` as `pData->mB`.
fn aliased(line: &str, state: &State) -> String {
    // A declaration keeps its own name: only what it is set to is rewritten.
    if let Some((lhs, rhs)) = line.split_once(" = ")
        && (lhs.contains("& ") || lhs.contains("* "))
    {
        return format!("{lhs} = {}", aliased(rhs, state));
    }
    let mut line = line.to_owned();
    for (name, target) in &state.held {
        line = line.replace(&format!("{name}->"), &format!("{target}."));
    }
    for (name, target) in &state.aliases {
        line = replace_word(&line, name, target);
    }
    line
}

/// `text` with each whole-word `word` replaced by `with`.
fn replace_word(text: &str, word: &str, with: &str) -> String {
    let is_word = |char: char| char.is_alphanumeric() || char == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(word) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + word.len()..].chars().next();
        out.push_str(&rest[..at]);
        if before.is_some_and(is_word) || after.is_some_and(is_word) {
            out.push_str(word);
        } else {
            out.push_str(with);
        }
        rest = &rest[at + word.len()..];
    }
    out.push_str(rest);
    out
}

/// Flattens bare blocks (`{ … }`, `do { … } while (false);`) into their statements.
fn flatten(stmts: &[Stmt], out: &mut Vec<Stmt>) {
    for stmt in stmts {
        match stmt {
            Stmt::Block { head, body, tail }
                if head == "{" || (head == "do {" && tail == "} while (false);") =>
            {
                flatten(body, out);
            }
            _ => out.push(stmt.clone()),
        }
    }
}

/// The kind `MtDataReader::read<name>()` reads; `!= 0` makes it a bool.
fn read_kind(name: &str, compared: bool) -> Option<Kind> {
    Some(match (name, compared) {
        ("U8", false) => Kind::U8,
        ("U8", true) => Kind::Bool,
        ("U32", true) => Kind::Bool32,
        ("S8", false) => Kind::S8,
        ("U16", false) => Kind::U16,
        ("S16", false) => Kind::S16,
        ("U32", false) => Kind::U32,
        ("S32", false) => Kind::S32,
        ("F32", false) => Kind::F32,
        ("U64", false) => Kind::U64,
        ("V3", false) => Kind::Vector3,
        _ => return None,
    })
}
