//! What every resource shares: the [`Resource`] trait (a class's name, extension, PS4 route and
//! version, with the read and write every class goes through), the binary building blocks its
//! records are made of ([`Magic`], [`Version16`], [`Version32`], [`Word`], [`Zeros`],
//! [`RelOffset`], [`Rest`], [`Payload`]), the reading context they take ([`Ctx`]), and field tables
//! ([`FieldTable`], [`FieldType`], [`FieldRows`]).
//!
//! Two macros build a class from its binrw declaration: `#[derive(FieldTable)]`, placed before
//! `#[binrw]`, lists a record's fields; `#[resource(…)]` makes a version enum a [`Resource`].

mod binary;
mod derived;
mod error;
mod fields;
mod payload;
mod resource;

pub use crate::pc32::Crossing;
pub use binary::{
    Align, Bits, Computed, Ctx, Magic, NullOffset, Place, Placed, Ps4Zeros, RelBounds, RelOffset,
    Rest, SignedWord, Version16, Version32, Word, Zeros, bit_field, count, pack_bits,
};
pub(crate) use binary::{at, position, refused, stream_end};
pub(crate) use ddon_client_derive::model;
pub use ddon_client_derive::{FieldTable, resource};
pub(crate) use derived::{
    Ranged, derived, index_in, placed_refusal, placed_size, starts, write_checked, write_ranged,
};
pub use error::{emit_binrw, parse_binrw};
pub use fields::{FieldRows, FieldTable, FieldType};
pub use payload::{Payload, PayloadSize, SizedPayload};
pub use resource::{Family, KNOWN_VERSION, Parsed, Ps4Route, Resource, VersionStatus, version16};

/// jamcrc, CRC-32 with its final inversion left out: `MtCRC::getCRC(name, 0xffffffff)`.
pub(crate) const JAMCRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_JAMCRC);
