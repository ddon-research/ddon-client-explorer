//! `MtDataReader`'s reads inlined into buffer arithmetic: `if (mSeekPt < mBufsiz) { v =
//! mBuffer[mSeekPt]; mSeekPt += 1; } else { refill(); … }`. The fast path is the read: a load
//! from the buffer at the seek point and the seek moved past it by the load's width; the slow
//! path (`refill`) reads the same bytes from the next buffer. The reader's fields are matched
//! by their names or by their offsets in `MtDataReader` (`MT/MtDataReader.h`), and a seek
//! that no load explains is refused.

use super::members::collect_lines;
use super::{Block, Frame, Interpreter, Kind, Read, Refusal, State, Stmt};
use regex::Regex;
use std::collections::BTreeSet;

/// The patterns of an inlined read's statements.
#[derive(Debug)]
pub(crate) struct Shapes {
    /// `t = in.mBufsiz;`, `v = *reinterpret_cast<unsigned int*>(reinterpret_cast<char*>(&in) +
    /// 24);`: one of the reader's fields, by name or by offset.
    field_load: Regex,
    /// `*reinterpret_cast<T*>(reinterpret_cast<char*>(&in) + 28)` alone.
    field: Regex,
    /// `unsigned long t9 = *reinterpret_cast<unsigned long*>(reinterpret_cast<char*>(t8) +
    /// 120);`: a word loaded from a pointer a temporary holds.
    slot_load: Regex,
    /// `u8 t = buf[in.mSeekPt];`.
    load_index: Regex,
    /// `t = *reinterpret_cast<unsigned char*>(reinterpret_cast<char*>(buf + seek) + 0);`.
    load_cast: Regex,
    /// `in.mSeekPt = seek + 1u;`.
    advance: Regex,
    /// `v = static_cast<unsigned long>(t) | (buf & 0xFFFFFFFFFFFFFF00ul);`: the loaded byte
    /// merged into a register whose low byte it replaces.
    merge: Regex,
    /// `if (seek < size) {`, `if (seek >= size) {`, `if (seek < size || in.refill()) {`.
    check: Regex,
    /// `} while (i < pData->mNum);`.
    pub(super) counted_do: Regex,
}

impl Shapes {
    pub(crate) fn new() -> Result<Self, regex::Error> {
        let ty = r"[\w:]+(?: [\w:]+)?";
        let field = r"\*reinterpret_cast<[\w ]+\*>\(reinterpret_cast<char\*>\(&\w+\) \+ (\d+)\)";
        Ok(Self {
            field_load: Regex::new(&format!(
                r"^(?:{ty}\*? )?(\w+) = (?:{field}|\w+\.(mSeekPt|mBufsiz|mBuffer));$"
            ))?,
            field: Regex::new(&format!(r"^\(?{field}\)?$"))?,
            slot_load: Regex::new(&format!(
                r"^(?:{ty} )?(\w+) = \*reinterpret_cast<[\w ]+\*>\(reinterpret_cast<char\*>\((\w+)\) \+ \d+\);$"
            ))?,
            load_index: Regex::new(&format!(
                r"^(?:({ty}) )?(\w+) = (\w+(?:\.mBuffer)?)\[\w+\.mSeekPt\];$"
            ))?,
            load_cast: Regex::new(&format!(
                r"^(?:({ty}) )?(\w+) = \*reinterpret_cast<([\w ]+)\*>\(reinterpret_cast<char\*>\((.+) \+ \w+\) \+ 0\);$"
            ))?,
            advance: Regex::new(r"^\w+\.mSeekPt = [\w.]+ \+ (\d+)u?;$")?,
            merge: Regex::new(
                r"^(\w+) = static_cast<[\w ]+>\((\w+)\) \| \(\w+ & 0x[0-9A-Fa-f]*00ul\);$",
            )?,
            check: Regex::new(r"^if \((.+?) (<|>=) (.+?)(?: \|\| \w+\.refill\(\))?\) \{$")?,
            counted_do: Regex::new(r"^\} while \((\w+) < (.+)\);$")?,
        })
    }
}

/// What the statements so far have said about the reader.
#[derive(Debug, Clone, Default)]
pub(crate) struct Reader {
    /// Temporaries holding the buffer's address.
    buffers: BTreeSet<String>,
    /// Temporaries holding the buffer's size.
    sizes: BTreeSet<String>,
    /// The width of a load the seek has not yet moved past.
    pub(super) pending: Option<usize>,
    /// Temporaries holding the reader's vtable pointer, or a slot loaded from it: the lookup
    /// of a virtual call on the reader, which reads nothing as long as they are not used.
    vtables: BTreeSet<String>,
}

/// Whether a line touches the reader's fields through its address, so that a shape the
/// generator does not know is refused rather than skipped.
pub(super) fn touches_reader(line: &str) -> bool {
    line.contains("reinterpret_cast<char*>(&")
        || line.split("reinterpret_cast<char*>(").skip(1).any(|rest| {
            rest.find(')')
                .is_some_and(|close| rest[..close].contains(" + "))
        })
}

/// The kind a buffer load of `ty` reads, and its width.
fn scalar(ty: &str) -> Option<(Kind, usize)> {
    Some(match ty {
        "u8" | "unsigned char" | "MT_U8" => (Kind::U8, 1),
        "s8" | "signed char" | "char" => (Kind::S8, 1),
        "u16" | "unsigned short" => (Kind::U16, 2),
        "u32" | "unsigned int" => (Kind::U32, 4),
        "f32" | "float" => (Kind::F32, 4),
        _ => return None,
    })
}

impl Interpreter<'_> {
    /// The reader's field at `offset` in `MtDataReader`.
    fn reader_field(&self, offset: &str) -> Option<&'static str> {
        let offset: usize = offset.parse().ok()?;
        ["mBuffer", "mSeekPt", "mBufsiz"].into_iter().find(|name| {
            self.source
                .member_of("MtDataReader", name)
                .is_some_and(|member| member.offset == offset)
        })
    }

    /// Whether `offset` in `MtDataReader` is its vtable pointer: offset 0, which no member holds.
    fn is_vtable(&self, offset: &str) -> bool {
        offset == "0"
            && self
                .source
                .class("MtDataReader")
                .is_some_and(|(_, decl)| decl.members.iter().all(|member| member.offset != 0))
    }

    /// Whether `operand` is the buffer's size: the field, or a temporary holding it.
    fn is_size(&self, operand: &str, state: &State) -> bool {
        operand.ends_with(".mBufsiz")
            || state.reader.sizes.contains(operand)
            || self
                .shapes
                .inlined
                .field
                .captures(operand)
                .is_some_and(|found| self.reader_field(&found[1]) == Some("mBufsiz"))
    }

    /// Whether `operand` is the buffer's address.
    fn is_buffer(&self, operand: &str, state: &State) -> bool {
        operand.ends_with(".mBuffer")
            || state.reader.buffers.contains(operand)
            || self
                .shapes
                .inlined
                .field
                .captures(operand)
                .is_some_and(|found| self.reader_field(&found[1]) == Some("mBuffer"))
    }

    /// The lookup of a virtual call on the reader: its vtable pointer loaded, and a slot loaded
    /// from that. Neither reads the stream; a statement that uses either is refused.
    fn vtable(&self, line: &str, state: &mut State) -> Result<bool, Refusal> {
        let shapes = &self.shapes.inlined;
        if let Some(found) = shapes.slot_load.captures(line)
            && state.reader.vtables.contains(&found[2])
        {
            state.reader.vtables.insert(found[1].to_owned());
            return Ok(true);
        }
        if let Some(used) = state
            .reader
            .vtables
            .iter()
            .find(|name| names_word(line, name))
        {
            return Err(format!("`{line}`: a use of the reader's vtable (`{used}`)"));
        }
        if let Some(found) = shapes.field_load.captures(line)
            && found
                .get(2)
                .is_some_and(|offset| self.is_vtable(offset.as_str()))
        {
            state.reader.vtables.insert(found[1].to_owned());
            return Ok(true);
        }
        Ok(false)
    }

    /// One statement of an inlined read: a field of the reader, a load from its buffer, the
    /// seek moved past it, or the loaded byte merged into a wider register.
    pub(super) fn inlined(&self, line: &str, state: &mut State) -> Result<bool, Refusal> {
        if self.vtable(line, state)? {
            return Ok(true);
        }
        let shapes = &self.shapes.inlined;
        if let Some(found) = shapes.field_load.captures(line) {
            let field = match (found.get(2), found.get(3)) {
                (Some(offset), _) => self.reader_field(offset.as_str()),
                (None, Some(name)) => Some(name.as_str()).and_then(|name| {
                    ["mBuffer", "mSeekPt", "mBufsiz"]
                        .into_iter()
                        .find(|known| *known == name)
                }),
                (None, None) => None,
            };
            let target = found[1].to_owned();
            match field {
                Some("mBuffer") => state.reader.buffers.insert(target),
                Some("mBufsiz") => state.reader.sizes.insert(target),
                Some(_) => false,
                None => return Err(format!("`{line}`: a field of the reader it does not know")),
            };
            return Ok(true);
        }
        let load = if let Some(found) = shapes.load_index.captures(line) {
            let ty = found.get(1).map(|ty| ty.as_str().to_owned());
            Some((ty, found[2].to_owned(), found[3].to_owned()))
        } else {
            shapes.load_cast.captures(line).map(|found| {
                (
                    Some(found[3].to_owned()),
                    found[2].to_owned(),
                    found[4].to_owned(),
                )
            })
        };
        if let Some((ty, temp, base)) = load {
            if !self.is_buffer(&base, state) {
                return Err(format!(
                    "`{line}`: a load from something other than the buffer"
                ));
            }
            let ty = ty.or_else(|| state.locals.get(&temp).cloned());
            let (kind, width) = ty
                .as_deref()
                .and_then(scalar)
                .ok_or_else(|| format!("`{line}`: a load of a type it does not know"))?;
            if state.reader.pending.is_some() {
                return Err(format!("`{line}`: a second load before the seek moves"));
            }
            state.temps.insert(temp.clone(), state.out.len());
            state.out.push(Read {
                name: temp,
                kind,
                offset: None,
            });
            state.reader.pending = Some(width);
            return Ok(true);
        }
        if let Some(found) = shapes.advance.captures(line) {
            let width = found[1].parse().ok();
            if state.reader.pending.is_none() || state.reader.pending != width {
                return Err(format!("`{line}`: a seek no load explains"));
            }
            state.reader.pending = None;
            return Ok(true);
        }
        if let Some(found) = shapes.merge.captures(line)
            && let Some(index) = state.temps.get(&found[2]).copied()
            && state
                .out
                .get(index)
                .is_some_and(|read| read.kind == Kind::U8)
        {
            state.temps.insert(found[1].to_owned(), index);
            return Ok(true);
        }
        Ok(false)
    }

    /// An inlined read's check of the seek against the buffer's size: its fast path is
    /// interpreted, its `refill` path skipped.
    pub(super) fn fast_path(
        &self,
        frame: &Frame,
        block: &Block<'_>,
        state: &mut State,
        depth: usize,
    ) -> Result<bool, Refusal> {
        let Some(found) = self.shapes.inlined.check.captures(block.head) else {
            return Ok(false);
        };
        if !self.is_size(&found[3], state) {
            return Ok(false);
        }
        let otherwise = match block.next.first() {
            Some(Stmt::Block { head, body, .. }) if head.starts_with("else") => {
                Some((head, body.as_slice()))
            }
            _ => None,
        };
        let refills = |stmts: &[Stmt]| {
            let mut lines = Vec::new();
            collect_lines(stmts, &mut lines);
            lines.iter().any(|line| line.contains(".refill()"))
        };
        let fast = if &found[2] == "<" {
            if let Some((head, body)) = otherwise {
                if !refills(body) {
                    return Err(format!("`{}`: an else that does not refill", block.head));
                }
                state.skip = Some(head.clone());
            }
            block.body
        } else {
            let Some((head, body)) = otherwise.filter(|_| refills(block.body)) else {
                return Err(format!(
                    "`{}`: an inlined read without its fast path",
                    block.head
                ));
            };
            state.skip = Some(head.clone());
            body
        };
        let skip = state.skip.take();
        self.block(frame, fast, state, depth)?;
        state.skip = skip;
        Ok(true)
    }

    /// `if (c) { … } else { … }` whose branches read the same values: the condition does not
    /// change the layout.
    pub(super) fn alike(
        &self,
        frame: &Frame,
        block: &Block<'_>,
        state: &mut State,
        depth: usize,
    ) -> Result<bool, Refusal> {
        let Some(Stmt::Block { head, body, .. }) = block.next.first() else {
            return Ok(false);
        };
        if !block.head.starts_with("if (") || head.trim() != "else" {
            return Ok(false);
        }
        let mut then = state.clone();
        self.block(frame, block.body, &mut then, depth)?;
        let mut other = state.clone();
        self.block(frame, body, &mut other, depth)?;
        if then.out != other.out {
            return Err(format!("`{}`: branches that read differently", block.head));
        }
        *state = then;
        state.skip = Some(head.clone());
        Ok(true)
    }

    /// `do { … t[i] = …; i += 1u; } while (i < pData->mNum);` after `mNum` is read: a list
    /// counted by that member.
    pub(super) fn member_counted(
        &self,
        frame: &Frame,
        bound: &str,
        body: &[Stmt],
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let count = self.place(frame, bound)?;
        let index = state.out.len().checked_sub(1);
        let last = index.and_then(|index| state.out.get(index));
        let Some(index) = index
            .filter(|_| last.is_some_and(|read| read.name == count.name && read.kind == Kind::U32))
        else {
            return Err(format!(
                "a loop bounded by `{bound}`, which is not the read before it"
            ));
        };
        let mut sub = State {
            held: state.held.clone(),
            aliases: state.aliases.clone(),
            locals: state.locals.clone(),
            reader: state.reader.clone(),
            ..State::default()
        };
        self.block(frame, body, &mut sub, depth + 1)?;
        if sub.out.is_empty() || sub.reader.pending.is_some() {
            return Err(format!(
                "a loop bounded by `{bound}` that reads no whole value"
            ));
        }
        let count = &state.out[index];
        state.out[index] = Read {
            name: count.name.clone(),
            kind: Kind::List {
                element: frame.class.clone(),
                fields: sub.out,
            },
            offset: count.offset,
        };
        Ok(())
    }
}

/// Whether `line` names `word` as a whole word.
fn names_word(line: &str, word: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(word).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + word.len()..].chars().next();
        !before.is_some_and(is_word) && !after.is_some_and(is_word)
    })
}
