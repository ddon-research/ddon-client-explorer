//! binrw's errors as this crate's [`Error`], keeping the position each one names.

use super::binary::Ctx;
use super::resource::Parsed;
use crate::Error;
use binrw::BinRead;
use std::io::{Cursor, ErrorKind};

impl From<&binrw::Error> for Error {
    fn from(error: &binrw::Error) -> Self {
        let error = error.root_cause();
        if let Some(refusal) = error.custom_err::<Self>() {
            return refusal.clone();
        }
        let at = |pos: &u64| Some(usize::try_from(*pos).unwrap_or(usize::MAX));
        match error {
            binrw::Error::BadMagic { pos, found } => Self::Binary {
                at: at(pos),
                why: format!("the magic is {found:?}"),
            },
            binrw::Error::AssertFail { pos, message } => Self::Binary {
                at: at(pos),
                why: message.clone(),
            },
            binrw::Error::Custom { pos, err } => Self::Binary {
                at: at(pos),
                why: format!("{err:?}"),
            },
            binrw::Error::NoVariantMatch { pos } => Self::Binary {
                at: at(pos),
                why: "no variant matches".to_owned(),
            },
            binrw::Error::EnumErrors {
                pos,
                variant_errors,
            } => Self::Binary {
                at: at(pos),
                why: variant_errors
                    .iter()
                    .map(|(variant, error)| format!("{variant}: {}", Self::from(error)))
                    .collect::<Vec<_>>()
                    .join("; "),
            },
            binrw::Error::Io(io) => Self::Binary {
                at: None,
                why: if io.kind() == ErrorKind::UnexpectedEof {
                    "it runs past the end".to_owned()
                } else {
                    io.to_string()
                },
            },
            other => Self::Binary {
                at: None,
                why: other.to_string(),
            },
        }
    }
}

impl From<binrw::Error> for Error {
    fn from(error: binrw::Error) -> Self {
        Self::from(&error)
    }
}

/// Reads a `T` from the start of `bytes`, little-endian, in `ctx`, with the offset after it.
/// A read that runs past the end is [`Error::Truncated`] at the start of the record it was in
/// (binrw moves back there), `what` naming the outermost record.
pub fn parse_binrw<T>(bytes: &[u8], ctx: Ctx, what: &'static str) -> Result<Parsed<T>, Error>
where
    T: for<'a> BinRead<Args<'a> = Ctx>,
{
    let mut cursor = Cursor::new(bytes);
    match T::read_le_args(&mut cursor, ctx) {
        Ok(value) => Ok(Parsed {
            value,
            end: usize::try_from(cursor.position()).unwrap_or(usize::MAX),
        }),
        Err(error) => {
            if let binrw::Error::Io(io) = error.root_cause()
                && io.kind() == ErrorKind::UnexpectedEof
            {
                return Err(Error::Truncated {
                    what,
                    at: usize::try_from(cursor.position()).unwrap_or(usize::MAX),
                });
            }
            Err(error.into())
        }
    }
}
