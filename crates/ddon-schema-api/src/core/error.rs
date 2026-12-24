//! binrw's errors as this crate's [`Error`], keeping the position each one names.

use super::binary::ReadContext;
use super::resource::{KNOWN_VERSION, Parsed};
use crate::Error;
use binrw::{BinRead, BinWrite};
use std::io::{Cursor, ErrorKind};

impl From<&binrw::Error> for Error {
    fn from(error: &binrw::Error) -> Self {
        let error = decisive(error);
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
pub fn parse_binrw<T>(
    bytes: &[u8],
    ctx: ReadContext,
    what: &'static str,
) -> Result<Parsed<T>, Error>
where
    T: for<'a> BinRead<Args<'a> = ReadContext>,
{
    let mut cursor = Cursor::new(bytes);
    match T::read_le_args(&mut cursor, ctx) {
        Ok(value) => Ok(Parsed {
            value,
            end: usize::try_from(cursor.position()).unwrap_or(usize::MAX),
        }),
        Err(error) => {
            if let binrw::Error::Io(io) = decisive(&error)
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

/// Writes `value` little-endian in `ctx`.
pub fn emit_binrw<T>(value: &T, ctx: ReadContext) -> Result<Vec<u8>, Error>
where
    T: for<'a> BinWrite<Args<'a> = ReadContext>,
{
    let mut cursor = Cursor::new(Vec::new());
    value.write_le_args(&mut cursor, ctx)?;
    Ok(cursor.into_inner())
}

/// The error that decides a read. In a version enum's, it is the error of the one variant whose
/// version matched: the others refuse by their magic, and the raw variant by [`KNOWN_VERSION`].
/// Any other error decides itself.
fn decisive(error: &binrw::Error) -> &binrw::Error {
    let error = error.root_cause();
    if let binrw::Error::EnumErrors { variant_errors, .. } = error {
        let non_version: Vec<_> = variant_errors
            .iter()
            .map(|(_, error)| error.root_cause())
            .filter(|error| !refused_by_version(error))
            .collect();
        let build_matched: Vec<_> = non_version
            .iter()
            .copied()
            .filter(|error| {
                !matches!(
                    error.custom_err::<Error>(),
                    Some(Error::UnknownBuild { .. })
                )
            })
            .collect();
        let matched = if build_matched.is_empty() {
            non_version
        } else {
            build_matched
        };
        // One variant whose version and build matched decides; so does the first of several that
        // all ran past the end, since the file is short for each, and the first of several that
        // all refused for one reason: the variants of one version, none cited for the context's
        // build.
        match matched.as_slice() {
            [only] => return decisive(only),
            [first, ..] if matched.iter().all(|error| runs_past_the_end(error)) => {
                return decisive(first);
            }
            [first, ..]
                if first.custom_err::<Error>().is_some()
                    && matched.iter().all(|error| {
                        error.custom_err::<Error>() == first.custom_err::<Error>()
                    }) =>
            {
                return first;
            }
            _ => {}
        }
    }
    error
}

/// Whether a read ran past the end of the stream.
fn runs_past_the_end(error: &binrw::Error) -> bool {
    matches!(error, binrw::Error::Io(io) if io.kind() == ErrorKind::UnexpectedEof)
}

/// Whether a version enum's variant refused the file for its version alone.
fn refused_by_version(error: &binrw::Error) -> bool {
    matches!(error, binrw::Error::BadMagic { .. })
        || error.custom_err::<Error>() == Some(&KNOWN_VERSION)
}
