//! An rStartPos file of two start positions, its graph's values typed: the database the season 2
//! client's files declare (`rStartPos`, its `InfoList` an `MtArray`, each item an
//! `rStartPos::Info`), and one `rStartPos::Info` per position.

use ddon_client::tbl2::types::F32;
use ddon_client::xfs::{Bytes, ObjectType, Property, StartPos, TypedClass, TypedValues, TypedXfs};

/// `rStartPos`'s DTI id.
pub const START_POS: u32 = 0x671f_21da;
/// `MtArray`'s DTI id.
pub const ARRAY: u32 = 0x7113_4d41;
/// `rStartPos::Info`'s DTI id.
pub const INFO: u32 = 0x6f5c_7d88;

/// A property record of `name`, its type `kind` and its values `bytes` wide.
fn record(name: &str, kind: u8, bytes: Bytes) -> Property {
    Property {
        name: name.into(),
        kind,
        attr: 0,
        bytes,
        disable: false,
        offset: 0,
        count: 0,
        setter: 0,
        setcount: 0,
    }
}

/// The database: `rStartPos` (`mQuality`, a u32; `InfoList`, a class), `MtArray`
/// (`mAutoDelete`, a bool; `mpArray`, class references) and `rStartPos::Info` (`Pos` and
/// `OfsPos`, vector3s; `Ang` and `OfsAng`, f32s).
pub fn objects() -> Vec<ObjectType> {
    let object = |dti, properties| ObjectType {
        dti,
        init: false,
        reserved: 0,
        properties,
    };
    vec![
        object(
            START_POS,
            vec![
                record("mQuality", 6, Bytes::Fixed(4)),
                record("InfoList", 1, Bytes::Pointer),
            ],
        ),
        object(
            ARRAY,
            vec![
                record("mAutoDelete", 3, Bytes::Fixed(1)),
                record("mpArray", 2, Bytes::Pointer),
            ],
        ),
        object(
            INFO,
            vec![
                record("Pos", 20, Bytes::Fixed(16)),
                record("Ang", 12, Bytes::Fixed(4)),
                record("OfsPos", 20, Bytes::Fixed(16)),
                record("OfsAng", 12, Bytes::Fixed(4)),
            ],
        ),
    ]
}

/// A start position at `pos` facing `ang`, with one offset of `pos` and `ang` each.
pub fn position(id: u16, pos: [f32; 3], ang: f32) -> TypedClass {
    let vector = |[x, y, z]: [f32; 3]| vec![F32(x), F32(y), F32(z), F32(0.0)];
    TypedClass::Instance {
        object: 2,
        id,
        properties: vec![
            TypedValues::Floats(vec![vector(pos)]),
            TypedValues::F32(vec![F32(ang)]),
            TypedValues::Floats(vec![vector([1.0, 0.0, -1.0])]),
            TypedValues::F32(vec![F32(0.25)]),
        ],
    }
}

/// An rStartPos of `positions`.
pub fn start_pos(positions: Vec<TypedClass>) -> StartPos {
    let count = u32::try_from(positions.len()).expect("a few positions");
    StartPos::V15(TypedXfs {
        minor_version: 2,
        max_object_id: 2 + count,
        reserved: 0,
        objects: objects(),
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Unsigned(vec![1]),
                TypedValues::Classes(vec![TypedClass::Instance {
                    object: 1,
                    id: 1,
                    properties: vec![
                        TypedValues::Bool(vec![true]),
                        TypedValues::Classes(positions),
                    ],
                }]),
            ],
        },
    })
}

/// An rStartPos of two positions: at (100, 5, -20) facing 1.5, and at (-3, 0, 7) facing -0.5.
pub fn two_positions() -> StartPos {
    start_pos(vec![
        position(2, [100.0, 5.0, -20.0], 1.5),
        position(3, [-3.0, 0.0, 7.0], -0.5),
    ])
}
