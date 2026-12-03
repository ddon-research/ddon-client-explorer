//! A resource's own `load(MtStream&)` read as a framed file: an `MtDataReader` over the stream,
//! a `u32` magic and a `u32` or `u16` version the body compares with constants, then reads the
//! body makes into the resource's members, each recognized as a `loadData`'s are. The checks
//! may be nested `if`s around the reads (`if (r.readU32() == 0x494D51) { if (r.readU32() == 1)
//! {`), comparisons of temporaries or members read first (`if (magic == 0x544445)`), or one
//! early return (`if (magic != 0x726173u || version != DATA_VERSION) { return false; }`). A
//! framed body with a read the generator does not recognize is refused with the statement.
//!
//! A body that compares nothing is framed when it reads nothing but reads the generator
//! recognizes (`rAIPawnAutoMotionTbl::load`: two words it does not compare, then a list): each
//! read, the words it discards too, is data. Otherwise it is not framed.

use super::{Frame, Interpreter, Kind, Read, Refusal, State, Stmt, tree};
use regex::Regex;

/// The patterns of a framed load's own statements.
#[derive(Debug)]
pub(crate) struct Shapes {
    /// `(&r)->readU32()`: a call through the reader's address, written as `r.readU32()`.
    through_address: Regex,
    /// `u32 magic = r.readU32();`, `mMagic = r.readU32();`, `u32 version = r.readU16();`.
    header_read: Regex,
    /// `x == 0x494D51`, `r.readU32() == 1`, `version != DATA_VERSION`: one comparison.
    comparison: Regex,
    /// `MtDataReader r(in, 4096u);`, `MtSerializer sz(65536);`: the reader's construction.
    reader: Regex,
    /// `u32 magic;`: a word a header read may fill.
    word_local: Regex,
    /// `nDDOIO::readData(r, magic);` into such a word.
    word_read: Regex,
    /// `bool t2 = mpEditParam->load(r);`: a member's load whose result is kept.
    kept_load: Regex,
}

impl Shapes {
    pub(crate) fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            through_address: Regex::new(r"\(&(\w+)\)->")?,
            header_read: Regex::new(r"^(?:[\w:]+ )?([\w.>-]+) = \w+\.read(U32|U16)\(\);$")?,
            comparison: Regex::new(r"^([\w.>()-]+) (==|!=) (0x[0-9A-Fa-f]+|\d+|\w+)u?$")?,
            reader: Regex::new(r"^(?:MtDataReader|MtSerializer) \w+\(.*\);$")?,
            word_local: Regex::new(r"^u32 (\w+);$")?,
            word_read: Regex::new(r"^nDDOIO::readData\(\w+, (\w+)\);$")?,
            kept_load: Regex::new(r"^(?:bool|u32|s32) \w+ = (\w+)->load\((\w+)\);$")?,
        })
    }
}

/// A framed load's magic and version, when it compares them, and the reads after them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Framed {
    pub(crate) compared: Option<Compared>,
    pub(crate) fields: Vec<Read>,
}

/// The magic and version a framed load compares, and the version's width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Compared {
    pub(crate) magic: u32,
    pub(crate) version: u32,
    /// [`Kind::U32`] or [`Kind::U16`].
    pub(crate) version_kind: Kind,
}

/// The two header words: what holds each once read, its read's kind, and the constant each is
/// compared with.
#[derive(Debug, Default)]
struct Header {
    names: Vec<String>,
    kinds: Vec<Kind>,
    constants: [Option<u32>; 2],
    /// The `u32` locals declared so far, which a `readData` header read may fill.
    words: Vec<String>,
}

/// A direct `readU32()` or `readU16()` in a condition, the read and its kind.
const DIRECT: [(&str, Kind); 2] = [("readU32()", Kind::U32), ("readU16()", Kind::U16)];

impl Interpreter<'_> {
    /// The framed reads of `lines`, a resource's `load(MtStream&)`, in the resource's frame:
    /// `None` when the load compares no magic and version (a stub compares none), so the class
    /// is not framed.
    pub(crate) fn framed(
        &self,
        frame: &Frame,
        lines: &[String],
    ) -> Result<Option<Framed>, Refusal> {
        if lines.iter().any(|line| line.contains("DDON_STUB")) {
            return Ok(None);
        }
        let shapes = &self.shapes.framed;
        let lines: Vec<String> = lines
            .iter()
            .map(|line| {
                // A trailing comment (`// constant 6 from 0x67cb91`) is no part of the shape.
                let line = line
                    .split_once(" // ")
                    .map_or(line.as_str(), |(code, _)| code);
                let line = shapes.through_address.replace_all(line, "$1.");
                line.replace("(&r)", "r")
            })
            .collect();
        let mut header = Header::default();
        let body = self.strip(frame, &tree(&lines), &mut header);
        let compared = match (header.constants, header.kinds.as_slice()) {
            ([Some(magic), Some(version)], [Kind::U32, version_kind @ (Kind::U32 | Kind::U16)]) => {
                Some(Compared {
                    magic,
                    version,
                    version_kind: version_kind.clone(),
                })
            }
            ([None, None], []) => None,
            _ => return Ok(None),
        };
        let mut state = State::default();
        let read = body.and_then(|body| self.block(frame, &body, &mut state, 0));
        let pending = state.reader.pending.is_some();
        match (compared, read) {
            (Some(compared), Ok(())) if !pending => Ok(Some(Framed {
                compared: Some(compared),
                fields: state.out,
            })),
            (Some(_), Ok(())) => {
                Err("a load from the buffer that the seek never moves past".to_owned())
            }
            (Some(_), Err(refusal)) => Err(refusal),
            // A body that compares nothing is framed only when the generator reads all of it.
            (None, Ok(())) if !pending && !state.out.is_empty() => Ok(Some(Framed {
                compared: None,
                fields: state.out,
            })),
            (None, _) => Ok(None),
        }
    }

    /// The statements without the reader's construction, the header's reads and the checks of
    /// them, a check's block replaced by its statements.
    fn strip(
        &self,
        frame: &Frame,
        stmts: &[Stmt],
        header: &mut Header,
    ) -> Result<Vec<Stmt>, Refusal> {
        let shapes = &self.shapes.framed;
        let mut out = Vec::new();
        for stmt in stmts {
            match stmt {
                Stmt::Line(line) => {
                    if shapes.reader.is_match(line) {
                        continue;
                    }
                    if header.names.len() < 2
                        && let Some(found) = shapes.header_read.captures(line)
                    {
                        header.names.push(found[1].to_owned());
                        header.kinds.push(if &found[2] == "U16" {
                            Kind::U16
                        } else {
                            Kind::U32
                        });
                        continue;
                    }
                    if let Some(found) = shapes.word_local.captures(line) {
                        header.words.push(found[1].to_owned());
                    }
                    if header.names.len() < 2
                        && let Some(found) = shapes.word_read.captures(line)
                        && header.words.iter().any(|word| *word == found[1])
                    {
                        header.names.push(found[1].to_owned());
                        header.kinds.push(Kind::U32);
                        continue;
                    }
                    if let Some(found) = shapes.kept_load.captures(line) {
                        // `bool t2 = mpEditParam->load(r);`: the load, its result returned.
                        out.push(Stmt::Line(format!("{}->load({});", &found[1], &found[2])));
                        continue;
                    }
                    out.push(stmt.clone());
                }
                Stmt::Block { head, body, tail } => {
                    let condition = head
                        .strip_prefix("if (")
                        .and_then(|rest| rest.strip_suffix(") {"));
                    if head == "else" && returns_false(body) {
                        continue;
                    }
                    // `if (mpEditParam != nullptr) {`: a member the constructor allocates, which
                    // the load reads through.
                    let pointer = condition
                        .and_then(|condition| condition.strip_suffix(" != nullptr"))
                        .and_then(|name| self.source.member_of(&frame.class, name))
                        .is_some_and(|member| member.ty.ends_with('*') && member.dims.is_empty());
                    if pointer {
                        out.extend(self.strip(frame, body, header)?);
                        continue;
                    }
                    match condition.map(|condition| self.check(frame, condition, header)) {
                        Some(Some(Check::Equal)) => {
                            out.extend(self.strip(frame, body, header)?);
                        }
                        Some(Some(Check::Unequal)) if returns_false(body) => {}
                        _ => out.push(Stmt::Block {
                            head: head.clone(),
                            body: self.strip(frame, body, header)?,
                            tail: tail.clone(),
                        }),
                    }
                }
            }
        }
        Ok(out)
    }

    /// Whether `condition` checks the header, and how: each of its comparisons names a header
    /// word (a direct read is the next one) and a constant, which the header records. Equal
    /// comparisons joined by `&&` guard the reads; unequal ones joined by `||` return early.
    fn check(&self, frame: &Frame, condition: &str, header: &mut Header) -> Option<Check> {
        let shapes = &self.shapes.framed;
        let (parts, joined) = match (condition.contains(" || "), condition.contains(" && ")) {
            (true, false) => (
                condition.split(" || ").collect::<Vec<_>>(),
                Some(Check::Unequal),
            ),
            (false, true) => (condition.split(" && ").collect(), Some(Check::Equal)),
            (false, false) => (vec![condition], None),
            (true, true) => return None,
        };
        let mut found = Vec::new();
        for part in parts {
            let part = part.trim_start_matches('(').trim_end_matches(')');
            let captures = shapes.comparison.captures(part)?;
            let check = if &captures[2] == "==" {
                Check::Equal
            } else {
                Check::Unequal
            };
            if joined.is_some_and(|joined| joined != check) {
                return None;
            }
            found.push((captures, check));
        }
        let check = found.first().map(|(_, check)| *check)?;
        for (captures, _) in &found {
            self.record(frame, captures, header)?;
        }
        Some(check)
    }

    /// Records one comparison's constant against its header word.
    fn record(
        &self,
        frame: &Frame,
        captures: &regex::Captures<'_>,
        header: &mut Header,
    ) -> Option<()> {
        let subject = captures[1].rsplit('.').next().unwrap_or_default();
        let direct = DIRECT.iter().find(|(read, _)| *read == subject);
        let index = if let Some((read, kind)) = direct {
            if header.names.len() >= 2 {
                return None;
            }
            header.names.push((*read).to_owned());
            header.kinds.push(kind.clone());
            header.names.len() - 1
        } else {
            let name = &captures[1];
            header.names.iter().position(|held| held == name)?
        };
        let value = &captures[3];
        let constant = value
            .strip_prefix("0x")
            .map_or_else(
                || value.parse::<u32>().ok(),
                |hex| u32::from_str_radix(hex, 16).ok(),
            )
            .or_else(|| {
                let constant = self.source.constant(&frame.class, value)?;
                u32::try_from(constant).ok()
            })?;
        let slot = header.constants.get_mut(index)?;
        if slot.is_some() {
            return None;
        }
        *slot = Some(constant);
        Some(())
    }
}

/// How a condition checks the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Check {
    /// `if (magic == M) { … }`: the reads are inside.
    Equal,
    /// `if (magic != M || …) { return false; }`: the reads follow.
    Unequal,
}

/// Whether a block only returns false.
fn returns_false(body: &[Stmt]) -> bool {
    matches!(body, [Stmt::Line(line)] if line == "return false;")
}
