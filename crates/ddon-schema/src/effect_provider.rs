//! rEffectProvider (`.epv`): which effects a unit plays and how, 1,882 loose files on the PC
//! client.
//!
//! `rEffectProvider::load` (`recompilation/src/DD_ONLINE/prog/rEffectProvider.cpp:33`) reads,
//! through an `MtDataReader` and `nDDOIO::readData`: the magic `epv\0` and `EP_VERSION` (20),
//! then three counted lists. The effect indices, each a counted list of `EffectElement`s: the
//! release version, `EFC_LIST_MAX` (8) rEffectList paths and `EFC_2D_MAX` (1) 2D path (each
//! `readData(r, path, 64)`, a string to its NUL), the resource and effect types and the
//! `EffectParam`'s values (a `bool` as a `u32` 0 or 1, `mWeatherOnBit` a `cBitSet<32>`); the
//! motion-synchronised effects (`EffectMotSyncParam`); the events (`EffectEventParam`).
//! `rEffectProvider::save` (line 229) writes the same values in the same order and names
//! them. Every read is one of [`crate::tbl2`]'s kinds, so the file is a list of its fields;
//! no value is a pointer, so the PC and PS4 layouts are the same bytes.

use crate::stream::{Reader, Writer};
use crate::tbl2::{Field, Kind, List, Value, read_record, write_record};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// The magic, `epv\0`.
pub const MAGIC: u32 = 0x0076_7065;
/// `EP_VERSION`.
pub const VERSION: u32 = 20;

/// An effect provider file: the three lists' values, each a [`Value::List`] of [`FIELDS`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectProvider {
    pub values: Vec<Value>,
}

const fn f(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        kind,
        member_offset: None,
    }
}

/// `EffectElement`'s reads, named by `save`'s getters.
const ELEMENT: &[Field] = &[
    f("EffectReleaseVer", Kind::U32),
    f("EffectList[0]", Kind::String),
    f("EffectList[1]", Kind::String),
    f("EffectList[2]", Kind::String),
    f("EffectList[3]", Kind::String),
    f("EffectList[4]", Kind::String),
    f("EffectList[5]", Kind::String),
    f("EffectList[6]", Kind::String),
    f("EffectList[7]", Kind::String),
    f("Effect2D[0]", Kind::String),
    f("ResourceType", Kind::U32),
    f("EffectType", Kind::U32),
    f("SetType", Kind::U32),
    f("EndType", Kind::U32),
    f("GroupFlag", Kind::U32),
    f("MaterialFlag", Kind::U32),
    f("Position", Kind::Vector3),
    f("CamOfs", Kind::Vector3),
    f("Direction", Kind::Vector3),
    f("DirectionAmp", Kind::Vector3),
    f("AxisType", Kind::U32),
    f("Order", Kind::U32),
    f("ParentNo", Kind::U32),
    f("JointNo", Kind::U32),
    f("PosType", Kind::U32),
    f("RotType", Kind::U32),
    f("DefaultColor", Kind::U32),
    f("DefaultColorRate", Kind::F32),
    f("DefaultColorMode", Kind::U32),
    f("AlphaScale", Kind::F32),
    f("LightPriority", Kind::U32),
    f("Scale", Kind::F32),
    f("ScaleAmp", Kind::F32),
    f("DeltaTimeCoef", Kind::F32),
    f("IncidenceAngleEnable", Kind::Bool32),
    f("LandSetEnable", Kind::Bool32),
    f("LandDirEnable", Kind::Bool32),
    f("OMMaterialEnable", Kind::Bool32),
    f("ZoneCorrectType", Kind::U32),
    f("LoopFrame", Kind::U32),
    f("E2DType", Kind::U32),
    f("LandLength", Kind::F32),
    f("CustomFlag", Kind::U32),
    f("ParentRelationFlag", Kind::U32),
    f("AdhesionDivideMax", Kind::U32),
    f("WeatherOnBit", Kind::Words),
    f("ZoneOnBit", Kind::U32),
    f("QuakeType", Kind::U32),
    f("CreateCost", Kind::U32),
    f("FinishFadeOutFrame", Kind::F32),
];

/// `EffectIndex`: its elements.
const INDEX: &[Field] = &[f(
    "EffectElement",
    Kind::List(List {
        element: "rEffectProvider::EffectElement",
        fields: ELEMENT,
    }),
)];

const MOT_SYNC: &[Field] = &[
    f("MotionNo", Kind::U32),
    f("BlendIndex", Kind::U32),
    f("StartFrame", Kind::F32),
    f("EndFrame", Kind::F32),
    f("Interval", Kind::F32),
    f("LeaveFlag", Kind::Bool32),
    f("SetOnceFlag", Kind::Bool32),
    f("EfcIndexNo", Kind::U32),
    f("EfcElementNo", Kind::U32),
];

const EVENT: &[Field] = &[
    f("EventWorkNo", Kind::U32),
    f("EfcIndexNo", Kind::U32),
    f("EfcElementNo", Kind::U32),
];

/// The file's reads after the version: the three counted lists.
pub const FIELDS: &[Field] = &[
    f(
        "EffectIndex",
        Kind::List(List {
            element: "rEffectProvider::EffectIndex",
            fields: INDEX,
        }),
    ),
    f(
        "MotSyncList",
        Kind::List(List {
            element: "rEffectProvider::EffectMotSyncParam",
            fields: MOT_SYNC,
        }),
    ),
    f(
        "EventList",
        Kind::List(List {
            element: "rEffectProvider::EffectEventParam",
            fields: EVENT,
        }),
    ),
];

impl EffectProvider {
    /// Reads an `.epv` file; both layouts are the same bytes.
    pub fn read(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("the version")?;
        expect("the version", 4, version.into(), VERSION.into())?;
        let values = read_record(FIELDS, &mut reader)?;
        reader.finish()?;
        Ok(Self { values })
    }

    /// Writes the file; both layouts are the same bytes.
    pub fn write(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        write_record(&self.values, FIELDS, &mut writer)?;
        Ok(writer.bytes)
    }

    /// The field table: the header, then each list's element fields from the element's start.
    pub fn field_table(_layout: Layout) -> Vec<FieldRow> {
        let mut rows = vec![
            row("rEffectProvider", "magic", "u32", Some(0), Some(4)),
            row("rEffectProvider", "version", "u32", Some(4), Some(4)),
        ];
        let lists = [
            ("rEffectProvider", FIELDS),
            ("rEffectProvider::EffectIndex", INDEX),
            ("rEffectProvider::EffectElement", ELEMENT),
            ("rEffectProvider::EffectMotSyncParam", MOT_SYNC),
            ("rEffectProvider::EffectEventParam", EVENT),
        ];
        for (record, fields) in lists {
            let mut at = Some(if record == "rEffectProvider" { 8 } else { 0 });
            for field in fields {
                let width = field.kind.width();
                rows.push(row(record, field.name, field.kind.name(), at, width));
                at = at.zip(width).map(|(at, width)| at + width);
            }
        }
        rows
    }
}

const fn row(
    record: &'static str,
    name: &'static str,
    kind: &'static str,
    offset: Option<usize>,
    width: Option<usize>,
) -> FieldRow {
    FieldRow {
        record,
        name,
        kind,
        offset,
        width,
        member_offset: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{ELEMENT, EffectProvider, FIELDS};
    use crate::tbl2::{Kind, Value};
    use crate::{Error, Layout, Text};
    use rstest::rstest;

    fn element(seed: u32) -> Vec<Value> {
        ELEMENT
            .iter()
            .map(|field| match field.kind {
                Kind::String => {
                    Value::String(Text::from(if seed == 0 { "" } else { "effect\\efl\\a" }))
                }
                Kind::Vector3 => Value::Vector3([0.0, -1.0, 2.5]),
                Kind::F32 => Value::F32(1.0),
                Kind::Bool32 => Value::Bool(seed % 2 == 1),
                Kind::Words => Value::Words(vec![seed]),
                _ => Value::U32(seed),
            })
            .collect()
    }

    fn provider(indices: u32, elements: u32) -> EffectProvider {
        let index = |_| vec![Value::List((0..elements).map(element).collect())];
        EffectProvider {
            values: vec![
                Value::List((0..indices).map(index).collect()),
                Value::List(vec![vec![
                    Value::U32(1),
                    Value::U32(2),
                    Value::F32(0.0),
                    Value::F32(10.0),
                    Value::F32(1.0),
                    Value::Bool(true),
                    Value::Bool(false),
                    Value::U32(0),
                    Value::U32(1),
                ]]),
                Value::List(vec![]),
            ],
        }
    }

    #[rstest]
    #[case::empty(provider(0, 0))]
    #[case::an_empty_index(provider(1, 0))]
    #[case::many(provider(3, 4))]
    fn a_provider_round_trips_in_both_layouts(#[case] model: EffectProvider) {
        let pc = model.write(Layout::Pc).expect("writes");
        for client in Layout::ALL {
            let read = EffectProvider::read(&pc, client).expect("reads");
            assert_eq!(read, model);
            assert_eq!(read.write(client).as_ref(), Ok(&pc));
        }
        let json = serde_json::to_string(&model).expect("serializes");
        assert_eq!(
            serde_json::from_str::<EffectProvider>(&json).expect("and back"),
            model
        );
        let rows = EffectProvider::field_table(Layout::Pc);
        assert_eq!(rows.len(), 2 + FIELDS.len() + 1 + ELEMENT.len() + 9 + 3);
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "the magic", at: 0 })]
    #[case::another_version(
        |mut b: Vec<u8>| { b[4] = 21; b },
        Error::Unexpected { what: "the version", at: 4, found: 21, expected: 20 }
    )]
    #[case::a_count_past_the_file(
        |mut b: Vec<u8>| { b[8] = 9; b },
        Error::Truncated { what: "a list's count", at: 8 }
    )]
    #[case::a_trailing_byte(
        |mut b: Vec<u8>| { b.push(0); b },
        Error::Trailing { at: 20, count: 1 }
    )]
    fn a_malformed_provider_is_refused(
        #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
        #[case] expected: Error,
    ) {
        let bytes = provider(0, 0).write(Layout::Pc).expect("writes");
        let bytes = [&bytes[..8], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]].concat();
        assert_eq!(
            EffectProvider::read(&spoil(bytes), Layout::Pc),
            Err(expected)
        );
    }
}
