//! rVibration (`.vib`): a character's or an event's vibrations, each the pad's rumble, the
//! camera's shake or both.
//!
//! `rVibration::save` (`rVibration.cpp`, its types in `rVibration.h`) writes `VIB_HEADER` (16
//! bytes: `Magic` `VIB\0`, `Version` 0x20110824, `ParamBuffSize`, and a word of `BaseFps : 16`
//! and `ListNum : 16`), then the `ParamBuffSize` bytes of `mpParamBuff`. `rVibration::load`
//! reads the whole file, refuses another magic or version, and copies `ParamBuffSize` bytes
//! from byte 16.
//!
//! The buffer is `ListNum` `VIB_INDEX`es (16 bytes: the pad's type in 8 bits and its
//! parameter's offset in 24, the same for the camera, and two words), then the parameters the
//! offsets name, counted from the buffer's start: a `VIB_PAD_SINGLE` or a `VIB_CAM_SINGLE`, 48
//! bytes each, for type 1, and none for type 0, whose offset is 0. Every pad's parameter comes
//! first, in index order, then every camera's, and they fill the buffer; the model keeps each
//! vibration's parameters, the writer computes `ListNum`, the types, the offsets and the size,
//! and the reader refuses another type or a buffer laid out otherwise. The records are
//! fixed-width (no pointer), so the two layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{
    Bits, FieldTable, Ps4Route, Rest, bit_field, count, pack_bits, position, refused, resource,
    stream_end,
};
use crate::tbl2::types::{Array, F32};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek};

/// `sizeof(VIB_INDEX)`, and `sizeof(VIB_PAD_SINGLE)`, which is `sizeof(VIB_CAM_SINGLE)`.
const INDEX_SIZE: usize = 16;
const PARAM_SIZE: usize = 48;
/// The type of an index that names no parameter, and of one that names a single.
const TYPE_NONE: u32 = 0;
const TYPE_SINGLE: u32 = 1;

/// A vibration file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rVibration",
    ext = "vib",
    magic = 0x0042_4956_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "VIB_HEADER", magic = "Magic", version = "Version")]
pub enum Vibration {
    /// `VIB_HEADER::Version`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x2011_0824_u32)]
    V20110824(Vibrations),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x20110824's header after `Version`, and its vibrations.
#[derive(FieldTable)]
#[field_table(record = "VIB_HEADER")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vibrations {
    #[field(name = "ParamBuffSize", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = buffer_size(list))]
    param_buff_size: u32,
    /// `BaseFps`: the frame rate the vibrations' times count in.
    #[field(name = "BaseFps", kind = "u32 : 16", member_offset = 0x7c)]
    pub base_fps: u16,
    #[field(name = "ListNum", kind = "u32 : 16", member_offset = 0x80)]
    #[br(temp)]
    #[bw(try_calc = count(list.len(), "ListNum"))]
    list_num: u16,
    /// The vibrations, in the indices' order.
    #[field(
        name = "mpParamBuff",
        kind = "VIB_INDEX[ListNum] VIB_PAD_SINGLE[] VIB_CAM_SINGLE[]",
        member_offset = 0x70,
        elements = "Index, PadSingle, CamSingle"
    )]
    #[br(parse_with = read_list, args(param_buff_size, list_num))]
    #[bw(write_with = write_list)]
    pub list: Vec<Entry>,
}

/// One vibration: a `VIB_INDEX` and the parameters it names.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// The pad's rumble, where the index's `PadVibType` is 1.
    pub pad: Option<PadSingle>,
    /// The camera's shake, where the index's `CamVibType` is 1.
    pub cam: Option<CamSingle>,
    /// `VIBIndex3208`.
    pub index_3208: u32,
    /// `VIBIndex320c`.
    pub index_320c: u32,
}

/// `VIB_INDEX` as the buffer holds it.
#[derive(FieldTable)]
#[field_table(record = "VIB_INDEX")]
#[binrw]
#[brw(little)]
struct Index {
    #[field(bits = "PadVibType:8, PadVibParamOffset:24")]
    pad: u32,
    #[field(bits = "CamVibType:8, CamVibParamOffset:24")]
    cam: u32,
    #[field(name = "VIBIndex3208")]
    word_3208: u32,
    #[field(name = "VIBIndex320c")]
    word_320c: u32,
}

/// `VIB_PAD_SINGLE`: `VIB_COMMON`'s members, then the high and the low motor's rumble.
#[derive(FieldTable)]
#[field_table(record = "VIB_PAD_SINGLE")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadSingle {
    #[field(name = "VibOptionFlag")]
    pub option_flag: u32,
    #[field(name = "VCommon3207")]
    pub common_3207: u32,
    #[field(name = "VibFadeStartDist")]
    pub fade_start_dist: F32,
    #[field(name = "VibFadeEndDist")]
    pub fade_end_dist: F32,
    #[field(name = "HighVibStartRate")]
    pub high_start_rate: F32,
    #[field(name = "HighVibEndRate")]
    pub high_end_rate: F32,
    #[field(name = "HighVibTime")]
    pub high_time: u32,
    #[field(name = "VPSingle321c")]
    pub single_321c: u32,
    #[field(name = "LowVibStartRate")]
    pub low_start_rate: F32,
    #[field(name = "LowVibEndRate")]
    pub low_end_rate: F32,
    #[field(name = "LowVibTime")]
    pub low_time: u32,
    #[field(name = "VPSingle322c")]
    pub single_322c: u32,
}

/// `VIB_CAM_SINGLE`: `VIB_COMMON`'s members, then the camera's shake.
#[derive(FieldTable)]
#[field_table(record = "VIB_CAM_SINGLE")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CamSingle {
    #[field(name = "VibOptionFlag")]
    pub option_flag: u32,
    #[field(name = "VCommon3207")]
    pub common_3207: u32,
    #[field(name = "VibFadeStartDist")]
    pub fade_start_dist: F32,
    #[field(name = "VibFadeEndDist")]
    pub fade_end_dist: F32,
    /// `VibVec`, an `MtFloat3`.
    #[field(name = "VibVec", kind = "float3")]
    pub vec: Array<F32, 3>,
    #[field(name = "VibTargetScale")]
    pub target_scale: F32,
    #[field(name = "VibCycle")]
    pub cycle: u32,
    #[field(name = "VibTime")]
    pub time: u32,
    #[field(name = "VibAttenuateTime")]
    pub attenuate_time: u32,
    #[field(name = "VCSingle322c")]
    pub single_322c: u32,
}

/// The bytes of the indices of `list_num` vibrations and of `params` parameters.
fn filled(list_num: usize, params: usize) -> Option<usize> {
    INDEX_SIZE
        .checked_mul(list_num)
        .zip(PARAM_SIZE.checked_mul(params))
        .and_then(|(indices, params)| indices.checked_add(params))
}

/// `ParamBuffSize`: the indices and every parameter.
fn buffer_size(list: &[Entry]) -> Result<u32, Error> {
    let params = list
        .iter()
        .map(|entry| usize::from(entry.pad.is_some()) + usize::from(entry.cam.is_some()))
        .sum();
    let size = filled(list.len(), params).ok_or(Error::Overflow {
        what: "ParamBuffSize",
    })?;
    count(size, "ParamBuffSize")
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// An index's word for one device: the names of its two bit fields.
#[derive(Clone, Copy)]
struct Device {
    kind: &'static str,
    offset: &'static str,
}

const PAD: Device = Device {
    kind: "PadVibType",
    offset: "PadVibParamOffset",
};
const CAM: Device = Device {
    kind: "CamVibType",
    offset: "CamVibParamOffset",
};

/// Whether `word`, the index at `index_at`'s word for `device`, names a parameter: none for
/// type 0, whose offset is 0, and one for type 1, whose offset is `next`. Another type or
/// offset is refused.
fn names_param(word: u32, device: Device, index_at: u64, next: u64) -> BinResult<bool> {
    let kind: u32 = bit_field(word, 0, 8);
    let offset: u32 = bit_field(word, 8, 24);
    let unexpected = |what, found: u32, expected| {
        refused(
            index_at,
            Error::Unexpected {
                what,
                at: at(index_at),
                found: found.into(),
                expected,
            },
        )
    };
    match kind {
        TYPE_NONE if offset == 0 => Ok(false),
        TYPE_NONE => Err(unexpected(device.offset, offset, 0)),
        TYPE_SINGLE if u64::from(offset) == next => Ok(true),
        TYPE_SINGLE => Err(unexpected(device.offset, offset, next)),
        _ => Err(unexpected(device.kind, kind, TYPE_SINGLE.into())),
    }
}

/// The parameters of one device, read from the stream's position in index order: each index's
/// `word` checked against where its parameter lies in the buffer that starts at `start`.
fn read_params<T, R>(
    reader: &mut R,
    endian: Endian,
    start: u64,
    indices: &[Index],
    word: fn(&Index) -> u32,
    device: Device,
) -> BinResult<Vec<Option<T>>>
where
    T: for<'a> BinRead<Args<'a> = ()>,
    R: Read + Seek,
{
    let mut params = Vec::with_capacity(indices.len());
    for (number, index) in (0u64..).zip(indices) {
        let index_at = start + number * INDEX_SIZE as u64;
        let next = position(reader)? - start;
        params.push(if names_param(word(index), device, index_at, next)? {
            Some(T::read_options(reader, endian, ())?)
        } else {
            None
        });
    }
    Ok(params)
}

/// The buffer's vibrations: `list_num` indices, then every pad's parameter and every camera's
/// in index order, filling `size` bytes.
#[binrw::parser(reader, endian)]
fn read_list(size: u32, list_num: u16) -> BinResult<Vec<Entry>> {
    let start = position(reader)?;
    let end = start + u64::from(size);
    let truncated = refused(
        start,
        Error::Truncated {
            what: "the parameter buffer",
            at: at(start),
        },
    );
    let indices_size = u64::from(list_num) * INDEX_SIZE as u64;
    if end > stream_end(reader)? || indices_size > u64::from(size) {
        return Err(truncated);
    }
    let mut indices = Vec::with_capacity(list_num.into());
    for _ in 0..list_num {
        indices.push(Index::read_options(reader, endian, ())?);
    }
    let single = |word: u32| u64::from(bit_field::<u32>(word, 0, 8) == TYPE_SINGLE);
    let params: u64 = indices
        .iter()
        .map(|index| single(index.pad) + single(index.cam))
        .sum();
    if indices_size + params * PARAM_SIZE as u64 > u64::from(size) {
        return Err(truncated);
    }
    let pads = read_params::<PadSingle, _>(reader, endian, start, &indices, |i| i.pad, PAD)?;
    let cams = read_params::<CamSingle, _>(reader, endian, start, &indices, |i| i.cam, CAM)?;
    let here = position(reader)?;
    if here != end {
        return Err(refused(
            here,
            Error::Trailing {
                at: at(here),
                count: at(end - here),
            },
        ));
    }
    Ok(indices
        .iter()
        .zip(pads)
        .zip(cams)
        .map(|((index, pad), cam)| Entry {
            pad,
            cam,
            index_3208: index.word_3208,
            index_320c: index.word_320c,
        })
        .collect())
}

/// An index's word for `device`: type 1 and the offset `top` when it names a parameter, which
/// moves `top` past it; zero otherwise.
fn index_word(named: bool, device: Device, top: &mut usize) -> Result<u32, Error> {
    if !named {
        return Ok(0);
    }
    let offset = count(*top, device.offset)?;
    *top += PARAM_SIZE;
    pack_bits(&[
        Bits {
            name: device.kind,
            value: TYPE_SINGLE,
            width: 8,
        },
        Bits {
            name: device.offset,
            value: offset,
            width: 24,
        },
    ])
}

/// The indices, each with its parameters' types and offsets, then every pad's parameter and
/// every camera's.
#[binrw::writer(writer, endian)]
#[expect(
    clippy::ptr_arg,
    reason = "binrw's writer takes the field by reference"
)]
fn write_list(list: &Vec<Entry>) -> BinResult<()> {
    let pos = position(writer)?;
    let mut top = INDEX_SIZE * list.len();
    let pads = list
        .iter()
        .map(|entry| index_word(entry.pad.is_some(), PAD, &mut top))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| refused(pos, error))?;
    let cams = list
        .iter()
        .map(|entry| index_word(entry.cam.is_some(), CAM, &mut top))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| refused(pos, error))?;
    for ((entry, pad), cam) in list.iter().zip(pads).zip(cams) {
        let index = Index {
            pad,
            cam,
            word_3208: entry.index_3208,
            word_320c: entry.index_320c,
        };
        index.write_options(writer, endian, ())?;
    }
    for pad in list.iter().filter_map(|entry| entry.pad.as_ref()) {
        pad.write_options(writer, endian, ())?;
    }
    for cam in list.iter().filter_map(|entry| entry.cam.as_ref()) {
        cam.write_options(writer, endian, ())?;
    }
    Ok(())
}
