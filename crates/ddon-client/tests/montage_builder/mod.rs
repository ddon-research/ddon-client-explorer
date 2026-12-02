//! What the montage parts' and the parts display's tests share: a synthetic montage laid out
//! as the PC files are.

use ddon_client::core::{RelOffset, Rest};
use ddon_client::montage::{Montage, OtherInfo};

/// A montage's own parts, `(no, type, group)` each.
pub(crate) type Parts<'a> = &'a [(u16, u16, u32)];

/// A montage of `model_type` whose `PARTS` are `parts`, whose `MONTAGE`s have the `kind` bytes
/// in `kinds`, whose `mindex` names a montage by its index or none, and whose `hide` table is
/// `hide`; `PARTS`, `mindex`, the montages and `hide` follow one another in the data.
pub(crate) fn montage(
    model_type: u32,
    parts: Parts<'_>,
    kinds: &[[u8; 32]],
    mindex: &[Option<usize>],
    hide: &[u32],
) -> Montage {
    let mut data = Vec::new();
    for &(no, part_type, group) in parts {
        data.extend(no.to_le_bytes());
        data.extend(part_type.to_le_bytes());
        data.extend(group.to_le_bytes());
        data.extend(0u32.to_le_bytes());
    }
    let mindex_at = data.len();
    let montage_at = mindex_at + 4 * mindex.len();
    for entry in mindex {
        let pointer = entry.map_or(0, |index| 0x44 + montage_at + 0x28 * index);
        data.extend(small(pointer).to_le_bytes());
    }
    for (id, kind) in kinds.iter().enumerate() {
        data.extend(kind);
        data.extend(small(id).to_le_bytes());
        data.extend([0xff, 0, 0, 0]);
    }
    let hide_at = data.len();
    for word in hide {
        data.extend(word.to_le_bytes());
    }
    let at = |offset: usize| RelOffset(Some(small(offset)));
    Montage {
        model_type,
        parts_num: small(parts.len()),
        montage_num: small(kinds.len()),
        montage_max: small(mindex.len()),
        color_num: 0,
        material_num: 0,
        other: OtherInfo {
            swing: false,
            dummy: 0,
        },
        parts: at(0),
        mindex: at(mindex_at),
        montage: at(montage_at),
        color: RelOffset(None),
        hide: at(hide_at),
        se: RelOffset(None),
        body: RelOffset(None),
        expression: RelOffset(None),
        data: Rest(data),
    }
}

/// `kind` bytes all 0 but those `set` names, `(type, byte)` each.
pub(crate) fn kind(set: &[(usize, u8)]) -> [u8; 32] {
    let mut kind = [0; 32];
    for &(at, byte) in set {
        kind[at] = byte;
    }
    kind
}

/// A small test value as a `u32`.
fn small(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
