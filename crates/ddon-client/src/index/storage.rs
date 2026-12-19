//! Compact storage for `ArchiveIndex`: every indexed [`Holder`] is stored once in path order,
//! with `u32` spans for both path and resource-key lookups and ASCII-folding helpers that avoid
//! heap allocation for ordinary paths.

use super::Holder;
use crate::dti::ResPathId;
use std::collections::BTreeMap;

/// A contiguous range of entries inside a holder backing vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) start: u32,
    pub(super) len: u32,
}

impl Span {
    pub(super) fn slice(self, buf: &[Holder]) -> &[Holder] {
        let start = to_usize(self.start);
        let end = start.saturating_add(to_usize(self.len));
        buf.get(start..end).unwrap_or(&[])
    }
}

/// Where a resource key's holders live: directly in `holders` when contiguous in path order,
/// otherwise copied into `key_overflow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeySpan {
    Contiguous(Span),
    Overflow(Span),
}

/// Construction-time index maps holding `u32` indices into `holders`, released in `finish`.
#[derive(Debug, Clone, Default)]
pub(super) struct Staging {
    pub(super) by_path: BTreeMap<(String, u32), Vec<u32>>,
    pub(super) by_key: BTreeMap<ResPathId, Vec<u32>>,
}

/// Compacted holder storage produced by [`compact`].
pub(super) struct Compacted {
    pub(super) holders: Vec<Holder>,
    pub(super) key_overflow: Vec<Holder>,
    pub(super) by_path: BTreeMap<String, Span>,
    pub(super) by_key: BTreeMap<ResPathId, KeySpan>,
}

/// Compacts `raw` and `staging` into a single path-ordered `holders` vector, its path spans,
/// and key spans (spilling only non-contiguous key groups into `key_overflow`).
pub(super) fn compact(raw: Vec<Holder>, staging: Staging) -> Compacted {
    let mut holders = Vec::with_capacity(raw.len());
    let mut key_overflow = Vec::new();
    let mut by_path: BTreeMap<String, Span> = BTreeMap::new();
    let mut by_key: BTreeMap<ResPathId, KeySpan> = BTreeMap::new();
    let mut remap = vec![0u32; raw.len()];

    for ((path, _type_id), indices) in staging.by_path {
        let start = to_u32(holders.len());
        for old_idx in indices {
            let old_pos = to_usize(old_idx);
            let Some(&holder) = raw.get(old_pos) else {
                continue;
            };
            if let Some(slot) = remap.get_mut(old_pos) {
                *slot = to_u32(holders.len());
            }
            holders.push(holder);
        }
        let added = to_u32(holders.len()).saturating_sub(start);
        match by_path.get_mut(&path) {
            Some(span) => span.len = span.len.saturating_add(added),
            None => {
                by_path.insert(path, Span { start, len: added });
            }
        }
    }
    drop(raw);

    for (key, indices) in staging.by_key {
        let Some(&first_old) = indices.first() else {
            continue;
        };
        let first_new = remap.get(to_usize(first_old)).copied().unwrap_or(0);
        let contiguous = indices.iter().enumerate().all(|(offset, &old_idx)| {
            remap
                .get(to_usize(old_idx))
                .is_some_and(|&new_idx| new_idx == first_new.saturating_add(to_u32(offset)))
        });
        let span = if contiguous {
            KeySpan::Contiguous(Span {
                start: first_new,
                len: to_u32(indices.len()),
            })
        } else {
            let start = to_u32(key_overflow.len());
            for old_idx in indices {
                let new_pos = remap.get(to_usize(old_idx)).copied().unwrap_or(u32::MAX);
                if let Some(&holder) = holders.get(to_usize(new_pos)) {
                    key_overflow.push(holder);
                }
            }
            KeySpan::Overflow(Span {
                start,
                len: to_u32(key_overflow.len()).saturating_sub(start),
            })
        };
        by_key.insert(key, span);
    }

    Compacted {
        holders,
        key_overflow,
        by_path,
        by_key,
    }
}

/// Normalizes a loose file path by turning `\` into `/` and lowercasing ASCII characters.
pub(super) fn normalize_loose(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch == '\\' {
                '/'
            } else {
                ch.to_ascii_lowercase()
            }
        })
        .collect()
}

/// Passes the ASCII-lowercased form of `s` to `f`, using no heap allocation when already
/// lowercase or at most 128 bytes long.
pub(super) fn with_lower_ascii<R>(s: &str, f: impl FnOnce(&str) -> R) -> R {
    if !s.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return f(s);
    }
    let mut buf = [0u8; 128];
    if let Some(slot) = buf.get_mut(..s.len()) {
        for (dst, src) in slot.iter_mut().zip(s.bytes()) {
            *dst = src.to_ascii_lowercase();
        }
        if let Ok(lower) = std::str::from_utf8(slot) {
            return f(lower);
        }
    }
    f(&s.to_ascii_lowercase())
}

/// Passes the normalized loose path form of `s` (`\` as `/`, ASCII lowercased) to `f`, using
/// no heap allocation when already normalized or at most 256 bytes long.
pub(super) fn with_normalized_loose<R>(s: &str, f: impl FnOnce(&str) -> R) -> R {
    if !s
        .bytes()
        .any(|byte| byte == b'\\' || byte.is_ascii_uppercase())
    {
        return f(s);
    }
    let mut buf = [0u8; 256];
    if let Some(slot) = buf.get_mut(..s.len()) {
        for (dst, src) in slot.iter_mut().zip(s.bytes()) {
            *dst = if src == b'\\' {
                b'/'
            } else {
                src.to_ascii_lowercase()
            };
        }
        if let Ok(norm) = std::str::from_utf8(slot) {
            return f(norm);
        }
    }
    f(&normalize_loose(s))
}

pub(super) fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

pub(super) fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
