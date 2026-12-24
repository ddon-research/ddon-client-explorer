//! rGUIMessage (`.gmd`): a package of the game's text, its messages and the named keys that
//! find them, 6,840 loose files on the PC client.
//!
//! `rGUIMessage::load` (its types in `rGUIMessage.h`) reads, through an `MtDataReader`:
//!
//! 1. the header, 0x28 bytes: the magic `GMD\0`, `mVersion` (0x10302 in the season 2 build),
//!    `mLanguageId`, `mUpdateTime` (`u64`), `mIndexNum`, `mMessageNum`,
//!    `mIndexNameBufferSize`, `mBufferSize` and the package name's length;
//! 2. the package name and its NUL;
//! 3. with `mIndexNum` non-zero, `mIndexNum` `INDEX` records and the 256 `HASH_TABLE_NODE`s
//!    (`MAX_HASH`);
//! 4. the key names (`mIndexNameBufferSize` bytes), then the messages (`mBufferSize` bytes),
//!    `mMessageNum` NUL-terminated strings that `mpMessage` points to.
//!
//! `INDEX` holds a name offset (`size_t`) and a link (`size_t`), and a hash node one `size_t`:
//! the PS4's `INDEX` is 32 bytes with `padding` at 0xc, the PC's 20 bytes without it, each
//! `size_t` a `u32`. A link or node is an entry's place in the index array, 0 for none and -1
//! for entry 0 (the load compares it with `static_cast<size_t>(-1)`), so it is carried signed.
//!
//! The model keeps each key's name with its entry, so the writer lays the names out in the
//! entries' order and computes each name's offset and both buffer sizes; a file whose names
//! are laid out otherwise, or whose message buffer holds more than its messages, is refused.
//! A key's hashes, its flag, its link and the hash table derive from the names (`keys`): a
//! document may leave them out for the writer to compute, and those it gives are checked.
//! The strings are kept as their bytes (UTF-8 where they are, code page 932 otherwise).

use crate::core::model;
use crate::core::{
    FieldTable, Ps4Route, Ps4Zeros, ReadContext, Rest, SignedWord, Word, bit_field, count,
    position, refused, resource, stream_end,
};
use crate::{Error, Text};
use binrw::{BinResult, BinWrite, binrw};

mod keys;

/// `rGUIMessage::MAX_HASH`: the hash table's buckets.
pub const MAX_HASH: usize = 256;

/// A message package file: the magic, then the version that selects its layout.
#[resource(
    class = "rGUIMessage",
    ext = "gmd",
    magic = 0x0044_4d47_u32,
    ps4 = Ps4Route::Direct,
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "header", version = "mVersion")]
pub enum GuiMessage {
    /// `rGUIMessage::VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x0001_0302_u32)]
    V10302(#[brw(args_raw = ctx)] Package),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x10302's package: its header's own fields, its keys and its messages.
#[derive(FieldTable)]
#[field_table(record = "header")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// `mLanguageId`.
    #[field(name = "mLanguageId")]
    pub language_id: u32,
    /// `mUpdateTime`.
    #[field(name = "mUpdateTime")]
    pub update_time: u64,
    #[field(name = "mIndexNum")]
    #[br(temp)]
    #[bw(try_calc = count(indices.len(), "mIndexNum"))]
    index_num: u32,
    #[field(name = "mMessageNum")]
    #[br(temp)]
    #[bw(try_calc = count(messages.len(), "mMessageNum"))]
    message_num: u32,
    #[field(name = "mIndexNameBufferSize")]
    #[br(temp)]
    #[bw(try_calc = strings_size(indices.iter().map(|index| &index.name), "mIndexNameBufferSize"))]
    index_name_buffer_size: u32,
    #[field(name = "mBufferSize")]
    #[br(temp)]
    #[bw(try_calc = strings_size(messages.iter(), "mBufferSize"))]
    buffer_size: u32,
    #[field(name = "package name length")]
    #[br(temp)]
    #[bw(try_calc = count(package_name.as_bytes().len(), "the package name's length"))]
    package_name_length: u32,
    /// `mPackageName`.
    #[field(name = "mPackageName", kind = "string")]
    #[br(parse_with = read_package_name, args(package_name_length))]
    pub package_name: Text,
    #[field(
        name = "mpIndex",
        kind = "INDEX[mIndexNum]",
        elements = "IndexEntry, HashNode"
    )]
    #[br(temp, count = index_num, args { inner: ctx })]
    #[bw(ignore)]
    entries: Vec<IndexEntry>,
    /// `mpHashTable`'s nodes as the file holds them: [`MAX_HASH`] of them when there is a key,
    /// none otherwise (the load reads the table only with `mIndexNum` non-zero). Left out, the
    /// writer computes it with the keys' links.
    #[field(name = "mpHashTable", kind = "HASH_TABLE_NODE[256]")]
    #[br(
        count = if index_num == 0 { 0 } else { MAX_HASH },
        args { inner: ctx },
        map = |table: Vec<HashNode>| Some(table)
    )]
    #[bw(write_with = write_keys, args(ctx, indices, messages.len()))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash_table: Option<Vec<HashNode>>,
    /// `mpIndex`, the named keys, each with its name from the name buffer.
    #[field(name = "mpIndexNameBuffer", kind = "u8[mIndexNameBufferSize]")]
    #[br(parse_with = read_indices, args(entries, index_name_buffer_size))]
    #[bw(write_with = write_names)]
    pub indices: Vec<Index>,
    /// `mpMessage`: the messages, in order.
    #[field(name = "mpMessage", kind = "string[mMessageNum]")]
    #[br(parse_with = read_strings, args(message_num, buffer_size, "the messages"))]
    pub messages: Vec<Text>,
}

/// `rGUIMessage::INDEX`: one key. Its hashes, its flag and its link derive from the names: each
/// is computed when left out and checked when given.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Index {
    /// `index`, 31 bits: the message the key names, below the package's message count.
    pub index: u32,
    /// `isSameHashDiffName`, bit 31: another key of the bucket has both hashes under another
    /// name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_hash_different_name: Option<bool>,
    /// `hashA`: jamcrc over the name twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash_a: Option<u32>,
    /// `hashB`: jamcrc over the name three times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash_b: Option<u32>,
    /// The key, from the name buffer at the entry's `offset`.
    pub name: Text,
    /// `linkOffst`: the next entry of the same bucket, 0 for none, -1 for entry 0. Given with
    /// the hash table, or left out with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<i64>,
}

/// `rGUIMessage::INDEX` as the file holds it.
#[derive(FieldTable)]
#[field_table(record = "INDEX")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct IndexEntry {
    #[field(bits = "index:31, isSameHashDiffName:1", member_offset = 0)]
    bits: u32,
    #[field(name = "hashA", member_offset = 4)]
    hash_a: u32,
    #[field(name = "hashB", member_offset = 8)]
    hash_b: u32,
    #[field(name = "padding", kind = "u32", member_offset = 0xc)]
    #[brw(args_raw = ctx)]
    padding: Ps4Zeros<4>,
    #[field(name = "offset", member_offset = 0x10)]
    #[brw(args_raw = ctx)]
    offset: Word,
    #[field(name = "linkOffst", member_offset = 0x18)]
    #[brw(args_raw = ctx)]
    link: SignedWord,
}

/// `rGUIMessage::HASH_TABLE_NODE`: the first entry of a bucket, 0 for none, -1 for entry 0.
#[derive(FieldTable)]
#[field_table(record = "HASH_TABLE_NODE")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct HashNode {
    #[field(name = "offset", member_offset = 0)]
    #[brw(args_raw = ctx)]
    pub offset: SignedWord,
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// The bytes the strings take with their NULs, as a `u32` size field.
fn strings_size<'a>(
    texts: impl Iterator<Item = &'a Text>,
    what: &'static str,
) -> Result<u32, Error> {
    let size = texts.map(|text| text.as_bytes().len() + 1).sum();
    count(size, what)
}

/// The `size` bytes from the reader's place, refused as truncated past the stream's end.
fn sized<R: std::io::Read + std::io::Seek>(
    reader: &mut R,
    size: u32,
    what: &'static str,
) -> BinResult<(u64, Vec<u8>)> {
    let pos = position(reader)?;
    if pos.saturating_add(size.into()) > stream_end(reader)? {
        return Err(refused(pos, Error::Truncated { what, at: at(pos) }));
    }
    let mut bytes = vec![0; usize::try_from(size).unwrap_or(usize::MAX)];
    reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
    Ok((pos, bytes))
}

/// The package name: `len` bytes with no NUL among them, then its NUL.
#[binrw::parser(reader)]
fn read_package_name(len: u32) -> BinResult<Text> {
    let (pos, name) = sized(reader, len, "the package name")?;
    if name.contains(&0) {
        return Err(refused(
            pos,
            Error::Invalid {
                what: "the package name",
                why: "it holds a NUL before its length",
            },
        ));
    }
    let (nul_at, nul) = sized(reader, 1, "the package name's NUL")?;
    if nul != [0] {
        return Err(refused(
            nul_at,
            Error::NonZero {
                what: "the package name's NUL",
                at: at(nul_at),
            },
        ));
    }
    Ok(Text::from(name.as_slice()))
}

/// `count` NUL-terminated strings that fill the `size` bytes from the reader's place exactly.
#[binrw::parser(reader)]
fn read_strings(count: u32, size: u32, what: &'static str) -> BinResult<Vec<Text>> {
    let (pos, buffer) = sized(reader, size, what)?;
    let cap = usize::try_from(count)
        .unwrap_or(usize::MAX)
        .min(buffer.len());
    let mut texts = Vec::with_capacity(cap);
    let mut rest = buffer.as_slice();
    for _ in 0..count {
        let Some(end) = rest.iter().position(|byte| *byte == 0) else {
            let at_end = pos + u64::try_from(buffer.len() - rest.len()).unwrap_or(u64::MAX);
            return Err(refused(
                at_end,
                Error::Truncated {
                    what,
                    at: at(at_end),
                },
            ));
        };
        texts.push(Text::from(&rest[..end]));
        rest = &rest[end + 1..];
    }
    if rest.is_empty() {
        Ok(texts)
    } else {
        let from = pos + u64::try_from(buffer.len() - rest.len()).unwrap_or(u64::MAX);
        Err(refused(
            from,
            Error::Trailing {
                at: at(from),
                count: rest.len(),
            },
        ))
    }
}

/// The keys: each entry with its name, which must start where the previous one's NUL ends,
/// the name buffer holding the entries' names in order and nothing else.
#[binrw::parser(reader)]
fn read_indices(entries: Vec<IndexEntry>, size: u32) -> BinResult<Vec<Index>> {
    let names_at = position(reader)?;
    let names = read_strings(
        reader,
        binrw::Endian::Little,
        (
            count(entries.len(), "mIndexNum").map_err(|error| refused(names_at, error))?,
            size,
            "the key names",
        ),
    )?;
    let mut offset = 0u64;
    let mut indices = Vec::with_capacity(entries.len());
    for (entry, name) in entries.into_iter().zip(names) {
        if entry.offset.0 != offset {
            let name_at = names_at + offset;
            return Err(refused(
                name_at,
                Error::Unexpected {
                    what: "INDEX::offset",
                    at: at(name_at),
                    found: entry.offset.0,
                    expected: offset,
                },
            ));
        }
        offset += u64::try_from(name.as_bytes().len()).unwrap_or(u64::MAX) + 1;
        indices.push(Index {
            index: bit_field(entry.bits, 0, 31),
            same_hash_different_name: Some(bit_field::<u32>(entry.bits, 31, 1) != 0),
            hash_a: Some(entry.hash_a),
            hash_b: Some(entry.hash_b),
            name,
            link: Some(entry.link.0),
        });
    }
    Ok(indices)
}

/// The key names, each with its NUL, in the keys' order.
#[binrw::writer(writer, endian)]
fn write_names(indices: &Vec<Index>) -> BinResult<()> {
    for index in indices {
        index.name.write_options(writer, endian, ())?;
    }
    Ok(())
}

/// The keys' `INDEX` records, then the hash table's nodes, their derived fields computed or
/// checked against the names.
#[binrw::writer(writer, endian)]
#[expect(
    clippy::ref_option,
    reason = "binrw's writer takes the field by reference"
)]
fn write_keys(
    hash_table: &Option<Vec<HashNode>>,
    ctx: ReadContext,
    indices: &[Index],
    messages: usize,
) -> BinResult<()> {
    let pos = position(writer)?;
    let keys = keys::keys(indices, hash_table.as_deref(), messages)
        .map_err(|error| refused(pos, error))?;
    for entry in &keys.entries {
        entry.write_options(writer, endian, ctx)?;
    }
    for node in &keys.table {
        node.write_options(writer, endian, ctx)?;
    }
    Ok(())
}
