//! rEffect2D (`.e2d`): a 2D effect's units and their parameters.
//!
//! `rEffect2D::save` (`rEffect2D.cpp`, its types in `rEffect2D.h`) writes `E2D_HEADER` (32
//! bytes: `Magic` 0x00443245, `Version` 0x20120306, `ParamBuffSize`, `ListNum`, `BaseFps` and
//! three words it writes as zero, `E2DHeader3214`, `E2DHeader3218` and `E2DHeader321c`), then
//! the `ParamBuffSize` bytes of `mpParamBuff`, nothing more, so a byte after them is refused
//! here. `rEffect2D::load` reads the whole file, refuses another magic or version, keeps
//! `BaseFps` and `ListNum` and copies `ParamBuffSize` bytes from after the header. The model
//! keeps the file's three words, so the round trip gives them back.
//!
//! The parameter buffer ([`Params`], laid out as [`effect_buffer`](crate::effect_buffer)
//! states) holds `E2D_UNIT` (448 bytes), then `ListNum` `E2D_INDEX` entries
//! (`rEffect2D::getE2DIndex`), each four index words, `GeneratorType`, `ParticleType`,
//! `LifeType` and `MoveType` with their records' offsets, then the records: every unit's
//! generator, then every unit's particle, every unit's life and every unit's move, each in the
//! order of the units, each record followed by its blocks ([`particle`] states theirs). A
//! record is never shared. A move of `MOVE_TYPE_NONE` and a life of `LIFE_TYPE_NONE` have no
//! record and the offset zero. The writer computes `ListNum`, `ParamBuffSize` and every offset
//! from that order. The records read here are `E2D_GENERATOR` (`GENERATOR_TYPE_SINGLE` and
//! `_LOOP`), `E2D_PARTICLE_SPRITE` and `E2D_PARTICLE_MODEL`, `E2D_LIFE_FRAME`
//! (`LIFE_TYPE_FRAME_ALPHA` and `_COLOR`), `E2D_LIFE_CURVEFRAME` (`LIFE_TYPE_CURVEFRAME_ALPHA`
//! and `_COLOR`), and `E2D_MOVE_ADD` and `E2D_MOVE_MUL`; another type code is refused, naming
//! its kind.
//!
//! The header is fixed-width (no pointer), so the two layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{
    FieldTable, FieldType, Ps4Route, ReadContext, Rest, at, count, position, refused, resource,
};
use crate::effect_buffer::{Block, TypedOffset, blocks_width, place};
use crate::tbl2::types::F32;
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

pub mod particle;
mod records;

pub use crate::effect_buffer::SimpleCurve;
pub use particle::{ModelParticle, Sprite};
pub use records::{
    Generator, LifeCurveframe, LifeFrame, Move, PathOffsets, RangeModes, SceneSize, Unit,
    UnitColor, UnitModes, UnitView,
};

/// A 2D effect file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rEffect2D",
    ext = "e2d",
    magic = 0x0044_3245_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "E2D_HEADER", magic = "Magic", version = "Version")]
pub enum Effect2D {
    /// `E2D_HEADER::Version`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x2012_0306_u32)]
    V20120306(Header),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x20120306's header after `Version`, and its parameter buffer.
#[derive(FieldTable)]
#[field_table(record = "E2D_HEADER")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    #[field(name = "ParamBuffSize", member_offset = 0x80)]
    #[br(temp)]
    #[bw(try_calc = params.size())]
    param_buff_size: u32,
    #[field(name = "ListNum", member_offset = 0x84)]
    #[br(temp)]
    #[bw(try_calc = count(params.entries.len(), "ListNum"))]
    list_num: u32,
    /// `BaseFps`.
    #[field(name = "BaseFps", member_offset = 0x70)]
    pub base_fps: F32,
    /// `E2DHeader3214`.
    #[field(name = "E2DHeader3214")]
    pub header_3214: u32,
    /// `E2DHeader3218`.
    #[field(name = "E2DHeader3218")]
    pub header_3218: u32,
    /// `E2DHeader321c`.
    #[field(name = "E2DHeader321c")]
    pub header_321c: u32,
    /// `mpParamBuff`: the unit, the index and the records, `ParamBuffSize` bytes.
    #[field(name = "mpParamBuff", member_offset = 0x78)]
    #[br(args_raw = ParamsArgs { list_num, buff_size: param_buff_size })]
    pub params: Params,
}

/// A unit's generator: `E2D_GENERATOR` by its `GENERATOR_TYPE`.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum GeneratorRecord {
    /// `GENERATOR_TYPE_SINGLE`.
    Single(Generator),
    /// `GENERATOR_TYPE_LOOP`.
    Loop(Generator),
}

/// A unit's particle, by its `PARTICLE_TYPE`.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Particle {
    /// `PARTICLE_TYPE_SPRITE`.
    Sprite(Box<Sprite>),
    /// `PARTICLE_TYPE_MODEL`.
    Model(Box<ModelParticle>),
}

/// A unit's life, by its `LIFE_TYPE`.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Life {
    /// `LIFE_TYPE_NONE`: no record.
    None,
    /// `LIFE_TYPE_FRAME_ALPHA`.
    FrameAlpha(LifeFrame),
    /// `LIFE_TYPE_FRAME_COLOR`.
    FrameColor(LifeFrame),
    /// `LIFE_TYPE_CURVEFRAME_ALPHA`.
    CurveframeAlpha(LifeCurveframe),
    /// `LIFE_TYPE_CURVEFRAME_COLOR`.
    CurveframeColor(LifeCurveframe),
}

/// A unit's move, by its `MOVE_TYPE`.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum MoveRecord {
    /// `MOVE_TYPE_NONE`: no record.
    None,
    /// `MOVE_TYPE_ADD`: `E2D_MOVE_ADD`.
    Add(Move),
    /// `MOVE_TYPE_MUL`: `E2D_MOVE_MUL`.
    Mul(Move),
}

/// A unit of the effect: its `E2D_INDEX` and the records it names.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The generator.
    pub generator: GeneratorRecord,
    /// The particle.
    pub particle: Particle,
    /// The life.
    pub life: Life,
    /// The move.
    pub moves: MoveRecord,
}

/// `mpParamBuff`: `E2D_UNIT`, then each unit's index entry and records.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Params {
    /// `E2D_UNIT`.
    pub unit: Box<Unit>,
    /// The units, `ListNum` of them.
    pub entries: Vec<Entry>,
}

/// What the buffer's read takes from the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamsArgs {
    /// `ListNum`.
    pub list_num: u32,
    /// `ParamBuffSize`.
    pub buff_size: u32,
}

/// An `E2D_INDEX`'s width.
const INDEX_WIDTH: usize = 16;

/// The names of an index entry's four kinds, in its order.
const KINDS: [&str; 4] = ["GeneratorType", "ParticleType", "LifeType", "MoveType"];

/// A record of the buffer, by reference.
enum RecordRef<'a> {
    Generator(&'a Generator),
    Sprite(&'a Sprite),
    Model(&'a ModelParticle),
    LifeFrame(&'a LifeFrame),
    LifeCurveframe(&'a LifeCurveframe),
    Move(&'a Move),
}

impl RecordRef<'_> {
    fn width(&self) -> usize {
        match self {
            Self::Generator(record) => record.width(),
            Self::Sprite(record) => record.width(),
            Self::Model(record) => record.width(),
            Self::LifeFrame(record) => record.width(),
            Self::LifeCurveframe(record) => record.width(),
            Self::Move(record) => record.width(),
        }
    }

    fn write<W: Write + Seek>(&self, writer: &mut W, endian: Endian) -> BinResult<()> {
        match self {
            Self::Generator(record) => record.write_options(writer, endian, ()),
            Self::Sprite(record) => record.write_options(writer, endian, ()),
            Self::Model(record) => record.write_options(writer, endian, ()),
            Self::LifeFrame(record) => record.write_options(writer, endian, ()),
            Self::LifeCurveframe(record) => record.write_options(writer, endian, ()),
            Self::Move(record) => record.write_options(writer, endian, ()),
        }
    }
}

/// An index word's type code and the record it names, if any.
type Slot<'a> = (u8, Option<RecordRef<'a>>);

impl Entry {
    /// The entry's four type codes and records, in the index's order.
    fn records(&self) -> [Slot<'_>; 4] {
        let generator = match &self.generator {
            GeneratorRecord::Single(record) => (0, Some(RecordRef::Generator(record))),
            GeneratorRecord::Loop(record) => (1, Some(RecordRef::Generator(record))),
        };
        let particle = match &self.particle {
            Particle::Sprite(record) => (0, Some(RecordRef::Sprite(record))),
            Particle::Model(record) => (4, Some(RecordRef::Model(record))),
        };
        let life = match &self.life {
            Life::None => (0, None),
            Life::FrameAlpha(record) => (1, Some(RecordRef::LifeFrame(record))),
            Life::FrameColor(record) => (2, Some(RecordRef::LifeFrame(record))),
            Life::CurveframeAlpha(record) => (7, Some(RecordRef::LifeCurveframe(record))),
            Life::CurveframeColor(record) => (8, Some(RecordRef::LifeCurveframe(record))),
        };
        let moves = match &self.moves {
            MoveRecord::None => (0, None),
            MoveRecord::Add(record) => (1, Some(RecordRef::Move(record))),
            MoveRecord::Mul(record) => (2, Some(RecordRef::Move(record))),
        };
        [generator, particle, life, moves]
    }
}

/// The refusal of a type code no record here reads.
fn unknown_type(kind: usize) -> Error {
    Error::Invalid {
        what: KINDS.get(kind).copied().unwrap_or("E2D_INDEX"),
        why: "no record of rEffect2D.h is read here for its type code",
    }
}

/// The records an entry reads, by kind.
#[derive(Default)]
struct ReadEntry {
    generator: Option<GeneratorRecord>,
    particle: Option<Particle>,
    life: Option<Life>,
    moves: Option<MoveRecord>,
}

impl ReadEntry {
    /// The record of `kind` and `type_code` at the reader.
    fn read<R: Read + Seek>(
        &mut self,
        reader: &mut R,
        endian: Endian,
        kind: usize,
        type_code: u8,
    ) -> BinResult<()> {
        let record = position(reader)?;
        match (kind, type_code) {
            (0, 0 | 1) => {
                let read = Generator::read_options(reader, endian, record)?;
                self.generator = Some(if type_code == 0 {
                    GeneratorRecord::Single(read)
                } else {
                    GeneratorRecord::Loop(read)
                });
            }
            (1, 0) => {
                let read = Sprite::read_options(reader, endian, ())?;
                self.particle = Some(Particle::Sprite(Box::new(read)));
            }
            (1, 4) => {
                let read = ModelParticle::read_options(reader, endian, ())?;
                self.particle = Some(Particle::Model(Box::new(read)));
            }
            (2, 1 | 2) => {
                let read = LifeFrame::read_options(reader, endian, record)?;
                self.life = Some(if type_code == 1 {
                    Life::FrameAlpha(read)
                } else {
                    Life::FrameColor(read)
                });
            }
            (2, 7 | 8) => {
                let read = LifeCurveframe::read_options(reader, endian, ())?;
                self.life = Some(if type_code == 7 {
                    Life::CurveframeAlpha(read)
                } else {
                    Life::CurveframeColor(read)
                });
            }
            (3, 1 | 2) => {
                let read = Move::read_options(reader, endian, record)?;
                self.moves = Some(if type_code == 1 {
                    MoveRecord::Add(read)
                } else {
                    MoveRecord::Mul(read)
                });
            }
            _ => return Err(refused(record, unknown_type(kind))),
        }
        Ok(())
    }

    fn entry(self, start: u64) -> BinResult<Entry> {
        Ok(Entry {
            generator: self
                .generator
                .ok_or_else(|| refused(start, unknown_type(0)))?,
            particle: self
                .particle
                .ok_or_else(|| refused(start, unknown_type(1)))?,
            life: self.life.unwrap_or(Life::None),
            moves: self.moves.unwrap_or(MoveRecord::None),
        })
    }
}

impl Params {
    /// The buffer's width, `ParamBuffSize`.
    pub fn size(&self) -> Result<u32, Error> {
        let (start, widths) = self.layout()?;
        count(start.saturating_add(blocks_width(&widths)), "ParamBuffSize")
    }

    /// The records' start and their widths, in the buffer's order of kinds and units.
    fn layout(&self) -> Result<(usize, Vec<Option<usize>>), Error> {
        let start = INDEX_WIDTH
            .checked_mul(self.entries.len())
            .and_then(|index| index.checked_add(records::UNIT_WIDTH))
            .ok_or(Error::Overflow { what: "ListNum" })?;
        let records: Vec<_> = self.entries.iter().map(Entry::records).collect();
        let widths = (0..KINDS.len())
            .flat_map(|kind| {
                records
                    .iter()
                    .map(move |entry| entry[kind].1.as_ref().map(RecordRef::width))
            })
            .collect();
        Ok((start, widths))
    }
}

impl BinRead for Params {
    type Args<'a> = ParamsArgs;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        ParamsArgs {
            list_num,
            buff_size,
        }: ParamsArgs,
    ) -> BinResult<Self> {
        let start = position(reader)?;
        let unit = Unit::read_options(reader, endian, ())?;
        let units = usize::try_from(list_num)
            .map_err(|_| refused(start, Error::Overflow { what: "ListNum" }))?;
        let mut index = Vec::new();
        for _ in 0..units {
            let mut words = [TypedOffset::from_word(0); 4];
            for word in &mut words {
                *word = TypedOffset::from_word(u32::read_options(reader, endian, ())?);
            }
            index.push(words);
        }
        let mut read: Vec<ReadEntry> = (0..units).map(|_| ReadEntry::default()).collect();
        for kind in 0..KINDS.len() {
            for (entry, words) in read.iter_mut().zip(&index) {
                let TypedOffset { type_code, offset } = words[kind];
                let pos = position(reader)?;
                if matches!((kind, type_code), (2 | 3, 0)) {
                    if offset != 0 {
                        return Err(refused(
                            pos,
                            Error::Invalid {
                                what: KINDS[kind],
                                why: "a type with no record names an offset",
                            },
                        ));
                    }
                    continue;
                }
                let expected = pos.saturating_sub(start);
                if u64::from(offset) != expected {
                    return Err(refused(
                        pos,
                        Error::Unexpected {
                            what: "an E2D_INDEX offset",
                            at: at(pos),
                            found: offset.into(),
                            expected,
                        },
                    ));
                }
                entry.read(reader, endian, kind, type_code)?;
            }
        }
        let end = position(reader)?;
        let width = end.saturating_sub(start);
        if width != u64::from(buff_size) {
            return Err(refused(
                end,
                Error::Unexpected {
                    what: "the records' end",
                    at: at(end),
                    found: width,
                    expected: buff_size.into(),
                },
            ));
        }
        let entries = read
            .into_iter()
            .map(|entry| entry.entry(start))
            .collect::<BinResult<Vec<_>>>()?;
        Ok(Self {
            unit: Box::new(unit),
            entries,
        })
    }
}

impl BinWrite for Params {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let fail = |error: Error| refused(pos, error);
        let (start, widths) = self.layout().map_err(fail)?;
        let offsets = place(start, &widths).map_err(fail)?;
        let units = self.entries.len();
        self.unit.write_options(writer, endian, ())?;
        let records: Vec<_> = self.entries.iter().map(Entry::records).collect();
        for (n, entry) in records.iter().enumerate() {
            for (kind, (type_code, _)) in entry.iter().enumerate() {
                TypedOffset {
                    type_code: *type_code,
                    offset: offsets.get(kind * units + n).copied().unwrap_or(0),
                }
                .to_word()
                .map_err(fail)?
                .write_options(writer, endian, ())?;
            }
        }
        for kind in 0..KINDS.len() {
            for entry in &records {
                if let Some(record) = &entry[kind].1 {
                    record.write(writer, endian)?;
                }
            }
        }
        Ok(())
    }
}

impl FieldType for Params {
    fn kind(_: ReadContext) -> &'static str {
        "E2D_UNIT, E2D_INDEX[ListNum], records"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
