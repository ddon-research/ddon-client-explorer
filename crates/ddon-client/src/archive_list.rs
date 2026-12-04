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
//! The paths and the node arrays after the tags are kept as bytes, each offset into them
//! relative to their start. The PS4 layout is the PC image widened by [`crate::pc32`]'s
//! rArchiveListArray rules, and a PS4 file is read through the PC image it narrows to.

use crate::core::model;
use crate::core::{Ctx, FieldTable, JAMCRC, Ps4Route, RelBounds, RelOffset, Rest, count, resource};
use crate::pc32::tables::ARCHIVE_LIST;
use crate::{Error, Text};
use binrw::binrw;

/// `stHeader` up to `Tag`: `HEADER_SIZE`.
const HEADER: u64 = 0x10;
/// `sizeof(cArchiveListTag)` in the PC layout.
const TAG: u64 = 0x18;
/// `rArchiveListArray::SPLIT_MASK`.
pub const SPLIT_MASK: u32 = 127;

/// An archive list file: the version that selects its layout.
#[resource(
    class = "rArchiveListArray",
    ext = "ala",
    ps4 = Ps4Route::ViaPc(&ARCHIVE_LIST),
    season2 = V11,
    region = V11.data
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "stHeader", layout = "pc", version = "Version")]
pub enum ArchiveListArray {
    /// `rArchiveListArray::DATA_VERSION`, the version the season 2 build loads.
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
#[brw(little, import_raw(ctx: Ctx))]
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
    #[bw(args_raw = bounds(ctx, tags.len(), Some(data)))]
    pub tags: Vec<ArchiveListTag>,
    /// The paths and node arrays after the tags, to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

/// `cArchiveListTag` (`rArchiveListTag.h`): an archive's tag.
#[derive(FieldTable)]
#[field_table(record = "cArchiveListTag", layout = "pc")]
#[binrw]
#[brw(little, import_raw(bounds: RelBounds))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchiveListTag {
    /// `mpArcPath`: the archive's path's offset in [`ArchiveList::data`], a string to its NUL.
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
    /// `mpNodeArray`: the `cArchiveListNode`s' offset in [`ArchiveList::data`].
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

    /// `tag`'s archive path: the string at its `mpArcPath`, to its NUL; `None` for a null
    /// `mpArcPath`.
    pub fn arc_path(&self, tag: &ArchiveListTag) -> Result<Option<Text>, Error> {
        let Some(offset) = tag.arc_path.0 else {
            return Ok(None);
        };
        let unterminated = Error::Invalid {
            what: "mpArcPath",
            why: "no NUL ends its string before the end of the file",
        };
        let start = usize::try_from(offset).map_err(|_| Error::Overflow { what: "mpArcPath" })?;
        let bytes = self.data.0.get(start..).ok_or(unterminated.clone())?;
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(unterminated)?;
        Ok(Some(Text::from(&bytes[..end])))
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

/// Where the data after `tags` tags lies: after them, `data` long when it is known (on write)
/// or to the end of the file.
fn bounds(ctx: Ctx, tags: usize, data: Option<&Rest>) -> RelBounds {
    let start = HEADER.saturating_add(crate::wide(tags).saturating_mul(TAG));
    RelBounds::new(
        ctx,
        start,
        data.map(|data| start.saturating_add(crate::wide(data.0.len()))),
        "an offset",
    )
}
