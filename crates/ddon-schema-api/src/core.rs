//! What every resource shares: the [`Resource`] trait (a class's name, extension, PS4 route and
//! version, with the read and write every class goes through), the binary building blocks its
//! records are made of ([`Magic`], [`Version16`], [`Version32`], [`Word`], [`Zeros`], [`Fill`],
//! [`RelOffset`], [`Rest`], [`Payload`]), the reading context they take ([`ReadContext`]), and field tables
//! ([`FieldTable`], [`FieldType`], [`FieldRows`]).
//!
//! Two macros build a class from its binrw declaration: `#[derive(FieldTable)]`, placed before
//! `#[binrw]`, lists a record's fields; `#[resource(…)]` makes a version enum a [`Resource`].

mod binary;
mod crossing;
mod derived;
mod error;
mod fields;
mod payload;
mod resource;
mod text;

pub use binary::{
    Align, Bits, Computed, Fill, Magic, NullOffset, Place, Placed, Ps4Zeros, ReadContext,
    RelBounds, RelOffset, Rest, SignedWord, Version16, Version32, Word, Zeros, bit_field, count,
    pack_bits,
};
#[doc(hidden)]
pub use binary::{at, position, refused, stream_end};
pub use crossing::Crossing;
#[doc(hidden)]
pub use crossing::{NOT_NARROWED, Refused};
pub use ddon_schema_derive::{FieldTable, model, resource};
#[doc(hidden)]
pub use derived::{
    Ranged, derived, index_in, placed_refusal, placed_size, starts, write_checked, write_ranged,
};
pub use error::{emit_binrw, parse_binrw};
pub use fields::{FieldRows, FieldTable, FieldType};
pub use payload::{Payload, PayloadSize, SizedPayload};
pub use resource::{Family, KNOWN_VERSION, Parsed, Ps4Route, Resource, VersionStatus, version16};

/// jamcrc, CRC-32 with its final inversion left out: `MtCRC::getCRC(name, 0xffffffff)`.
#[doc(hidden)]
pub const JAMCRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_JAMCRC);
