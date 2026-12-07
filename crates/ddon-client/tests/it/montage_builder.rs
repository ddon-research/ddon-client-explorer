//! What the montage parts' and the parts display's tests share: a synthetic montage laid out
//! as the PC files are.

use ddon_client::montage::parts::{MontageRecord, Part};
use ddon_client::montage::{BodyInfo, ExpressionInfo, Montage, OtherInfo, SeInfo};

/// A montage's own parts, `(no, type, group)` each.
pub(crate) type Parts<'a> = &'a [(u16, u16, u32)];

/// A montage of `model_type` whose `PARTS` are `parts`, whose `MONTAGE`s have the `kind` bytes
/// in `kinds` (and `modelColor` -1), whose `mindex` names a montage by its index or none, and
/// whose `hide` table is `hide`; no colour set, and `se`, `body` and `expression` 0 for each
/// `mindex` entry.
pub(crate) fn montage(
    model_type: u32,
    parts: Parts<'_>,
    kinds: &[[u8; 32]],
    mindex: &[Option<usize>],
    hide: &[u32],
) -> Montage {
    let entries = mindex.len();
    Montage {
        model_type,
        color_num: 0,
        material_num: 0,
        other: OtherInfo {
            swing: false,
            dummy: 0,
        },
        parts: parts
            .iter()
            .map(|&(no, part_type, group)| Part {
                no,
                part_type,
                group,
                flg: 0,
            })
            .collect(),
        mindex: mindex.iter().map(|entry| entry.map(small)).collect(),
        montages: kinds
            .iter()
            .enumerate()
            .map(|(id, &kind)| MontageRecord {
                kind,
                id: small(id),
                model_color: -1,
            })
            .collect(),
        color: Vec::new(),
        hide: hide.to_vec(),
        se: vec![SeInfo { sound_type: 0 }; entries],
        body: vec![BodyInfo { shake_bust: false }; entries],
        expression: vec![
            ExpressionInfo {
                play_expression: false
            };
            entries
        ],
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
