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
//! The data after the track table is kept as bytes in the PC layout, each offset into it
//! relative to its start. The PS4 layout is the PC image widened by [`crate::pc32`]'s
//! rScheduler rules (the header, the tracks and each resource track's values to 8-byte words,
//! the data placed to keep its PC offsets modulo 16), and a PS4 file is read through the PC
//! image it narrows to.

use crate::core::model;
use crate::core::{
    Bits, Ctx, FieldTable, Ps4Route, RelBounds, RelOffset, Rest, bit_field, count, pack_bits,
    resource,
};
use crate::pc32::scheduler::CROSSING;
use binrw::binrw;

mod tracks;

pub use tracks::{Key, Problem, TrackType, TrackValues, Unit, Value, Warning};

/// `sizeof(HEADER)` and `sizeof(TRACK)` in the PC layout.
const HEADER: usize = 0x18;
const TRACK: usize = 0x20;

/// A scheduler file: `magic`, then the version that selects its layout.
#[resource(
    class = "rScheduler",
    ext = "sdl",
    magic = 0x004c_4453_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
    season2 = V22
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum Scheduler {
    /// `rScheduler::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 22u16)]
    V22(#[brw(args_raw = ctx)] Schedule),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 22's header after `version`, its tracks, and the data their offsets point into.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// `meta_data`'s offset in [`Schedule::data`], `None` for a null pointer.
    #[field(member_offset = 0x18)]
    #[br(args_raw = RelBounds { what: "meta_data", ..bounds(ctx, track_num.into(), None) })]
    #[bw(args_raw = RelBounds { what: "meta_data", ..bounds(ctx, tracks.len(), Some(data)) })]
    pub meta_data: RelOffset,
    #[field(
        name = "track",
        kind = "TRACK[track_num]",
        member_offset = 0x20,
        elements
    )]
    #[br(count = track_num, args { inner: bounds(ctx, track_num.into(), None) })]
    #[bw(args_raw = bounds(ctx, tracks.len(), Some(data)))]
    pub tracks: Vec<Track>,
    /// The keys, values and meta data, from the end of the track table to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

/// `rScheduler::TRACK`.
#[derive(FieldTable)]
#[field_table(record = "TRACK", layout = "pc")]
#[binrw]
#[brw(little, import_raw(bounds: RelBounds))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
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
    pub track_type: u8,
    /// `prop_type`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(kind, 8, 8))]
    #[bw(ignore)]
    pub prop_type: u8,
    /// `key_num`, 16 bits.
    #[field(skip)]
    #[br(calc = bit_field(kind, 16, 16))]
    #[bw(ignore)]
    pub key_num: u16,
    /// `parent_index`, or `move_line` as its bits.
    #[field(member_offset = 4)]
    pub parent_index: u32,
    /// `prop_name` or `track_name`: the name's offset in the meta data, 0 for none.
    #[field(name = "track_name", member_offset = 8)]
    pub name: u32,
    /// `prop_index`, or `dti_id` for a unit's or a system's track.
    #[field(member_offset = 0x10)]
    pub prop_index: u32,
    #[field(member_offset = 0x18)]
    pub unit_group: u64,
    /// `key_frame`'s offset in [`Schedule::data`], `None` for a null pointer.
    #[field(member_offset = 0x20)]
    #[brw(args_raw = RelBounds { what: "key_frame", ..bounds })]
    pub key_frame: RelOffset,
    /// `key_value`'s offset in [`Schedule::data`], `None` for a null pointer.
    #[field(member_offset = 0x28)]
    #[brw(args_raw = RelBounds { what: "key_value", ..bounds })]
    pub key_value: RelOffset,
}

/// Where the data lies: after the header and a table of `tracks` tracks, `data` long when it is
/// known (on write) or to the end of the file.
fn bounds(ctx: Ctx, tracks: usize, data: Option<&Rest>) -> RelBounds {
    let start = tracks.saturating_mul(TRACK).saturating_add(HEADER);
    let offset = |at: usize| u64::try_from(at).unwrap_or(u64::MAX);
    RelBounds::new(
        ctx,
        offset(start),
        data.map(|data| offset(start.saturating_add(data.0.len()))),
        "TRACK",
    )
}
