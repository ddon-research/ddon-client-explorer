//! The `MATERIAL_INFO` table and the data its offsets point into: each material's state block,
//! then each material's animation list, placed as the [`super`] module describes.

use super::{AnimationList, MATERIAL_INFO, MaterialInfo, StateBlock};
use crate::Error;
use crate::core::{
    Bits, FieldTable, ReadContext, RelBounds, RelOffset, bit_field, pack_bits, position, refused,
};
use binrw::{BinRead, BinResult, BinWrite, binrw};

/// The boundary a state block starts at, and the file's end after a last state block.
const STATE_ALIGN: u64 = 16;
/// The boundary an animation list starts at, and the file's end after a last animation list.
const ANIMATION_ALIGN: u64 = 4;
/// Where a record holds `states` and `animation_list` in the PC layout.
const STATES_AT: u64 = 0x34;
const ANIMATION_LIST_AT: u64 = 0x38;
/// The byte an animation list's fill ends in.
const FILL_BYTE: u8 = 0xcd;

/// The refusal of an `animation_list` and an `animation_bufsize` not both set.
pub const ANIMATION_LIST: Error = Error::Invalid {
    what: "MATERIAL_INFO::animation_list",
    why: "an animation_list and an animation_bufsize are not both set",
};

/// The refusal of an animation list's fill that does not end in 0xcd: it would read back
/// shorter.
pub const FILL: Error = Error::Invalid {
    what: "an animation list's fill",
    why: "it does not end in 0xcd",
};

/// `rMaterial::MATERIAL_INFO` as the file holds it, its bit fields apart.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the one-bit fields of MATERIAL_INFO, as rMaterial.h declares them"
)]
#[derive(FieldTable)]
#[field_table(record = "MATERIAL_INFO")]
#[binrw]
#[brw(little, import_raw(data: RelBounds))]
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MaterialRecord {
    /// The material's class, by DTI id.
    #[field(member_offset = 0)]
    dti: u32,
    /// The hash of its name.
    #[field(member_offset = 8)]
    name: u32,
    /// The size of its state block.
    #[field(member_offset = 0xc)]
    state_bufsize: u32,
    #[field(kind = "SO_HANDLE", member_offset = 0x10)]
    bsstate: u32,
    #[field(kind = "SO_HANDLE", member_offset = 0x14)]
    dsstate: u32,
    #[field(kind = "SO_HANDLE", member_offset = 0x18)]
    rsstate: u32,
    #[field(
        bits = "state_num:12, reserved1:1, id:16, fog:1, tangent:1, half_lambert:1",
        member_offset = 0x1c
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "state_num", value: (*state_num).into(), width: 12 },
        Bits { name: "reserved1", value: (*reserved1).into(), width: 1 },
        Bits { name: "id", value: (*id).into(), width: 16 },
        Bits { name: "fog", value: (*fog).into(), width: 1 },
        Bits { name: "tangent", value: (*tangent).into(), width: 1 },
        Bits { name: "half_lambert", value: (*half_lambert).into(), width: 1 },
    ]))]
    first: u32,
    /// `state_num`, 12 bits: the STATEs of its state block, as the file holds it.
    #[field(skip)]
    #[br(calc = bit_field(first, 0, 12))]
    #[bw(ignore)]
    state_num: u16,
    /// `reserved1`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 12, 1) != 0)]
    #[bw(ignore)]
    reserved1: bool,
    /// `id`, 16 bits.
    #[field(skip)]
    #[br(calc = bit_field(first, 13, 16))]
    #[bw(ignore)]
    id: u16,
    /// `fog`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 29, 1) != 0)]
    #[bw(ignore)]
    fog: bool,
    /// `tangent`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 30, 1) != 0)]
    #[bw(ignore)]
    tangent: bool,
    /// `half_lambert`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 31, 1) != 0)]
    #[bw(ignore)]
    half_lambert: bool,
    #[field(
        bits = "stencil_ref:8, alphatest_ref:8, polygon_offset:4, alphatest:1, alphatest_func:3, \
                draw_pass:5, layer_id:2, deferred_lighting:1",
        member_offset = 0x20
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "stencil_ref", value: (*stencil_ref).into(), width: 8 },
        Bits { name: "alphatest_ref", value: (*alphatest_ref).into(), width: 8 },
        Bits { name: "polygon_offset", value: (*polygon_offset).into(), width: 4 },
        Bits { name: "alphatest", value: (*alphatest).into(), width: 1 },
        Bits { name: "alphatest_func", value: (*alphatest_func).into(), width: 3 },
        Bits { name: "draw_pass", value: (*draw_pass).into(), width: 5 },
        Bits { name: "layer_id", value: (*layer_id).into(), width: 2 },
        Bits { name: "deferred_lighting", value: (*deferred_lighting).into(), width: 1 },
    ]))]
    second: u32,
    /// `stencil_ref`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 0, 8))]
    #[bw(ignore)]
    stencil_ref: u8,
    /// `alphatest_ref`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 8, 8))]
    #[bw(ignore)]
    alphatest_ref: u8,
    /// `polygon_offset`, 4 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 16, 4))]
    #[bw(ignore)]
    polygon_offset: u8,
    /// `alphatest`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(second, 20, 1) != 0)]
    #[bw(ignore)]
    alphatest: bool,
    /// `alphatest_func`, 3 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 21, 3))]
    #[bw(ignore)]
    alphatest_func: u8,
    /// `draw_pass`, 5 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 24, 5))]
    #[bw(ignore)]
    draw_pass: u8,
    /// `layer_id`, 2 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 29, 2))]
    #[bw(ignore)]
    layer_id: u8,
    /// `deferred_lighting`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(second, 31, 1) != 0)]
    #[bw(ignore)]
    deferred_lighting: bool,
    #[field(kind = "MtFloat4", member_offset = 0x24)]
    blend_factor: [f32; 4],
    /// The size of its animation list.
    #[field(member_offset = 0x34)]
    animation_bufsize: u32,
    /// `states`: the state block's offset from the data's start, `None` for a null pointer.
    #[field(member_offset = 0x38)]
    #[brw(args_raw = RelBounds { what: "states", ..data })]
    states: RelOffset,
    /// `animation_list`: the animation list's offset from the data's start, `None` for none.
    #[field(member_offset = 0x40)]
    #[brw(args_raw = RelBounds { what: "animation_list", ..data })]
    animation_list: RelOffset,
}

/// The sizes and offsets the writer computes for one material.
struct Computed {
    state_bufsize: u32,
    state_num: u16,
    animation_bufsize: u32,
    states: RelOffset,
    animation_list: RelOffset,
}

impl MaterialRecord {
    /// The record of `info`, its blocks at `computed`.
    fn of(info: &MaterialInfo, computed: &Computed) -> Self {
        Self {
            dti: info.dti,
            name: info.name,
            state_bufsize: computed.state_bufsize,
            bsstate: info.bsstate,
            dsstate: info.dsstate,
            rsstate: info.rsstate,
            state_num: computed.state_num,
            reserved1: info.reserved1,
            id: info.id,
            fog: info.fog,
            tangent: info.tangent,
            half_lambert: info.half_lambert,
            stencil_ref: info.stencil_ref,
            alphatest_ref: info.alphatest_ref,
            polygon_offset: info.polygon_offset,
            alphatest: info.alphatest,
            alphatest_func: info.alphatest_func,
            draw_pass: info.draw_pass,
            layer_id: info.layer_id,
            deferred_lighting: info.deferred_lighting,
            blend_factor: info.blend_factor,
            animation_bufsize: computed.animation_bufsize,
            states: computed.states,
            animation_list: computed.animation_list,
        }
    }

    /// The material this record gives with its blocks.
    fn info(&self, states: StateBlock, animation: Option<AnimationList>) -> MaterialInfo {
        MaterialInfo {
            dti: self.dti,
            name: self.name,
            bsstate: self.bsstate,
            dsstate: self.dsstate,
            rsstate: self.rsstate,
            reserved1: self.reserved1,
            id: self.id,
            fog: self.fog,
            tangent: self.tangent,
            half_lambert: self.half_lambert,
            stencil_ref: self.stencil_ref,
            alphatest_ref: self.alphatest_ref,
            polygon_offset: self.polygon_offset,
            alphatest: self.alphatest,
            alphatest_func: self.alphatest_func,
            draw_pass: self.draw_pass,
            layer_id: self.layer_id,
            deferred_lighting: self.deferred_lighting,
            blend_factor: self.blend_factor,
            states,
            animation,
        }
    }
}

/// `value` as a `usize` index.
fn index(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// The material data: its bytes, and the file offset they start at.
struct Data {
    bytes: Vec<u8>,
    start: u64,
}

impl Data {
    fn end(&self) -> u64 {
        self.start.saturating_add(crate::wide(self.bytes.len()))
    }

    /// The bytes from file offset `from` to `to`.
    fn get(&self, from: u64, to: u64) -> Option<&[u8]> {
        let from = index(from.checked_sub(self.start)?);
        let to = index(to.checked_sub(self.start)?);
        self.bytes.get(from..to)
    }

    /// The bytes from `from` to `to`, refused unless each is zero.
    fn zeros(&self, from: u64, to: u64) -> BinResult<()> {
        let bytes = self.get(from, to).unwrap_or_default();
        match bytes.iter().position(|byte| *byte != 0) {
            None => Ok(()),
            Some(at) => {
                let at = from.saturating_add(crate::wide(at));
                Err(refused(
                    at,
                    Error::NonZero {
                        what: "the padding between a material's blocks",
                        at: index(at),
                    },
                ))
            }
        }
    }

    /// The animation list of `size` bytes at `place`, and its fill: the bytes after it to the
    /// last 0xcd before `next`, the next list's start, or the data's end.
    fn animation_list(&self, place: u64, size: u32, next: Option<u64>) -> BinResult<AnimationList> {
        let block = self.block(place, size, "an animation list")?;
        let mut list = AnimationList::read(block).map_err(|refusal| rebased(place, refusal))?;
        let end = place.saturating_add(size.into());
        let tail = self
            .get(end, next.unwrap_or_else(|| self.end()).max(end))
            .unwrap_or_default();
        let fill = tail
            .iter()
            .rposition(|byte| *byte == FILL_BYTE)
            .map_or(0, |last| last + 1);
        list.fill = tail.get(..fill).unwrap_or_default().to_vec();
        Ok(list)
    }

    /// The data's end checked to be `end`, zeros from `cursor`.
    fn ends(&self, cursor: u64, end: u64) -> BinResult<()> {
        if self.end() < end {
            return Err(refused(
                self.end(),
                Error::Truncated {
                    what: "the padding at the end of the material data",
                    at: index(self.end()),
                },
            ));
        }
        self.zeros(cursor, end)?;
        if self.end() > end {
            return Err(refused(
                end,
                Error::Trailing {
                    at: index(end),
                    count: index(self.end() - end),
                },
            ));
        }
        Ok(())
    }

    /// The `len` bytes of the block at `at`, refused as `what` past the data's end.
    fn block(&self, at: u64, len: u32, what: &'static str) -> BinResult<&[u8]> {
        self.get(at, at.saturating_add(len.into())).ok_or_else(|| {
            refused(
                at,
                Error::Truncated {
                    what,
                    at: index(at),
                },
            )
        })
    }
}

/// A block's refusal at `at` from its start, `base` in the file, its position made the file's.
fn rebased(base: u64, (at, error): (usize, Error)) -> binrw::Error {
    let file = |at: usize| index(base.saturating_add(crate::wide(at)));
    let error = match error {
        Error::Truncated { what, at } => Error::Truncated { what, at: file(at) },
        Error::NonZero { what, at } => Error::NonZero { what, at: file(at) },
        other => other,
    };
    refused(base.saturating_add(crate::wide(at)), error)
}

/// The refusal of an offset at `at` that holds `found` where the layout puts `expected`.
fn misplaced(what: &'static str, at: u64, found: Option<u64>, expected: u64) -> binrw::Error {
    refused(
        at,
        Error::Unexpected {
            what,
            at: index(at),
            found: found.unwrap_or(0),
            expected,
        },
    )
}

/// `count` `MATERIAL_INFO`s, then the data to the end of the file: each record's blocks, read
/// where the layout puts them; `start` is where the data starts.
#[binrw::parser(reader, endian)]
pub(super) fn read(count: u32, ctx: ReadContext, start: u64) -> BinResult<Vec<MaterialInfo>> {
    let table = position(reader)?;
    let bounds = RelBounds::new(ctx, start, None, "the material data");
    let records = (0..count)
        .map(|_| MaterialRecord::read_options(reader, endian, bounds))
        .collect::<BinResult<Vec<_>>>()?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(binrw::Error::Io)?;
    let data = Data { bytes, start };
    let record_at = |material: usize, member: u64| {
        table.saturating_add(
            crate::wide(material)
                .saturating_mul(MATERIAL_INFO)
                .saturating_add(member),
        )
    };
    let offset = |relative: RelOffset| relative.0.map(|at| start.saturating_add(at.into()));
    let mut cursor = start;
    let mut blocks = Vec::with_capacity(records.len());
    for (material, record) in records.iter().enumerate() {
        let place = cursor.next_multiple_of(STATE_ALIGN);
        let found = offset(record.states);
        if found != Some(place) {
            let at = record_at(material, STATES_AT);
            return Err(misplaced("MATERIAL_INFO::states", at, found, place));
        }
        if record.state_bufsize == 0 && record.state_num == 0 {
            blocks.push(StateBlock::default());
            continue;
        }
        data.zeros(cursor, place)?;
        let block = data.block(place, record.state_bufsize, "a state block")?;
        let states = StateBlock::read(block, usize::from(record.state_num))
            .map_err(|refusal| rebased(place, refusal))?;
        blocks.push(states);
        cursor = place.saturating_add(record.state_bufsize.into());
    }
    let starts: Vec<Option<u64>> = records
        .iter()
        .map(|record| offset(record.animation_list))
        .collect();
    let mut last = STATE_ALIGN;
    let mut materials = Vec::with_capacity(records.len());
    for ((material, record), states) in records.iter().enumerate().zip(blocks) {
        let size = record.animation_bufsize;
        let found = starts.get(material).copied().flatten();
        let animation = match (found, size) {
            (None, 0) => None,
            (Some(_), 1..) => {
                let place = cursor.next_multiple_of(ANIMATION_ALIGN);
                if found != Some(place) {
                    let at = record_at(material, ANIMATION_LIST_AT);
                    return Err(misplaced("MATERIAL_INFO::animation_list", at, found, place));
                }
                data.zeros(cursor, place)?;
                let next = starts
                    .get(material + 1..)
                    .and_then(|after| after.iter().flatten().next().copied());
                let list = data.animation_list(place, size, next)?;
                cursor = place
                    .saturating_add(size.into())
                    .saturating_add(crate::wide(list.fill.len()));
                last = ANIMATION_ALIGN;
                Some(list)
            }
            _ => {
                return Err(refused(
                    record_at(material, ANIMATION_LIST_AT),
                    ANIMATION_LIST,
                ));
            }
        };
        materials.push(record.info(states, animation));
    }
    data.ends(cursor, cursor.next_multiple_of(last))?;
    Ok(materials)
}

/// The material data laid out from `start`: its bytes, each material's computed sizes and
/// offsets.
fn layout(materials: &[MaterialInfo], start: u64) -> Result<(Vec<u8>, Vec<Computed>), Error> {
    let relative = |at: u64| {
        u32::try_from(at - start)
            .map(|at| RelOffset(Some(at)))
            .map_err(|_| Error::Overflow {
                what: "the material data",
            })
    };
    let size = |len: usize, what| u32::try_from(len).map_err(|_| Error::Overflow { what });
    let mut bytes = Vec::new();
    let mut computed = Vec::with_capacity(materials.len());
    let mut cursor = start;
    for material in materials {
        let place = cursor.next_multiple_of(STATE_ALIGN);
        let state_bufsize = size(material.states.size(), "MATERIAL_INFO::state_bufsize")?;
        if state_bufsize != 0 {
            bytes.resize(index(place - start), 0);
            material.states.write(&mut bytes)?;
            cursor = start.saturating_add(crate::wide(bytes.len()));
        }
        computed.push(Computed {
            state_bufsize,
            state_num: u16::try_from(material.states.states.len())
                .ok()
                .filter(|count| *count <= 0xfff)
                .ok_or(Error::Overflow {
                    what: "MATERIAL_INFO::state_num",
                })?,
            animation_bufsize: 0,
            states: relative(place)?,
            animation_list: RelOffset(None),
        });
    }
    let mut last = STATE_ALIGN;
    for (material, computed) in materials.iter().zip(&mut computed) {
        let Some(list) = &material.animation else {
            continue;
        };
        if !list.fill.is_empty() && list.fill.last() != Some(&FILL_BYTE) {
            return Err(FILL);
        }
        let place = cursor.next_multiple_of(ANIMATION_ALIGN);
        bytes.resize(index(place - start), 0);
        list.write(&mut bytes)?;
        computed.animation_bufsize = size(
            bytes.len() - index(place - start),
            "MATERIAL_INFO::animation_bufsize",
        )?;
        computed.animation_list = relative(place)?;
        bytes.extend_from_slice(&list.fill);
        cursor = start.saturating_add(crate::wide(bytes.len()));
        last = ANIMATION_ALIGN;
    }
    bytes.resize(index(cursor.next_multiple_of(last) - start), 0);
    Ok((bytes, computed))
}

/// The `MATERIAL_INFO`s, then the data from `start`, laid out by [`layout`].
#[binrw::writer(writer, endian)]
#[expect(
    clippy::ptr_arg,
    reason = "binrw's writer takes the field by reference"
)]
pub(super) fn write(materials: &Vec<MaterialInfo>, ctx: ReadContext, start: u64) -> BinResult<()> {
    let pos = position(writer)?;
    let (bytes, computed) = layout(materials, start).map_err(|error| refused(pos, error))?;
    let end = start.saturating_add(crate::wide(bytes.len()));
    let bounds = RelBounds::new(ctx, start, Some(end), "the material data");
    for (material, computed) in materials.iter().zip(computed) {
        MaterialRecord::of(material, &computed).write_options(writer, endian, bounds)?;
    }
    writer.write_all(&bytes).map_err(binrw::Error::Io)
}
