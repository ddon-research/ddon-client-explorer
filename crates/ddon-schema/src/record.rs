//! A pointer-free record read by its fields: a table of DWARF's members (name and type, in
//! declaration order, packed as the file holds them) gives each value's width, and the model
//! keeps the values by name.
//!
//! A class keeps such a record where the load copies it whole (`r.read(&record, sizeof)`), so
//! the file's bytes are the members' in order. Its document form is a map from each member's
//! name to its value: an integer, a float (`crate::float`'s form, exact bits), or a list of
//! floats for a vector type. The writer takes the members in the table's order and refuses a
//! missing, extra or misplaced one, or a value its type cannot hold.

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow};
use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Cow;
use std::fmt;

/// A member's type, by DWARF's spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    U8,
    S8,
    U16,
    S16,
    U32,
    S32,
    F32,
    /// `count` consecutive `f32`s: `MtEaseCurve` (2), `MtFloat3` (3), `MtVector3` (4),
    /// `MtAABB` (8), `MtAABB4` (24), or an array of them or of `f32`.
    Floats(usize),
    /// An array of `count` integers of one type: `u16[3]`, or `MtPoint` (two `s32`s).
    Ints(Int, usize),
}

/// An integer type: its width and sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Int {
    width: usize,
    signed: bool,
}

impl Kind {
    fn of(spelling: &str) -> Result<Self, Error> {
        if let Some((base, count)) = spelling
            .strip_suffix(']')
            .and_then(|array| array.split_once('['))
        {
            let count = count.parse::<usize>().map_err(|_| unknown())?;
            return match Self::of(base)? {
                Self::F32 => Ok(Self::Floats(count)),
                Self::Floats(floats) => Ok(Self::Floats(floats * count)),
                kind => kind
                    .int()
                    .map(|int| Self::Ints(int, count))
                    .ok_or_else(unknown),
            };
        }
        Ok(match spelling {
            "u8" | "bool" => Self::U8,
            "s8" => Self::S8,
            "u16" => Self::U16,
            "s16" => Self::S16,
            "u32" => Self::U32,
            "s32" => Self::S32,
            "f32" => Self::F32,
            "MtEaseCurve" => Self::Floats(2),
            "MtFloat3" => Self::Floats(3),
            "MtVector3" | "MtFloat4" => Self::Floats(4),
            "MtAABB" => Self::Floats(8),
            "MtPoint" => Self::Ints(
                Int {
                    width: 4,
                    signed: true,
                },
                2,
            ),
            "MtAABB4" => Self::Floats(24),
            _ => return Err(unknown()),
        })
    }

    /// The integer type of a scalar integer kind.
    const fn int(self) -> Option<Int> {
        let (width, signed) = match self {
            Self::U8 => (1, false),
            Self::S8 => (1, true),
            Self::U16 => (2, false),
            Self::S16 => (2, true),
            Self::U32 => (4, false),
            Self::S32 => (4, true),
            Self::F32 | Self::Floats(_) | Self::Ints(..) => return None,
        };
        Some(Int { width, signed })
    }

    const fn width(self) -> usize {
        match self {
            Self::U8 | Self::S8 => 1,
            Self::U16 | Self::S16 => 2,
            Self::U32 | Self::S32 | Self::F32 => 4,
            Self::Floats(count) => 4 * count,
            Self::Ints(int, count) => int.width * count,
        }
    }
}

fn unknown() -> Error {
    Error::Invalid {
        what: "a record member's type",
        why: "it is not one the record reader knows the width of",
    }
}

impl Int {
    fn read(self, reader: &mut Reader<'_>, what: &'static str) -> Result<i64, Error> {
        let mut bytes = [0; 8];
        bytes[..self.width].copy_from_slice(reader.take(self.width, what)?);
        let value = i64::from_le_bytes(bytes);
        let unused = 64 - 8 * u32::try_from(self.width).unwrap_or(8);
        // Sign-extend from the type's width.
        Ok(if self.signed {
            value << unused >> unused
        } else {
            value
        })
    }

    fn write(self, writer: &mut Writer, value: i64, what: &'static str) -> Result<(), Error> {
        let bits = 8 * u32::try_from(self.width).unwrap_or(8);
        let (low, high) = if self.signed {
            (-(1i64 << (bits - 1)), (1i64 << (bits - 1)) - 1)
        } else {
            (0, (1i64 << bits) - 1)
        };
        if !(low..=high).contains(&value) {
            return Err(Error::Overflow { what });
        }
        writer
            .bytes
            .extend_from_slice(&value.to_le_bytes()[..self.width]);
        Ok(())
    }
}

/// A member: DWARF's name and type.
#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub name: &'static str,
    pub kind: &'static str,
}

/// The size of a record whose members are `members`.
#[cfg(test)]
pub(crate) fn size(members: &[Member]) -> Result<usize, Error> {
    members
        .iter()
        .map(|member| Kind::of(member.kind).map(Kind::width))
        .sum()
}

/// The field rows of `members` in `record`, their offsets in the file packed from 0 and in
/// memory `member_offset`'s.
pub(crate) fn field_rows(
    record: &'static str,
    members: &[Member],
    member_offset: impl Fn(usize) -> Option<usize>,
) -> Vec<FieldRow> {
    let mut at = 0;
    members
        .iter()
        .enumerate()
        .map(|(index, member)| {
            let width = Kind::of(member.kind).map_or(0, Kind::width);
            let row = FieldRow {
                record,
                name: member.name,
                kind: member.kind,
                offset: Some(at),
                width: Some(width),
                member_offset: member_offset(index),
            };
            at += width;
            row
        })
        .collect()
}

/// One member's value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Int(i64),
    Float(#[serde(with = "crate::float")] f32),
    Ints(Vec<i64>),
    Floats(Vec<Float>),
}

/// An `f32` with its exact bits, in a list.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Float(#[serde(with = "crate::float")] pub f32);

/// A record's values by member name, in the table's order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Record(pub Vec<(Cow<'static, str>, Value)>);

impl Record {
    /// Reads `members` where `reader` stands.
    pub(crate) fn read(reader: &mut Reader<'_>, members: &[Member]) -> Result<Self, Error> {
        let mut values = Vec::new();
        for member in members {
            let what = member.name;
            let kind = Kind::of(member.kind)?;
            let value = match kind {
                Kind::F32 => Value::Float(reader.f32(what)?),
                Kind::Floats(count) => {
                    let mut floats = Vec::new();
                    for _ in 0..count {
                        floats.push(Float(reader.f32(what)?));
                    }
                    Value::Floats(floats)
                }
                Kind::Ints(int, count) => {
                    let mut ints = Vec::new();
                    for _ in 0..count {
                        ints.push(int.read(reader, what)?);
                    }
                    Value::Ints(ints)
                }
                _ => match kind.int() {
                    Some(int) => Value::Int(int.read(reader, what)?),
                    None => return Err(unknown()),
                },
            };
            values.push((Cow::Borrowed(member.name), value));
        }
        Ok(Self(values))
    }

    /// The record `bytes` hold, all of them, read as `members`.
    pub fn from_bytes(bytes: &[u8], members: &[Member]) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let record = Self::read(&mut reader, members)?;
        reader.finish()?;
        Ok(record)
    }

    /// Writes the values of `members`, which must be the record's, in order.
    pub(crate) fn write(&self, writer: &mut Writer, members: &[Member]) -> Result<(), Error> {
        if self.0.len() != members.len() {
            return Err(Error::Invalid {
                what: "a record",
                why: "it does not hold one value per member of its type",
            });
        }
        for ((name, value), member) in self.0.iter().zip(members) {
            if name != member.name {
                return Err(Error::Invalid {
                    what: member.name,
                    why: "the record names another member in its place",
                });
            }
            write_value(writer, value, Kind::of(member.kind)?, member.name)?;
        }
        Ok(())
    }

    /// The value of the member `name`.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(member, _)| member == name)
            .map(|(_, value)| value)
    }
}

fn write_value(
    writer: &mut Writer,
    value: &Value,
    kind: Kind,
    what: &'static str,
) -> Result<(), Error> {
    match (kind, value) {
        (Kind::F32, Value::Float(float)) => writer.f32(*float),
        (Kind::Floats(count), Value::Floats(floats)) if floats.len() == count => {
            for float in floats {
                writer.f32(float.0);
            }
        }
        (Kind::Ints(int, count), Value::Ints(ints)) if ints.len() == count => {
            for value in ints {
                int.write(writer, *value, what)?;
            }
        }
        (kind, Value::Int(value)) if kind.int().is_some() => {
            kind.int()
                .map_or(Ok(()), |int| int.write(writer, *value, what))?;
        }
        _ => {
            return Err(Error::Invalid {
                what,
                why: "its value is not one its type holds",
            });
        }
    }
    Ok(())
}

impl Serialize for Record {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Record {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Members)
    }
}

/// Reads a map in its document's order.
struct Members;

impl<'de> Visitor<'de> for Members {
    type Value = Record;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a map from each member's name to its value")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Record, A::Error> {
        let mut values = Vec::new();
        while let Some((name, value)) = map.next_entry::<String, Value>()? {
            values.push((Cow::Owned(name), value));
        }
        Ok(Record(values))
    }
}

#[cfg(test)]
mod tests {
    use super::{Float, Member, Record, Value, field_rows, size};
    use crate::Error;
    use crate::stream::{Reader, Writer};
    use rstest::rstest;

    const MEMBERS: [Member; 10] = [
        Member {
            name: "a",
            kind: "u8",
        },
        Member {
            name: "b",
            kind: "s8",
        },
        Member {
            name: "c",
            kind: "u16",
        },
        Member {
            name: "d",
            kind: "s16",
        },
        Member {
            name: "e",
            kind: "u32",
        },
        Member {
            name: "f",
            kind: "s32",
        },
        Member {
            name: "g",
            kind: "f32",
        },
        Member {
            name: "h",
            kind: "MtEaseCurve",
        },
        Member {
            name: "i",
            kind: "s16[2]",
        },
        Member {
            name: "j",
            kind: "MtAABB[1]",
        },
    ];

    fn bytes() -> Vec<u8> {
        let mut bytes = vec![0xff, 0x80, 0xff, 0xff, 0x00, 0x80];
        bytes.extend(u32::MAX.to_le_bytes());
        bytes.extend(i32::MIN.to_le_bytes());
        bytes.extend(1.5f32.to_le_bytes());
        bytes.extend(f32::NEG_INFINITY.to_le_bytes());
        bytes.extend((-0.0f32).to_le_bytes());
        bytes.extend([0xfe, 0xff, 0x01, 0x00]);
        bytes.extend([0x3f; 32]);
        bytes
    }

    #[test]
    fn a_record_round_trips_through_its_bytes_and_a_document() {
        let bytes = bytes();
        assert_eq!(size(&MEMBERS), Ok(bytes.len()));
        let mut reader = Reader::new(&bytes);
        let record = Record::read(&mut reader, &MEMBERS).expect("reads");
        assert_eq!(record.get("b"), Some(&Value::Int(-128)));
        assert_eq!(
            record.get("h"),
            Some(&Value::Floats(vec![Float(f32::NEG_INFINITY), Float(-0.0)]))
        );
        assert_eq!(record.get("i"), Some(&Value::Ints(vec![-2, 1])));
        let json = serde_json::to_string(&record).expect("serializes");
        let back: Record = serde_json::from_str(&json).expect("and back");
        let mut writer = Writer::default();
        back.write(&mut writer, &MEMBERS).expect("writes");
        assert_eq!(writer.bytes, bytes);
        let rows = field_rows("R", &MEMBERS, Some);
        assert_eq!(rows[7].offset, Some(18));
        assert_eq!(rows[7].width, Some(8));
    }

    fn spoiled(spoil: fn(&mut Record)) -> Result<(), Error> {
        let bytes = bytes();
        let mut record = Record::read(&mut Reader::new(&bytes), &MEMBERS).expect("reads");
        spoil(&mut record);
        record.write(&mut Writer::default(), &MEMBERS)
    }

    #[rstest]
    #[case::a_member_missing(|r: &mut Record| { r.0.pop(); }, Error::Invalid { what: "a record", why: "it does not hold one value per member of its type" })]
    #[case::members_swapped(|r: &mut Record| r.0.swap(0, 1), Error::Invalid { what: "a", why: "the record names another member in its place" })]
    #[case::a_u8_past_its_width(|r: &mut Record| r.0[0].1 = Value::Int(256), Error::Overflow { what: "a" })]
    #[case::a_negative_unsigned(|r: &mut Record| r.0[2].1 = Value::Int(-1), Error::Overflow { what: "c" })]
    #[case::a_float_for_an_integer(|r: &mut Record| r.0[4].1 = Value::Float(1.0), Error::Invalid { what: "e", why: "its value is not one its type holds" })]
    #[case::an_array_element_past_its_width(|r: &mut Record| r.0[8].1 = Value::Ints(vec![0, 40_000]), Error::Overflow { what: "i" })]
    #[case::an_array_of_another_length(|r: &mut Record| r.0[8].1 = Value::Ints(vec![0]), Error::Invalid { what: "i", why: "its value is not one its type holds" })]
    #[case::a_curve_of_one_float(|r: &mut Record| r.0[7].1 = Value::Floats(vec![Float(1.0)]), Error::Invalid { what: "h", why: "its value is not one its type holds" })]
    fn a_record_its_type_cannot_hold_is_refused(
        #[case] spoil: fn(&mut Record),
        #[case] expected: Error,
    ) {
        assert_eq!(spoiled(spoil), Err(expected));
    }

    #[test]
    fn a_type_of_no_known_width_is_refused() {
        for kind in ["MtMatrix", "u8[x]", "MtMatrix[2]", "u16[2][2]"] {
            let members = [Member { name: "x", kind }];
            assert!(size(&members).is_err(), "{kind}");
            assert!(Record::read(&mut Reader::new(&[0; 64]), &members).is_err());
        }
    }
}
