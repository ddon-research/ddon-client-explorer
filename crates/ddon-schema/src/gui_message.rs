//! rGUIMessage (`.gmd`): a package of the game's text, its messages and the named keys that
//! find them, 6,840 loose files on the PC client.
//!
//! `rGUIMessage::load` (`recompilation/src/XFramework/rGUIMessage.cpp:42`, its types in
//! `rGUIMessage.h` from DWARF) reads, through an `MtDataReader`:
//!
//! 1. the header, 0x28 bytes: the magic `GMD\0`, `mVersion` (the load refuses another than
//!    `VERSION`, 0x10302), `mLanguageId`, `mUpdateTime` (`u64`), `mIndexNum`, `mMessageNum`,
//!    `mIndexNameBufferSize`, `mBufferSize` and the package name's length;
//! 2. the package name and its NUL;
//! 3. with `mIndexNum` non-zero, `mIndexNum` `INDEX` records and the 256 `HASH_TABLE_NODE`s
//!    (`MAX_HASH`);
//! 4. the key names (`mIndexNameBufferSize` bytes), then the messages (`mBufferSize` bytes),
//!    `mMessageNum` NUL-terminated strings that `mpMessage` points to.
//!
//! `INDEX` holds a name offset (`size_t`) and a link (`size_t`), and a hash node one `size_t`:
//! the PS4's `INDEX` is 32 bytes with `padding` at 0xc (DWARF), the PC's 20 bytes without it,
//! each `size_t` a `u32`. A link or node is an entry's place in the index array, 0 for none and -1 for
//! entry 0 (the load compares it with `static_cast<size_t>(-1)`), so it is carried signed.
//!
//! The model keeps each key's name with its entry, so the writer lays the names out in the
//! entries' order and computes each name's offset and both buffer sizes; a file whose names
//! are laid out otherwise, or whose message buffer holds more than its messages, is refused.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, Text, expect, wide};
use serde::{Deserialize, Serialize};

/// The header's magic, `GMD\0`.
pub const MAGIC: u32 = 0x0044_4d47;
/// `rGUIMessage::VERSION`.
pub const VERSION: u32 = 0x0001_0302;
/// `rGUIMessage::MAX_HASH`: the hash table's buckets.
pub const MAX_HASH: usize = 256;
/// `INDEX::index`'s 31 bits.
const INDEX_BITS: u32 = 0x7fff_ffff;

/// A package: its header's own fields, its keys and its messages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuiMessage {
    /// `mLanguageId`.
    pub language_id: u32,
    /// `mUpdateTime`.
    pub update_time: u64,
    /// `mPackageName`.
    pub package_name: Text,
    /// `mpIndex`, the named keys.
    pub indices: Vec<Index>,
    /// `mpHashTable`'s nodes as the file holds them: [`MAX_HASH`] of them when there is a key,
    /// none otherwise (the load reads the table only with `mIndexNum` non-zero).
    pub hash_table: Vec<i64>,
    /// `mpMessage`: the messages, in order.
    pub messages: Vec<Text>,
}

/// `rGUIMessage::INDEX`: one key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    /// `index`, 31 bits: the message the key names.
    pub index: u32,
    /// `isSameHashDiffName`, bit 31.
    pub same_hash_different_name: bool,
    /// `hashA`.
    pub hash_a: u32,
    /// `hashB`.
    pub hash_b: u32,
    /// The key, from the name buffer at `offset`.
    pub name: Text,
    /// `linkOffst`: the next entry of the same bucket, 0 for none, -1 for entry 0.
    pub link: i64,
}

/// The header's counts and sizes, which the writer computes.
struct Counts {
    indices: usize,
    messages: usize,
    names_size: usize,
    buffer_size: usize,
    package_length: usize,
}

impl GuiMessage {
    /// Reads a `.gmd` file in `layout`.
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("the version")?;
        expect("the version", 4, version.into(), VERSION.into())?;
        let language_id = reader.u32("mLanguageId")?;
        let update_time = reader.u64("mUpdateTime")?;
        let counts = Counts {
            indices: count(reader.u32("mIndexNum")?),
            messages: count(reader.u32("mMessageNum")?),
            names_size: count(reader.u32("mIndexNameBufferSize")?),
            buffer_size: count(reader.u32("mBufferSize")?),
            package_length: count(reader.u32("the package name's length")?),
        };
        let package_name = reader.take(counts.package_length, "the package name")?;
        reader.zeros(1, "the package name's NUL")?;
        if package_name.contains(&0) {
            return Err(Error::Invalid {
                what: "the package name",
                why: "it holds a NUL before its length",
            });
        }
        let mut entries = Vec::new();
        let mut hash_table = Vec::new();
        if counts.indices != 0 {
            for _ in 0..counts.indices {
                entries.push(read_index(&mut reader, layout)?);
            }
            for _ in 0..MAX_HASH {
                hash_table.push(reader.signed_word(layout, "a hash table node")?);
            }
        }
        let names_at = reader.at();
        let names = reader.take(counts.names_size, "the key names")?;
        let indices = names_of(entries, names, names_at)?;
        let buffer_at = reader.at();
        let buffer = reader.take(counts.buffer_size, "the messages")?;
        let messages = strings(buffer, counts.messages, buffer_at, "the messages")?;
        reader.finish()?;
        Ok(Self {
            language_id,
            update_time,
            package_name: Text::from(package_name),
            indices,
            hash_table,
            messages,
        })
    }

    /// Writes the package in `layout`, its counts, sizes and name offsets computed.
    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        let expected = if self.indices.is_empty() { 0 } else { MAX_HASH };
        if self.hash_table.len() != expected {
            return Err(Error::Invalid {
                what: "the hash table",
                why: "it has 256 nodes when there is a key and none otherwise",
            });
        }
        let names_size: usize = self
            .indices
            .iter()
            .map(|i| i.name.as_bytes().len() + 1)
            .sum();
        let buffer_size: usize = self.messages.iter().map(|m| m.as_bytes().len() + 1).sum();
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(self.language_id);
        writer.u64(self.update_time);
        writer.u32(Writer::len32(self.indices.len(), "mIndexNum")?);
        writer.u32(Writer::len32(self.messages.len(), "mMessageNum")?);
        writer.u32(Writer::len32(names_size, "mIndexNameBufferSize")?);
        writer.u32(Writer::len32(buffer_size, "mBufferSize")?);
        let package = self.package_name.as_bytes();
        writer.u32(Writer::len32(package.len(), "the package name's length")?);
        writer.cstring(package, "the package name")?;
        let mut offset = 0;
        for index in &self.indices {
            if index.index > INDEX_BITS {
                return Err(Error::Overflow {
                    what: "INDEX::index",
                });
            }
            let same = u32::from(index.same_hash_different_name) << 31;
            writer.u32(index.index | same);
            writer.u32(index.hash_a);
            writer.u32(index.hash_b);
            if layout == Layout::Ps4 {
                writer.u32(0);
            }
            writer.word(wide(offset), layout, "INDEX::offset")?;
            writer.signed_word(index.link, layout, "INDEX::linkOffst")?;
            offset += index.name.as_bytes().len() + 1;
        }
        for node in &self.hash_table {
            writer.signed_word(*node, layout, "a hash table node")?;
        }
        for index in &self.indices {
            writer.cstring(index.name.as_bytes(), "a key name")?;
        }
        for message in &self.messages {
            writer.cstring(message.as_bytes(), "a message")?;
        }
        Ok(writer.bytes)
    }

    /// The field table of the header, `INDEX` and `HASH_TABLE_NODE` in `layout`.
    fn fields(layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width, member: Option<usize>| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: member,
        };
        let word = layout.pointer_width();
        let kind = match layout {
            Layout::Pc => "u32",
            Layout::Ps4 => "u64",
        };
        let signed = match layout {
            Layout::Pc => "s32",
            Layout::Ps4 => "s64",
        };
        // The PS4's `padding` word at 0xc moves the two words by four.
        let words_at = match layout {
            Layout::Pc => 0xc,
            Layout::Ps4 => 0x10,
        };
        let mut rows = vec![
            row("header", "magic", "u32", 0, 4, None),
            row("header", "mVersion", "u32", 4, 4, None),
            row("header", "mLanguageId", "u32", 8, 4, None),
            row("header", "mUpdateTime", "u64", 0xc, 8, None),
            row("header", "mIndexNum", "u32", 0x14, 4, None),
            row("header", "mMessageNum", "u32", 0x18, 4, None),
            row("header", "mIndexNameBufferSize", "u32", 0x1c, 4, None),
            row("header", "mBufferSize", "u32", 0x20, 4, None),
            row("header", "package name length", "u32", 0x24, 4, None),
            row("INDEX", "index", "u32 : 31", 0, 4, Some(0)),
            row("INDEX", "isSameHashDiffName", "u32 : 1", 0, 4, Some(0)),
            row("INDEX", "hashA", "u32", 4, 4, Some(4)),
            row("INDEX", "hashB", "u32", 8, 4, Some(8)),
        ];
        if layout == Layout::Ps4 {
            rows.push(row("INDEX", "padding", "u32", 0xc, 4, Some(0xc)));
        }
        rows.push(row("INDEX", "offset", kind, words_at, word, Some(0x10)));
        rows.push(row(
            "INDEX",
            "linkOffst",
            signed,
            words_at + word,
            word,
            Some(0x18),
        ));
        rows.push(row("HASH_TABLE_NODE", "offset", signed, 0, word, Some(0)));
        rows
    }
}

fn count(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// An `INDEX` with its name offset, which [`names_of`] resolves.
fn read_index(reader: &mut Reader<'_>, layout: Layout) -> Result<(Index, u64, usize), Error> {
    let bits = reader.u32("INDEX::index")?;
    let hash_a = reader.u32("INDEX::hashA")?;
    let hash_b = reader.u32("INDEX::hashB")?;
    if layout == Layout::Ps4 {
        reader.zeros(4, "INDEX::padding")?;
    }
    let at = reader.at();
    let offset = reader.word(layout, "INDEX::offset")?;
    let link = reader.signed_word(layout, "INDEX::linkOffst")?;
    let index = Index {
        index: bits & INDEX_BITS,
        same_hash_different_name: bits >> 31 != 0,
        hash_a,
        hash_b,
        name: Text::Utf8(String::new()),
        link,
    };
    Ok((index, offset, at))
}

/// Each entry's name, which must start where the previous one's NUL ends: the names buffer is
/// the entries' names in order and nothing else.
fn names_of(
    entries: Vec<(Index, u64, usize)>,
    names: &[u8],
    names_at: usize,
) -> Result<Vec<Index>, Error> {
    let texts = strings(names, entries.len(), names_at, "the key names")?;
    let mut offset = 0;
    let mut indices = Vec::with_capacity(entries.len());
    for ((mut index, found, at), name) in entries.into_iter().zip(texts) {
        expect("INDEX::offset", at, found, wide(offset))?;
        offset += name.as_bytes().len() + 1;
        index.name = name;
        indices.push(index);
    }
    Ok(indices)
}

/// `count` NUL-terminated strings that fill `buffer` exactly.
fn strings(
    buffer: &[u8],
    count: usize,
    buffer_at: usize,
    what: &'static str,
) -> Result<Vec<Text>, Error> {
    let mut reader = Reader::new(buffer);
    let mut texts = Vec::with_capacity(count.min(buffer.len()));
    for _ in 0..count {
        let text = reader
            .cstring(what)
            .map_err(|error| error.moved(buffer_at))?;
        texts.push(Text::from(text));
    }
    reader.finish().map_err(|error| error.moved(buffer_at))?;
    Ok(texts)
}

#[cfg(test)]
mod tests;

impl Resource for GuiMessage {
    const CLASS: &'static str = "rGUIMessage";
    const EXTENSION: &'static str = "gmd";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for GuiMessage {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
