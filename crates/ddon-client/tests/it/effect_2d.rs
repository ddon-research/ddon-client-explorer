//! rEffect2D: an effect reads and writes back with no unit, one and many, the writer computing
//! `ListNum`, `ParamBuffSize`, the index's offsets (every generator, then every particle,
//! life and move) and each record's block offsets, its blocks padded to whole lines; an index
//! offset out of order, a type code no record is read for, an offset for a type with no
//! record, a block's padding that is not zero, a path with no NUL, a size that is not the
//! records' end and a trailing byte are refused; the words `save` writes as zero are kept, and
//! another version is kept as bytes.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, VersionStatus};
use ddon_client::effect_2d::particle::{CommonKeys, LevelCorrection, TexScroll};
use ddon_client::effect_2d::{
    self, Effect2D, Entry, Generator, GeneratorRecord, Life, LifeCurveframe, LifeFrame,
    ModelParticle, Move, MoveRecord, Params, Particle, Sprite, Unit,
};
use ddon_client::effect_buffer::{
    Color, ColorKey, F32Key, KeyframeFlags, Keyframes, Path64, RangeF, RangeU16, U32Key, Vector3Key,
};
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// The header's width; the buffer starts here.
const HEADER: usize = 32;
/// `E2D_UNIT`'s width.
const UNIT: usize = 0x1c0;

fn effect(entries: Vec<Entry>) -> Effect2D {
    Effect2D::V20120306(effect_2d::Header {
        base_fps: F32(30.0),
        header_3214: 0,
        header_3218: 0,
        header_321c: 0,
        params: Params {
            unit: Box::new(Unit {
                rt_paths: [path("rtt/base"), Path64::default(), Path64::default()],
                ..Unit::default()
            }),
            entries,
        },
    })
}

fn path(text: &str) -> Path64 {
    Path64(Text::from(text.as_bytes()))
}

fn range(s: f32) -> RangeF {
    RangeF {
        s: F32(s),
        r: F32(0.0),
    }
}

fn f32_keys(n: u32) -> Keyframes<F32Key> {
    Keyframes {
        flags: KeyframeFlags {
            single_param_flag: 1,
            inp_type: 1,
            ..KeyframeFlags::default()
        },
        keys: (0..n)
            .map(|frame| F32Key {
                frame,
                param: range(1.5),
            })
            .collect(),
    }
}

fn color_keys(n: u32) -> Keyframes<ColorKey> {
    let color = Color {
        r: 0x72,
        g: 0x8c,
        b: 0x72,
        a: 0x5a,
    };
    Keyframes {
        flags: KeyframeFlags {
            loop_flag: 1,
            ..KeyframeFlags::default()
        },
        keys: (0..n)
            .map(|frame| ColorKey {
                frame: 4 * frame,
                param: Array([color; 2]),
            })
            .collect(),
    }
}

/// A sprite entry: a single generator, a sprite with no block, a frame life and no move.
fn plain() -> Entry {
    Entry {
        generator: GeneratorRecord::Single(Generator {
            particle_num: 4,
            ..Generator::default()
        }),
        particle: Particle::Sprite(Box::default()),
        life: Life::FrameAlpha(LifeFrame::default()),
        moves: MoveRecord::None,
    }
}

/// An entry with blocks in every record that has them.
fn keyed() -> Entry {
    Entry {
        generator: GeneratorRecord::Loop(Generator {
            set_num_keys: Some(Keyframes {
                flags: KeyframeFlags::default(),
                keys: vec![U32Key {
                    frame: 2,
                    param: RangeU16 { s: 3, r: 1 },
                }],
            }),
            ..Generator::default()
        }),
        particle: Particle::Model(Box::new(ModelParticle {
            common_keys: CommonKeys {
                color: Some(color_keys(3)),
                level_correction: Some(LevelCorrection {
                    kind: 2,
                    attenuation: 1,
                    range_keys: Some(f32_keys(1)),
                    ..LevelCorrection::default()
                }),
                ..CommonKeys::default()
            },
            rot_keys: Some(Keyframes {
                flags: KeyframeFlags::default(),
                keys: vec![Vector3Key::default()],
            }),
            tex_scroll: Some(TexScroll {
                tex_scroll_speed_coef: F32(1.0),
                v_keys: Some(f32_keys(2)),
                ..TexScroll::default()
            }),
            ..ModelParticle::default()
        })),
        life: Life::CurveframeColor(LifeCurveframe::default()),
        moves: MoveRecord::Mul(Move {
            speed_keys: Some(f32_keys(4)),
            ..Move::default()
        }),
    }
}

/// A sprite with a colour block of three keys: 40 bytes padded to 48.
fn coloured() -> Entry {
    Entry {
        particle: Particle::Sprite(Box::new(Sprite {
            common_keys: CommonKeys {
                color: Some(color_keys(3)),
                ..CommonKeys::default()
            },
            ..Sprite::default()
        })),
        moves: MoveRecord::Add(Move::default()),
        ..plain()
    }
}

/// The type code and offset of entry `n`'s `kind`.
fn index(bytes: &[u8], n: usize, kind: usize) -> (u32, u32) {
    let at = HEADER + UNIT + 16 * n + 4 * kind;
    let value = word(bytes, at);
    (value & 0xff, value >> 8)
}

#[rstest]
#[case::no_unit(vec![], UNIT, vec![])]
#[case::one_unit(vec![plain()], UNIT + 16 + 0x70 + 0x1b0 + 0x10, vec![(0, 0x1d0), (0, 0x240), (1, 0x3f0), (0, 0)])]
#[case::many_units(
    vec![plain(), coloured()],
    UNIT + 32 + 2 * 0x70 + 2 * 0x1b0 + 48 + 2 * 0x10 + 0x40,
    vec![(0, 0x1e0), (0, 0x2c0), (1, 0x650), (0, 0), (0, 0x250), (0, 0x470), (1, 0x660), (1, 0x670)]
)]
fn an_effect_lays_out_its_records_by_kind_then_unit(
    #[case] entries: Vec<Entry>,
    #[case] size: usize,
    #[case] words: Vec<(u32, u32)>,
) {
    let units = entries.len();
    let model = effect(entries);
    let bytes = round_trip(&model);
    assert_eq!(&bytes[..8], b"E2D\0\x06\x03\x12\x20", "Magic and Version");
    assert_eq!(word(&bytes, 8) as usize, size, "ParamBuffSize");
    assert_eq!(bytes.len(), HEADER + size);
    assert_eq!(word(&bytes, 12) as usize, units, "ListNum");
    assert_eq!(
        &bytes[HEADER + 0x40..HEADER + 0x49],
        b"rtt/base\0",
        "RTBaseMapPath"
    );
    let read: Vec<_> = (0..units)
        .flat_map(|n| (0..4).map(move |kind| (n, kind)))
        .map(|(n, kind)| index(&bytes, n, kind))
        .collect();
    assert_eq!(read, words);
    assert_eq!(
        model.version_status(&Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_record_s_blocks_follow_it_in_the_order_of_their_offsets() {
    let bytes = round_trip(&effect(vec![keyed()]));
    let at = |kind| HEADER + index(&bytes, 0, kind).1 as usize;
    let generator = at(0);
    assert_eq!(
        word(&bytes, generator + 0x60),
        0x70,
        "KeyframeSetNumParamOffset"
    );
    assert_eq!(word(&bytes, generator + 0x70), 1, "KeyframeNum");
    let model = at(1);
    assert_eq!(
        model,
        generator + 0x70 + 16,
        "the generator and its one-line block"
    );
    let offsets = word(&bytes, model + 0x40);
    assert_eq!((offsets & 0xffff, offsets >> 16), (0, 0x120), "colour keys");
    assert_eq!(
        word(&bytes, model + 0x48) & 0xffff,
        0x150,
        "LevelCorrection"
    );
    assert_eq!(word(&bytes, model + 0x150 + 0x1c), 0x170, "its range keys");
    assert_eq!(word(&bytes, model + 0x108), 0x180, "rotation keys");
    assert_eq!(word(&bytes, model + 0x10c), 0, "no scale keys");
    assert_eq!(word(&bytes, model + 0x118), 0x1a0, "TexScroll");
    let scroll = model + 0x1a0;
    assert_eq!(
        (word(&bytes, scroll + 0x30), word(&bytes, scroll + 0x34)),
        (0, 0x1e0),
        "the scroll's U and V keys"
    );
    assert_eq!(
        &bytes[model + 0x148..model + 0x150],
        &[0; 8],
        "the colour keys' padding"
    );
    assert_eq!(
        at(2),
        model + 0x200,
        "the life after the model's last block"
    );
    let moves = at(3);
    assert_eq!(word(&bytes, moves + 0x24), 0x40, "KeyframeSpeedParamOffset");
    assert_eq!(bytes.len(), moves + 0x40 + 0x40);
}

/// The byte of the particle of a one-unit effect of [`coloured`].
const PARTICLE: usize = HEADER + 0x240;

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rEffect2D", at: 0 })]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 0x490, count: 1 }
)]
#[case::a_size_short_of_the_records(
    |b: Vec<u8>| set_word(b, 8, 0x460),
    Error::Unexpected { what: "the records' end", at: 0x490, found: 0x470, expected: 0x460 }
)]
#[case::an_index_offset_out_of_order(
    |b: Vec<u8>| set_word(b, HEADER + UNIT + 4, 0x250 << 8),
    Error::Unexpected { what: "an E2D_INDEX offset", at: PARTICLE, found: 0x250, expected: 0x240 }
)]
#[case::a_particle_type_with_no_record(
    |b: Vec<u8>| set_word(b, HEADER + UNIT + 4, 0x240 << 8 | 2),
    Error::Invalid {
        what: "ParticleType",
        why: "no record of rEffect2D.h is read here for its type code",
    }
)]
#[case::an_offset_for_no_move(
    |b: Vec<u8>| set_word(b, HEADER + UNIT + 12, 0x430 << 8),
    Error::Invalid { what: "MoveType", why: "a type with no record names an offset" }
)]
#[case::a_block_offset_out_of_order(
    |b: Vec<u8>| set_word(b, PARTICLE + 0x40, 0x1c0 << 16),
    Error::Unexpected {
        what: "KeyframeColorParamOffset",
        at: PARTICLE + 0x1b0,
        found: 0x1c0,
        expected: 0x1b0,
    }
)]
#[case::padding_not_zero(
    |b: Vec<u8>| set_word(b, PARTICLE + 0x1b0 + 44, 1),
    Error::Unexpected {
        what: "KeyframeColorParamOffset",
        at: PARTICLE + 0x1b0 + 44,
        found: 1,
        expected: 0,
    }
)]
#[case::a_path_with_no_nul(
    |mut b: Vec<u8>| { b[HEADER + 0x40..HEADER + 0x80].fill(b'a'); b },
    Error::Invalid { what: "a path", why: "it has no NUL in its 64 bytes" }
)]
fn a_malformed_2d_effect_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = effect(vec![coloured()]).write(Layout::Pc).expect("writes");
    assert_eq!(Effect2D::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn the_words_save_writes_as_zero_are_kept() {
    let bytes = set_word(
        effect(vec![plain()]).write(Layout::Pc).expect("writes"),
        28,
        7,
    );
    let read = Effect2D::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&effect(vec![plain()]), 0x2012_0305);
    let model = read.expect("reads");
    assert_eq!(
        model.version_status(&Layout::Pc.into()),
        VersionStatus::Uncited(0x2012_0305)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::its_units("ListNum", 12, Some(0x84))]
#[case::its_last_word("E2DHeader321c", 28, None)]
#[case::its_buffer("mpParamBuff", 32, Some(0x78))]
fn the_field_table_names_each_member(
    #[case] name: &str,
    #[case] offset: usize,
    #[case] member_offset: Option<usize>,
) {
    let rows = Effect2D::field_table(Layout::Pc);
    let row = row(&rows, "E2D_HEADER", name);
    assert_eq!(
        (row.offset, row.member_offset),
        (Some(offset), member_offset)
    );
}
