//! rScheduler (`.sdl`): a timeline of tracks, each a unit's, an object's or a property's keys.
//!
//! `rScheduler::load` (its types in `rScheduler.h`) reads the whole file as one block,
//! `mpHeader`, and turns its offsets into pointers:
//!
//! 1. `HEADER`: `magic` (`SDL\0`), `version` (`DATA_VERSION`, 22), `track_num`, `crc`, a word of
//!    bit fields (`frame_max`, `floor_frame`, `reserved`), `base_track` and the offset of
//!    `meta_data`, the names' and paths' block; 0x18 bytes on the PC, whose 32-bit build puts
//!    `meta_data` at 0x14 (0x20 on the PS4, at 0x18);
//! 2. `track_num` `TRACK`s: a word of bit fields (`track_type`, `prop_type`, `key_num`),
//!    `parent_index` (or `move_line`), the name's offset in `meta_data`, `prop_index` (or
//!    `dti_id`), `unit_group` and the offsets of the track's keys and values; 0x20 bytes on
//!    the PC;
//! 3. the data the tracks' and the header's offsets point into: each track's `KEY`s and values
//!    and the meta data, whose resource and string values are pointer-sized offsets.
//!
//! The model holds each track with its name and its keys as typed values ([`Track`]), and the
//! offsets where the file places them: the data after the track table is written back from
//! them, each offset into it relative to its start. The PS4 layout is the PC image widened by
//! `crate::pc32`'s rScheduler rules (the header, the tracks and each resource track's values
//! to 8-byte words, the data placed to keep its PC offsets modulo 16), and a PS4 file is read
//! through the PC image it narrows to.

use crate::core::model;
use crate::core::{
    Bits, FieldTable, Ps4Route, ReadContext, RelBounds, RelOffset, Rest, bit_field, count,
    pack_bits, resource,
};
use crate::pc32::scheduler::CROSSING;
use binrw::binrw;

mod block;
mod tracks;

pub use tracks::{
    Indexed, Key, KeyframeMode, MetaText, Name, Problem, Resource, Track, TrackType, Unit, Value,
    Warning,
};

/// `sizeof(HEADER)` and `sizeof(TRACK)` in the PC layout.
const HEADER: usize = 0x18;
const TRACK: usize = 0x20;

/// A scheduler file: `magic`, then the version that selects its layout.
#[resource(
    class = "rScheduler",
    ext = "sdl",
    magic = 0x004c_4453_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum Scheduler {
    /// `rScheduler::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 22u16)]
    V22(#[brw(args_raw = ctx)] Schedule),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 22's header after `version`, and its tracks with their keys.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    #[field(member_offset = 6)]
    #[br(temp)]
    #[bw(try_calc = count(tracks.len(), "track_num"))]
    track_num: u16,
    #[field(member_offset = 8)]
    pub crc: u32,
    #[field(bits = "frame_max:24, floor_frame:1, reserved:7", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "frame_max", value: *frame_max, width: 24 },
        Bits { name: "floor_frame", value: (*floor_frame).into(), width: 1 },
        Bits { name: "reserved", value: (*reserved).into(), width: 7 },
    ]))]
    frame: u32,
    /// `frame_max`, 24 bits.
    #[field(skip)]
    #[br(calc = bit_field(frame, 0, 24))]
    #[bw(ignore)]
    pub frame_max: u32,
    /// `floor_frame`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(frame, 24, 1) != 0)]
    #[bw(ignore)]
    pub floor_frame: bool,
    /// `reserved`, 7 bits.
    #[field(skip)]
    #[br(calc = bit_field(frame, 25, 7))]
    #[bw(ignore)]
    pub reserved: u8,
    #[field(member_offset = 0x10)]
    pub base_track: u32,
    /// `meta_data`'s offset in the data after the track table, `None` for a null pointer. The
    /// data reaches at least to it.
    #[field(member_offset = 0x18)]
    #[br(args_raw = RelBounds { what: "meta_data", ..bounds(ctx, track_num.into(), None) })]
    #[bw(args_raw = RelBounds { what: "meta_data", ..bounds(ctx, tracks.len(), None) })]
    pub meta_data: RelOffset,
    /// The tracks, each with its name and keys; the data after the table is written from them.
    #[field(
        name = "track",
        kind = "TRACK[track_num]",
        member_offset = 0x20,
        elements = "Record"
    )]
    #[br(parse_with = block::read, args(ctx, track_num, meta_data))]
    #[bw(write_with = block::write, args(ctx, *meta_data))]
    pub tracks: Vec<Track>,
}

/// `rScheduler::TRACK` as the file holds it: a [`Track`] without its name's text and its keys,
/// which lie in the data after the table.
#[derive(FieldTable)]
#[field_table(record = "TRACK", layout = "pc")]
#[binrw]
#[brw(little, import_raw(bounds: RelBounds))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Record {
    #[field(bits = "track_type:8, prop_type:8, key_num:16", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "track_type", value: (*track_type).into(), width: 8 },
        Bits { name: "prop_type", value: (*prop_type).into(), width: 8 },
        Bits { name: "key_num", value: (*key_num).into(), width: 16 },
    ]))]
    kind: u32,
    /// `track_type`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(kind, 0, 8))]
    #[bw(ignore)]
    track_type: u8,
    /// `prop_type`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(kind, 8, 8))]
    #[bw(ignore)]
    prop_type: u8,
    /// `key_num`, 16 bits.
    #[field(skip)]
    #[br(calc = bit_field(kind, 16, 16))]
    #[bw(ignore)]
    key_num: u16,
    /// `parent_index`, or `move_line` as its bits.
    #[field(member_offset = 4)]
    parent_index: u32,
    /// `prop_name` or `track_name`: the name's offset in the meta data.
    #[field(name = "track_name", member_offset = 8)]
    name: u32,
    /// `prop_index`, or `dti_id` for a unit's or a system's track.
    #[field(member_offset = 0x10)]
    prop_index: u32,
    #[field(member_offset = 0x18)]
    unit_group: u64,
    /// `key_frame`'s offset in the data, `None` for a null pointer.
    #[field(member_offset = 0x20)]
    #[brw(args_raw = RelBounds { what: "key_frame", ..bounds })]
    key_frame: RelOffset,
    /// `key_value`'s offset in the data, `None` for a null pointer.
    #[field(member_offset = 0x28)]
    #[brw(args_raw = RelBounds { what: "key_value", ..bounds })]
    key_value: RelOffset,
}

/// Where the data lies: after the header and a table of `tracks` tracks, `len` long when it is
/// known (on write) or to the end of the file.
fn bounds(ctx: ReadContext, tracks: usize, len: Option<usize>) -> RelBounds {
    let start = data_start(tracks);
    let offset = |at: usize| u64::try_from(at).unwrap_or(u64::MAX);
    RelBounds::new(
        ctx,
        offset(start),
        len.map(|len| offset(start.saturating_add(len))),
        "TRACK",
    )
}

/// The file offset where the data after a table of `tracks` tracks starts.
fn data_start(tracks: usize) -> usize {
    tracks.saturating_mul(TRACK).saturating_add(HEADER)
}
