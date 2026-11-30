//! What every resource shares: the [`Resource`] trait (a class's name, extension, PS4 route and
//! version, with the read and write every class goes through), the binary building blocks its
//! records are made of ([`Magic`], [`Version16`], [`Version32`], [`Word`], [`Zeros`],
//! [`RelOffset`], [`Rest`]) and the reading context they take ([`Ctx`]).

mod binary;
mod error;
mod resource;

pub use crate::pc32::Crossing;
pub use binary::{Ctx, Magic, RelOffset, Rest, Version16, Version32, Word, Zeros};
pub use error::parse_binrw;
pub use resource::{Family, FieldTable, Parsed, Ps4Route, Resource, VersionStatus, version16};
