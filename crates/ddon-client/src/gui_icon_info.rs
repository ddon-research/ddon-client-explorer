//! rGUIIconInfo (`.gii`): the icons a GUI font draws inside text: each icon's name, which a
//! message's tag gives, and the character code its glyph has in the font.
//!
//! `rGUIIconInfo::save` (`rGUIIconInfo.cpp`) writes, through an `MtDataWriter`: the magic
//! `GII\0` and `mVersion` (`u32` each; the load refuses a version that is not `VERSION`,
//! 0x10000), the number of icons (`infoNum`, `u32`), and, where that is not zero, each
//! icon's `nGUI::ICON_INFO::code` (`u32`), the size of the name buffer (`nameBufSize`,
//! `u32`: each name's length and its NUL) and the name buffer, the icons' names one after
//! another, each ended by its NUL. `rGUIIconInfo::load` reads the same values in the same
//! order and gives each icon the next name of the buffer.
//!
//! The writer computes the icon count and the name buffer's size from the icons it holds,
//! and a name buffer the icons' names do not fill exactly is refused. No value in the file is
//! a pointer, so the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::core::{at, position, refused, stream_end};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, binrw};

/// The icon count, in a refusal.
const INFO_NUM: &str = "infoNum";
/// The name buffer's size, in a refusal.
const NAME_BUF_SIZE: &str = "nameBufSize";
/// The refusal of a name buffer that is not the icons' names and nothing else.
pub const NAME_BUFFER: Error = Error::Invalid {
    what: NAME_BUF_SIZE,
    why: "the name buffer is not one name ended by a NUL for each icon",
};

/// An icon info file: the magic, then the version that selects its layout.
#[resource(
    class = "rGUIIconInfo",
    ext = "gii",
    magic = 0x0049_4947_u32,
    ps4 = Ps4Route::Same,
    season2 = V10000
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "rGUIIconInfo", magic = "Magic", version = "mVersion")]
pub enum GuiIconInfo {
    /// `VERSION`, the version the season 2 build loads.
    #[brw(magic = 0x0001_0000_u32)]
    V10000(IconInfos),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x10000's icons.
#[derive(FieldTable)]
#[field_table(record = "rGUIIconInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconInfos {
    #[field(name = "infoNum")]
    #[br(temp)]
    #[bw(try_calc = count(icons.len(), INFO_NUM))]
    info_num: u32,
    /// `mpIconInfo`: the icons, from their codes, the name buffer's size and the name
    /// buffer, none of which a file of no icon holds.
    #[field(
        name = "mpIconInfo",
        kind = "u32 code[infoNum], u32 nameBufSize, char[nameBufSize]",
        member_offset = 0x78
    )]
    #[br(parse_with = read_icons, args(info_num))]
    #[bw(write_with = write_icons)]
    pub icons: Vec<IconInfo>,
}

/// `nGUI::ICON_INFO`: one icon.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconInfo {
    /// `iconName`, without the NUL the name buffer ends it with.
    pub icon_name: Text,
    /// `code`: the character code of the icon's glyph.
    pub code: u32,
}

/// `info_num` icons: their codes, then their names from the name buffer. A count or a size
/// the rest of the file could not hold is refused, and so is a name buffer that is not one
/// name for each icon.
#[binrw::parser(reader, endian)]
fn read_icons(info_num: u32) -> BinResult<Vec<IconInfo>> {
    if info_num == 0 {
        return Ok(Vec::new());
    }
    let pos = position(reader)?;
    let room = stream_end(reader)?.saturating_sub(pos);
    // Each icon is a code and at least its name's NUL, after the buffer's size.
    if u64::from(info_num).saturating_mul(5).saturating_add(4) > room {
        let count_at = pos.saturating_sub(4);
        let (what, at) = (INFO_NUM, at(count_at));
        return Err(refused(count_at, Error::Truncated { what, at }));
    }
    let codes = (0..info_num)
        .map(|_| u32::read_options(reader, endian, ()))
        .collect::<BinResult<Vec<_>>>()?;
    let size_at = position(reader)?;
    let size = u32::read_options(reader, endian, ())?;
    let here = position(reader)?;
    let room = stream_end(reader)?.saturating_sub(here);
    if u64::from(size) > room {
        let (what, at) = (NAME_BUF_SIZE, at(size_at));
        return Err(refused(size_at, Error::Truncated { what, at }));
    }
    let mut buffer = vec![0; usize::try_from(size).unwrap_or(usize::MAX)];
    reader.read_exact(&mut buffer).map_err(binrw::Error::Io)?;
    let Some((&0, names)) = buffer.split_last() else {
        return Err(refused(size_at, NAME_BUFFER));
    };
    let names: Vec<&[u8]> = names.split(|byte| *byte == 0).collect();
    if names.len() != codes.len() {
        return Err(refused(size_at, NAME_BUFFER));
    }
    Ok(names
        .into_iter()
        .zip(codes)
        .map(|(name, code)| IconInfo {
            icon_name: Text::from(name),
            code,
        })
        .collect())
}

/// The icons' codes, the name buffer's size and their names, or nothing for no icon.
#[expect(
    clippy::ptr_arg,
    reason = "binrw's write_with passes the field by reference"
)]
#[binrw::writer(writer, endian)]
fn write_icons(icons: &Vec<IconInfo>) -> BinResult<()> {
    if icons.is_empty() {
        return Ok(());
    }
    let pos = position(writer)?;
    for icon in icons {
        icon.code.write_options(writer, endian, ())?;
    }
    let size = icons
        .iter()
        .try_fold(0u32, |size, icon| {
            let name = u32::try_from(icon.icon_name.as_bytes().len()).ok()?;
            size.checked_add(name)?.checked_add(1)
        })
        .ok_or_else(|| {
            refused(
                pos,
                Error::Overflow {
                    what: NAME_BUF_SIZE,
                },
            )
        })?;
    size.write_options(writer, endian, ())?;
    icons
        .iter()
        .try_for_each(|icon| icon.icon_name.write_options(writer, endian, ()))
}
