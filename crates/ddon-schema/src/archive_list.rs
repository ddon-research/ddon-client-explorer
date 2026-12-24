//! rArchiveListArray (`.ala`): one of the lists that name, for each archive tag, the archive's
//! path and the resources it holds.
//!
//! `rArchiveListArray::load` (`rArchiveListArray.h`, `rArchiveListTag.h`) reads the whole file
//! as `stHeader`, refuses a `Version` other than `DATA_VERSION` (11), and turns each tag's
//! `mpArcPath` and `mpNodeArray` into pointers from the file's start. `stHeader` is `Version`,
//! `MagicNo`, `ConvHash` (`u32` each), `TagNum` and `TargetTagNo` (`u16` each), then `TagNum`
//! `cArchiveListTag`s: `mpArcPath`, `mTagId`, `mGroup`, `mType`, `mNodeNum` and
//! `mpNodeArray`, 0x18 bytes on the PC (0x20 on the PS4, its pointers 8 bytes wide). A tag's
//! list is the file `convTargetTagtNo` names: `mTagId & SPLIT_MASK` (127), and a name's tag is
//! its jamcrc (`convTagId`).
//!
//! After the tags, the paths (each to its NUL) and the node arrays (`mNodeNum`
//! `cArchiveListNode`s each: `mSearchId`, `mTagId`, `mResId` and `mpDbgResData`, which the
//! load sets to null; 0x18 bytes in both layouts) are kept as blocks in file order, each tag's
//! offsets relative to the first. The blocks the tags point to cover the data with no gap or
//! overlap; a file whose do not is refused. The PS4 layout is the PC image widened by
//! `crate::pc32`'s rArchiveListArray rules, and a PS4 file is read through the PC image it
//! narrows to.

use crate::core::model;
use crate::core::{
    FieldTable, JAMCRC, Ps4Route, ReadContext, RelBounds, RelOffset, Rest, count, position,
    refused, resource,
};
use crate::pc32::tables::ARCHIVE_LIST;
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, binrw};

/// `stHeader` up to `Tag`: `HEADER_SIZE`.
const HEADER: u64 = 0x10;
/// `sizeof(cArchiveListTag)` in the PC layout.
const TAG: u64 = 0x18;
/// `sizeof(cArchiveListNode)` in the file.
const NODE: u64 = 0x18;
/// `rArchiveListArray::SPLIT_MASK`.
pub const SPLIT_MASK: u32 = 127;

/// An archive list file: the version that selects its layout.
#[resource(
    class = "rArchiveListArray",
    ext = "ala",
    ps4 = Ps4Route::ViaPc(&ARCHIVE_LIST),
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "stHeader", layout = "pc", version = "Version")]
pub enum ArchiveListArray {
    /// `rArchiveListArray::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 11u32)]
    V11(#[brw(args_raw = ctx)] ArchiveList),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl ArchiveListArray {
    /// The list, `None` for a version with no layout.
    pub const fn list(&self) -> Option<&ArchiveList> {
        match self {
            Self::V11(list) => Some(list),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 11's `stHeader` after `Version`, its tags, and the data the tags point into.
#[derive(FieldTable)]
#[field_table(record = "stHeader", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveList {
    #[field(name = "MagicNo", member_offset = 4)]
    pub magic_no: u32,
    #[field(name = "ConvHash", member_offset = 8)]
    pub conv_hash: u32,
    #[field(name = "TagNum", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(tags.len(), "TagNum"))]
    tag_num: u16,
    #[field(name = "TargetTagNo", member_offset = 0xe)]
    pub target_tag_no: u16,
    #[field(
        name = "Tag",
        kind = "cArchiveListTag[TagNum]",
        member_offset = 0x10,
        elements
    )]
    #[br(count = tag_num, args { inner: bounds(ctx, tag_num.into(), None) })]
    #[bw(args_raw = bounds(ctx, tags.len(), Some(blocks_length(data))))]
    pub tags: Vec<ArchiveListTag>,
    /// The paths and node arrays after the tags, in file order.
    #[field(name = "data", kind = "ListBlock[]")]
    #[br(parse_with = read_blocks, args(&tags))]
    #[bw(write_with = write_blocks, args(tags))]
    pub data: Vec<ListBlock>,
}

/// A block of the data after the tags.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListBlock {
    /// A tag's `mpArcPath`: its string, written to its NUL.
    Path(Text),
    /// A tag's `mpNodeArray`: its `mNodeNum` nodes.
    Nodes(Vec<ArchiveListNode>),
}

impl ListBlock {
    /// Its bytes in the file.
    fn length(&self) -> u64 {
        match self {
            Self::Path(path) => crate::wide(path.as_bytes().len()).saturating_add(1),
            Self::Nodes(nodes) => crate::wide(nodes.len()).saturating_mul(NODE),
        }
    }
}

/// `cArchiveListNode` (`rArchiveListTag.h`): a resource of a tag's archive.
#[derive(FieldTable)]
#[field_table(record = "cArchiveListNode")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchiveListNode {
    #[field(name = "mSearchId", member_offset = 0)]
    pub search_id: u32,
    #[field(name = "mTagId", member_offset = 4)]
    pub tag_id: u32,
    #[field(name = "mResId", member_offset = 8)]
    pub res_id: u64,
    /// `mpDbgResData` as the file holds it: the load sets it to null.
    #[field(name = "mpDbgResData", member_offset = 0x10)]
    pub dbg_res_data: u64,
}

/// The refusal of data after the tags that their blocks do not cover exactly.
pub const BLOCKS: Error = Error::Invalid {
    what: "the data after the tags",
    why: "the paths and node arrays the tags point to leave a gap or overlap in it",
};

/// The refusal of a path with no NUL before the end of the file.
const UNTERMINATED: Error = Error::Invalid {
    what: "mpArcPath",
    why: "no NUL ends its string before the end of the file",
};

/// The bytes `blocks` take.
fn blocks_length(blocks: &[ListBlock]) -> usize {
    let length = blocks
        .iter()
        .map(ListBlock::length)
        .fold(0u64, u64::saturating_add);
    usize::try_from(length).unwrap_or(usize::MAX)
}

/// A block a tag points to: its offset in the data, and its kind and length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Span {
    offset: u64,
    kind: SpanKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SpanKind {
    /// A node array of this many nodes.
    Nodes(u32),
    /// A path, its length found in the data.
    Path,
}

/// The blocks `tags` point to, in file order, each once. A node array of no node is no
/// block; one of some nodes at a null pointer is refused.
fn spans(tags: &[ArchiveListTag]) -> Result<Vec<Span>, Error> {
    let mut spans = Vec::new();
    for tag in tags {
        if let Some(offset) = tag.arc_path.0 {
            spans.push(Span {
                offset: offset.into(),
                kind: SpanKind::Path,
            });
        }
        match (tag.node_array.0, tag.node_num) {
            (_, 0) => {}
            (Some(offset), nodes) => spans.push(Span {
                offset: offset.into(),
                kind: SpanKind::Nodes(nodes),
            }),
            (None, _) => {
                return Err(Error::Invalid {
                    what: "mpNodeArray",
                    why: "a null pointer with nodes",
                });
            }
        }
    }
    spans.sort_unstable();
    spans.dedup();
    Ok(spans)
}

#[binrw::parser(reader, endian)]
fn read_blocks(tags: &[ArchiveListTag]) -> BinResult<Vec<ListBlock>> {
    let start = position(reader)?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(binrw::Error::Io)?;
    let spans = spans(tags).map_err(|error| refused(start, error))?;
    let mut blocks = Vec::with_capacity(spans.len());
    let mut at = 0u64;
    for span in spans {
        if span.offset != at {
            return Err(refused(start.saturating_add(at), BLOCKS));
        }
        let from = usize::try_from(at).unwrap_or(usize::MAX);
        let rest = bytes.get(from..).unwrap_or_default();
        let block = match span.kind {
            SpanKind::Path => {
                let nul = rest
                    .iter()
                    .position(|byte| *byte == 0)
                    .ok_or_else(|| refused(start.saturating_add(at), UNTERMINATED))?;
                ListBlock::Path(Text::from(&rest[..nul]))
            }
            SpanKind::Nodes(nodes) => {
                let mut cursor = std::io::Cursor::new(rest);
                let nodes = (0..nodes)
                    .map(|_| ArchiveListNode::read_options(&mut cursor, endian, ()))
                    .collect::<BinResult<Vec<_>>>()
                    .map_err(|_| refused(start.saturating_add(at), BLOCKS))?;
                ListBlock::Nodes(nodes)
            }
        };
        at = at.saturating_add(block.length());
        blocks.push(block);
    }
    if at != crate::wide(bytes.len()) {
        return Err(refused(start.saturating_add(at), BLOCKS));
    }
    Ok(blocks)
}

#[binrw::writer(writer, endian)]
fn write_blocks(blocks: &Vec<ListBlock>, tags: &Vec<ArchiveListTag>) -> BinResult<()> {
    let pos = position(writer)?;
    let spans = spans(tags).map_err(|error| refused(pos, error))?;
    let mut at = 0u64;
    let mut wanted = spans.iter();
    for block in blocks {
        let kind = match block {
            ListBlock::Path(path) if !path.as_bytes().contains(&0) => SpanKind::Path,
            ListBlock::Path(_) => return Err(refused(pos, UNTERMINATED)),
            ListBlock::Nodes(nodes) => {
                SpanKind::Nodes(u32::try_from(nodes.len()).unwrap_or(u32::MAX))
            }
        };
        if wanted.next() != Some(&Span { offset: at, kind }) {
            return Err(refused(pos, BLOCKS));
        }
        match block {
            ListBlock::Path(path) => {
                writer
                    .write_all(path.as_bytes())
                    .map_err(binrw::Error::Io)?;
                writer.write_all(&[0]).map_err(binrw::Error::Io)?;
            }
            ListBlock::Nodes(nodes) => {
                for node in nodes {
                    node.write_options(writer, endian, ())?;
                }
            }
        }
        at = at.saturating_add(block.length());
    }
    if wanted.next().is_some() {
        return Err(refused(pos, BLOCKS));
    }
    Ok(())
}

/// `cArchiveListTag` (`rArchiveListTag.h`): an archive's tag.
#[derive(FieldTable)]
#[field_table(record = "cArchiveListTag", layout = "pc")]
#[binrw]
#[brw(little, import_raw(bounds: RelBounds))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchiveListTag {
    /// `mpArcPath`: the archive's path's offset in bytes from the first of
    /// [`ArchiveList::data`].
    #[field(name = "mpArcPath", member_offset = 0)]
    #[brw(args_raw = RelBounds { what: "mpArcPath", ..bounds })]
    pub arc_path: RelOffset,
    #[field(name = "mTagId", member_offset = 8)]
    pub tag_id: u32,
    #[field(name = "mGroup", member_offset = 0xc)]
    pub group: u32,
    /// `mType`.
    #[field(name = "mType", member_offset = 0x10)]
    pub kind: u32,
    #[field(name = "mNodeNum", member_offset = 0x14)]
    pub node_num: u32,
    /// `mpNodeArray`: the `cArchiveListNode`s' offset in bytes from the first of
    /// [`ArchiveList::data`].
    #[field(name = "mpNodeArray", member_offset = 0x18)]
    #[brw(args_raw = RelBounds { what: "mpNodeArray", ..bounds })]
    pub node_array: RelOffset,
}

impl ArchiveList {
    /// The tag whose `mTagId` is `tag_id` (`rArchiveListArray::searchListTag`), `None` when no
    /// tag has it.
    pub fn tag(&self, tag_id: u32) -> Option<&ArchiveListTag> {
        self.tags.iter().find(|tag| tag.tag_id == tag_id)
    }

    /// The block that starts `offset` bytes into the data, `None` where none does.
    fn block_at(&self, offset: u32) -> Option<&ListBlock> {
        let mut at = 0u64;
        self.data.iter().find(|block| {
            let here = at;
            at = at.saturating_add(block.length());
            here == u64::from(offset)
        })
    }

    /// `tag`'s archive path: the path its `mpArcPath` points to; `None` for a null
    /// `mpArcPath` or one that points to no path.
    pub fn arc_path(&self, tag: &ArchiveListTag) -> Option<&Text> {
        match self.block_at(tag.arc_path.0?)? {
            ListBlock::Path(path) => Some(path),
            ListBlock::Nodes(_) => None,
        }
    }

    /// `tag`'s nodes: the node array its `mpNodeArray` points to; empty for a tag of no node.
    pub fn nodes(&self, tag: &ArchiveListTag) -> &[ArchiveListNode] {
        match tag.node_array.0.and_then(|offset| self.block_at(offset)) {
            Some(ListBlock::Nodes(nodes)) => nodes,
            _ => &[],
        }
    }
}

/// The list file a tag lies in (`rArchiveListArray::convTargetTagtNo`).
pub const fn target_tag_no(tag_id: u32) -> u32 {
    tag_id & SPLIT_MASK
}

/// The tag of an archive `name` (`rArchiveListArray::convTagId`): its jamcrc, 0 for an empty
/// name.
pub fn tag_id(name: &str) -> u32 {
    if name.is_empty() {
        0
    } else {
        JAMCRC.checksum(name.as_bytes())
    }
}

/// Where the data after `tags` tags lies: after them, `length` bytes when it is known (on
/// write) or to the end of the file.
fn bounds(ctx: ReadContext, tags: usize, length: Option<usize>) -> RelBounds {
    let start = HEADER.saturating_add(crate::wide(tags).saturating_mul(TAG));
    RelBounds::new(
        ctx,
        start,
        length.map(|length| start.saturating_add(crate::wide(length))),
        "an offset",
    )
}
