//! rScheduler (`.sdl`): a timeline of tracks, each a unit's, an object's or a property's keys,
//! 2,476 loose files on the PC client.
//!
//! `rScheduler::load` (`recompilation/src/XFramework/rScheduler.cpp:70`, its types in
//! `rScheduler.h` from DWARF) reads the whole file as one block, `mpHeader`, and turns its
//! offsets into pointers:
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
//! The data after the track table is kept as bytes in the PC layout, each offset into it as
//! the file holds it (relative to its start). The PS4 layout is the PC image widened by
//! [`crate::pc32`]'s rScheduler rules (the header, the tracks and each resource track's values
//! to 8-byte words, the data placed to keep its PC offsets modulo 16), and a PS4 file is read
//! through the PC image it narrows to; every PC file crosses (2,476 of 2,476).

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, version16};
use crate::image::{absolute, relative};
use crate::pc32::scheduler::CROSSING;
use crate::stream::{Reader, Writer, bits, narrow, pack};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `magic`, `SDL\0`.
pub const MAGIC: u32 = 0x004c_4453;
/// `rScheduler::DATA_VERSION`.
pub const VERSION: u16 = 22;
const HEADER: usize = 0x18;
const TRACK: usize = 0x20;

/// A scheduler file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scheduler {
    pub crc: u32,
    /// 24 bits.
    pub frame_max: u32,
    pub floor_frame: bool,
    /// 7 bits.
    pub reserved: u8,
    pub base_track: u32,
    /// `meta_data`'s offset in [`Scheduler::data`], `None` for a null pointer.
    pub meta_data: Option<u32>,
    pub tracks: Vec<Track>,
    /// The keys, values and meta data, from the end of the track table to the end of the file.
    #[serde(with = "crate::bytes")]
    pub data: Vec<u8>,
}

/// `rScheduler::TRACK`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub track_type: u8,
    pub prop_type: u8,
    pub key_num: u16,
    /// `parent_index`, or `move_line` as its bits.
    pub parent_index: u32,
    /// `prop_name` or `track_name`: the name's offset in the meta data, 0 for none.
    pub name: u32,
    /// `prop_index`, or `dti_id` for a unit's or a system's track.
    pub prop_index: u32,
    pub unit_group: u64,
    /// `key_frame`'s offset in [`Scheduler::data`], `None` for a null pointer.
    pub key_frame: Option<u32>,
    /// `key_value`'s offset in [`Scheduler::data`], `None` for a null pointer.
    pub key_value: Option<u32>,
}

fn data_start(tracks: usize) -> Result<usize, Error> {
    tracks
        .checked_mul(TRACK)
        .and_then(|size| size.checked_add(HEADER))
        .ok_or(Error::Overflow {
            what: "the track table",
        })
}

impl Scheduler {
    /// Reads the PC layout.
    fn read_pc(bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("magic")?;
        expect("magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u16("version")?;
        expect("version", 4, version.into(), VERSION.into())?;
        let track_num = reader.u16("track_num")?;
        let crc = reader.u32("crc")?;
        let packed = reader.u32("frame_max")?;
        let base_track = reader.u32("base_track")?;
        let start = data_start(usize::from(track_num))?;
        let end = bytes.len();
        let meta_data = relative(reader.u32("meta_data")?, start, end, "meta_data")?;
        let mut tracks = Vec::new();
        for _ in 0..track_num {
            let packed = reader.u32("TRACK's bit fields")?;
            tracks.push(Track {
                track_type: narrow(bits(packed, 0, 8)),
                prop_type: narrow(bits(packed, 8, 8)),
                key_num: narrow(bits(packed, 16, 16)),
                parent_index: reader.u32("parent_index")?,
                name: reader.u32("track_name")?,
                prop_index: reader.u32("prop_index")?,
                unit_group: reader.u64("unit_group")?,
                key_frame: relative(reader.u32("key_frame")?, start, end, "key_frame")?,
                key_value: relative(reader.u32("key_value")?, start, end, "key_value")?,
            });
        }
        let data = reader.take(reader.remaining(), "the data")?.to_vec();
        Ok(Self {
            crc,
            frame_max: bits(packed, 0, 24),
            floor_frame: bits(packed, 24, 1) == 1,
            reserved: narrow(bits(packed, 25, 7)),
            base_track,
            meta_data,
            tracks,
            data,
        })
    }

    /// Writes the PC layout.
    fn write_pc(&self) -> Result<Vec<u8>, Error> {
        let start = data_start(self.tracks.len())?;
        let end = start + self.data.len();
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u16(VERSION);
        let track_num = u16::try_from(self.tracks.len());
        writer.u16(track_num.map_err(|_| Error::Overflow { what: "track_num" })?);
        writer.u32(self.crc);
        writer.u32(
            pack(self.frame_max, 0, 24, "frame_max")?
                | u32::from(self.floor_frame) << 24
                | pack(self.reserved.into(), 25, 7, "reserved")?,
        );
        writer.u32(self.base_track);
        writer.u32(absolute(self.meta_data, start, end, "meta_data")?);
        for track in &self.tracks {
            writer.u32(
                u32::from(track.track_type)
                    | u32::from(track.prop_type) << 8
                    | u32::from(track.key_num) << 16,
            );
            writer.u32(track.parent_index);
            writer.u32(track.name);
            writer.u32(track.prop_index);
            writer.u64(track.unit_group);
            writer.u32(absolute(track.key_frame, start, end, "key_frame")?);
            writer.u32(absolute(track.key_value, start, end, "key_value")?);
        }
        writer.bytes.extend_from_slice(&self.data);
        Ok(writer.bytes)
    }

    /// The field table of the PC layout's `HEADER` and `TRACK`, each field's PS4 offset from
    /// DWARF beside it.
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        FIELDS
            .iter()
            .map(|&(record, name, kind, offset, width, member)| FieldRow {
                record,
                name,
                kind,
                offset: Some(offset),
                width: Some(width),
                member_offset: Some(member),
            })
            .collect()
    }
}

/// The PC layout's fields: record, name, type, offset, width and DWARF's member offset.
const FIELDS: [(&str, &str, &str, usize, usize, usize); 15] = [
    ("HEADER", "magic", "u32", 0, 4, 0),
    ("HEADER", "version", "u16", 4, 2, 4),
    ("HEADER", "track_num", "u16", 6, 2, 6),
    ("HEADER", "crc", "u32", 8, 4, 8),
    (
        "HEADER",
        "frame_max:floor_frame:reserved",
        "u32",
        0xc,
        4,
        0xc,
    ),
    ("HEADER", "base_track", "u32", 0x10, 4, 0x10),
    ("HEADER", "meta_data", "u32", 0x14, 4, 0x18),
    ("TRACK", "track_type:prop_type:key_num", "u32", 0, 4, 0),
    ("TRACK", "parent_index", "u32", 4, 4, 4),
    ("TRACK", "track_name", "u32", 8, 4, 8),
    ("TRACK", "prop_index", "u32", 0xc, 4, 0x10),
    ("TRACK", "unit_group", "u64", 0x10, 8, 0x18),
    ("TRACK", "key_frame", "u32", 0x18, 4, 0x20),
    ("TRACK", "key_value", "u32", 0x1c, 4, 0x28),
    ("KEY", "frame:mode", "u32", 0, 4, 0),
];

impl Resource for Scheduler {
    const CLASS: &'static str = "rScheduler";
    const EXTENSION: &'static str = "sdl";
    const PS4: Ps4Route = Ps4Route::ViaPc(&CROSSING);
    const SEASON2_VERSION: Option<u32> = Some(version16(VERSION));

    fn parse(bytes: &[u8], _ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_pc(bytes)?, bytes))
    }

    fn emit(&self, _ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_pc()
    }
}

impl FieldTable for Scheduler {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::{Scheduler, Track};
    use crate::core::{FieldTable, Resource};
    use crate::{Error, Layout};
    use rstest::rstest;

    fn track(key_frame: Option<u32>) -> Track {
        Track {
            track_type: 8,
            prop_type: 0x15,
            key_num: 2,
            parent_index: 1,
            name: 0xe,
            prop_index: 0,
            unit_group: u64::MAX,
            key_frame,
            key_value: key_frame.map(|at| at + 8),
        }
    }

    fn scheduler(tracks: Vec<Track>) -> Scheduler {
        Scheduler {
            crc: 0x9942_dd10,
            frame_max: 0xff_ffff,
            floor_frame: true,
            reserved: 0x7f,
            base_track: 0,
            meta_data: Some(16),
            tracks,
            data: vec![0x3c; 24],
        }
    }

    #[rstest]
    #[case::no_track(scheduler(vec![]))]
    #[case::a_root(scheduler(vec![track(None)]))]
    #[case::many(scheduler(vec![track(None), track(Some(0)), track(Some(8))]))]
    #[case::a_resource_track(scheduler(vec![Track { track_type: 13, ..track(Some(0)) }]))]
    fn a_scheduler_round_trips_in_the_pc_layout(#[case] model: Scheduler) {
        let bytes = model.write(Layout::Pc).expect("writes");
        assert_eq!(bytes.len(), 0x18 + 0x20 * model.tracks.len() + 24);
        assert_eq!(Scheduler::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
        let json = serde_json::to_string(&model).expect("serializes");
        assert_eq!(
            serde_json::from_str::<Scheduler>(&json).expect("and back"),
            model
        );
        let ps4 = model.write(Layout::Ps4).expect("widens");
        assert_eq!(Scheduler::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
        assert_eq!(Scheduler::field_table(Layout::Pc).len(), 15);
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "magic", at: 0 })]
    #[case::another_version(
        |mut b: Vec<u8>| { b[4] = 21; b },
        Error::Unexpected { what: "version", at: 4, found: 21, expected: 22 }
    )]
    #[case::meta_data_inside_the_tables(
        |mut b: Vec<u8>| { b[0x14] = 0x10; b },
        Error::Invalid { what: "meta_data", why: "it does not point into the data after the tables" }
    )]
    #[case::a_track_past_the_file(
        |mut b: Vec<u8>| { b[0x14..0x18].fill(0); b.truncate(0x20); b },
        Error::Truncated { what: "track_name", at: 0x20 }
    )]
    fn a_malformed_scheduler_is_refused(
        #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
        #[case] expected: Error,
    ) {
        let bytes = scheduler(vec![track(Some(0))])
            .write(Layout::Pc)
            .expect("writes");
        assert_eq!(Scheduler::read(&spoil(bytes), Layout::Pc), Err(expected));
    }

    #[rstest]
    #[case::frame_max(Scheduler { frame_max: 1 << 24, ..scheduler(vec![]) }, Error::Overflow { what: "frame_max" })]
    #[case::a_key_past_the_data(
        scheduler(vec![track(Some(17))]),
        Error::Invalid { what: "key_value", why: "it points past the data" }
    )]
    fn a_scheduler_the_format_cannot_hold_is_refused(
        #[case] model: Scheduler,
        #[case] expected: Error,
    ) {
        assert_eq!(model.write(Layout::Pc), Err(expected));
    }

    #[rstest]
    #[case::the_header_padding(
        |mut b: Vec<u8>| { b[0x14] = 1; b },
        Error::NonZero { what: "a byte the PS4 translation drops", at: 0x14 }
    )]
    #[case::a_track_past_the_file(
        |mut b: Vec<u8>| { b.truncate(0x30); b },
        Error::Invalid { what: "a track's union", why: "it runs past the image's end" }
    )]
    fn a_malformed_ps4_scheduler_is_refused(
        #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
        #[case] expected: Error,
    ) {
        let bytes = scheduler(vec![track(Some(0))])
            .write(Layout::Ps4)
            .expect("widens");
        assert_eq!(Scheduler::read(&spoil(bytes), Layout::Ps4), Err(expected));
    }
}
