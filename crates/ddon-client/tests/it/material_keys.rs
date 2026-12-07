//! rMaterial's PARAM keys: each type's layout, the words kept for a type the update does not
//! read, a `PARAM_LEGACY`'s copy of the next object and the bytes the last one runs past its
//! list, and the constant buffers' words.

use ddon_client::core::Resource;
use ddon_client::material::{
    Animation, AnimationList, CONSTANTS, KeyFloat, KeyInt, KeyLegacy, KeyTexCoord, KeyVector,
    KeyWord, Keys, LAST_LEGACY, Material, PARAM_KEYS, Param, StateBlock,
};
use ddon_client::{Error, Layout};
use ddon_client_test::round_trip::{set_word, word};
use rstest::rstest;

use crate::material::{RECORD, block, info, material, path};

/// `animation_bufsize` and `animation_list` in the record.
const BUFSIZE_AT: usize = RECORD + 0x30;
const LIST_AT: usize = RECORD + 0x38;
/// The first PARAM's start in a list of one animation of two PARAMs.
const FIRST_PARAM: usize = 32;
/// A `PARAM_LEGACY` of one key: its handle and bits, `svhandle`, the key.
const LEGACY_PARAM: usize = 8 + 4 + 0x50;

/// A material of one list of one animation of `params`.
fn with_params(params: Vec<Param>) -> Material {
    let list = AnimationList {
        animations: vec![Animation {
            length: 60,
            repeat: true,
            run: true,
            crc: 9,
            cbuffers: vec![],
            params,
        }],
    };
    material(
        vec![path("a")],
        vec![info(StateBlock::default(), Some(list))],
    )
}

fn param(kind: u8, keys: Keys) -> Param {
    Param {
        handle: 0x6c80_120e,
        kind,
        interpolate: 1,
        keys,
    }
}

fn legacy_key(period: u32) -> KeyLegacy {
    KeyLegacy {
        curve: 4,
        mode: 2,
        period,
        from: 0.0,
        to: 1.0,
        factor: 2.0,
        x: [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        y: [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    }
}

fn legacy(keys: Vec<KeyLegacy>) -> Param {
    param(
        4,
        Keys::Legacy {
            svhandle: 0x8380_8d01,
            keys,
        },
    )
}

fn pairs() -> Vec<KeyWord> {
    vec![
        KeyWord { frame: 0, value: 1 },
        KeyWord {
            frame: 30,
            value: 2,
        },
    ]
}

#[rstest]
#[case::a_float(param(0, Keys::Float { svhandle: 0xc980_0801, keys: vec![KeyFloat { frame: 0, value: 0.5 }] }))]
#[case::a_vector(param(1, Keys::Vector { svhandle: 1, keys: vec![KeyVector { frame: 2, value: [1.0, 2.0, 3.0, 4.0] }; 3] }))]
#[case::an_int(param(2, Keys::Int { svhandle: 1, keys: vec![KeyInt { frame: 0, value: -3 }] }))]
#[case::a_texture(param(3, Keys::Texture(pairs())))]
#[case::a_sampler(param(5, Keys::Sampler(pairs())))]
#[case::a_texcoord(param(6, Keys::TexCoord { svhandle: 1, keys: vec![KeyTexCoord { frame: 0, value: [0.0; 4], rad: 1.5 }] }))]
#[case::a_texcoord2(param(7, Keys::TexCoord { svhandle: 1, keys: vec![] }))]
#[case::no_keys(param(0, Keys::Float { svhandle: 1, keys: vec![] }))]
#[case::a_type_the_update_does_not_read(param(9, Keys::Words { key_num: 2, words: vec![1, 2, 3] }))]
#[case::keys_of_another_length(param(0, Keys::Words { key_num: 2, words: vec![1, 2, 3] }))]
#[case::a_legacy_param_without_the_bytes_past_it(param(4, Keys::Words { key_num: 1, words: vec![7; 21] }))]
fn each_type_of_keys_round_trips(#[case] param: Param) {
    let model = with_params(vec![param]);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Material::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Material>(&json).expect("and back"),
        model
    );
}

#[rstest]
#[case::svhandle_then_frame_and_value(
    param(0, Keys::Float { svhandle: 0xc980_0801, keys: vec![KeyFloat { frame: 5, value: 0.5 }] }),
    &[0xc980_0801, 5, 0x3f00_0000],
)]
#[case::frame_and_value_with_no_svhandle(param(5, Keys::Sampler(pairs())), &[0, 1, 30, 2])]
#[case::legacy_bits_then_from_to_and_factor(
    param(4, Keys::Legacy { svhandle: 1, keys: vec![legacy_key(120)] }),
    &[1, (120 << 8) | (2 << 4) | 4, 0, 0x3f80_0000, 0x4000_0000],
)]
fn the_keys_follow_the_params_bits(#[case] param: Param, #[case] expected: &[u32]) {
    let bytes = with_params(vec![param]).write(Layout::Pc).expect("writes");
    let list = usize::try_from(word(&bytes, LIST_AT)).expect("an offset");
    let keys = list + 28 + 8;
    let words: Vec<u32> = (0..expected.len())
        .map(|index| word(&bytes, keys + 4 * index))
        .collect();
    assert_eq!(words, expected);
}

#[test]
fn a_legacy_param_copies_the_next_object_and_the_last_runs_past_the_list() {
    let model = with_params(vec![
        legacy(vec![legacy_key(60)]),
        legacy(vec![legacy_key(120)]),
    ]);
    let bytes = model.write(Layout::Pc).expect("writes");
    let list = usize::try_from(word(&bytes, LIST_AT)).expect("an offset");
    let second = FIRST_PARAM + LEGACY_PARAM + 16;
    let end = second + LEGACY_PARAM;
    assert_eq!(
        word(&bytes, list + 28),
        u32::try_from(second).expect("fits")
    );
    assert_eq!(
        &bytes[list + second - 16..list + second],
        &bytes[list + second..list + second + 16],
        "the copy of the next PARAM's first 16 bytes"
    );
    assert_eq!(
        word(&bytes, BUFSIZE_AT),
        u32::try_from(end - 16).expect("fits"),
        "the list ends 16 bytes short of the last key's end"
    );
    assert_eq!(&bytes[list + end..list + end + 16], &[0xcd; 16]);
    assert_eq!(bytes.len(), list + end + 16);
    assert_eq!(Material::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
}

#[test]
fn a_legacy_param_before_another_type_ends_its_list_at_the_last_param() {
    let model = with_params(vec![
        legacy(vec![legacy_key(60); 2]),
        param(
            0,
            Keys::Float {
                svhandle: 1,
                keys: vec![],
            },
        ),
    ]);
    let bytes = model.write(Layout::Pc).expect("writes");
    let list = usize::try_from(word(&bytes, LIST_AT)).expect("an offset");
    let end = FIRST_PARAM + 8 + 4 + 2 * 0x50 + 16 + 12;
    assert_eq!(word(&bytes, BUFSIZE_AT), u32::try_from(end).expect("fits"));
    assert_eq!(bytes.len(), list + end);
    assert_eq!(Material::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
}

#[rstest]
#[case::keys_of_another_type(
    with_params(vec![param(1, Keys::Float { svhandle: 1, keys: vec![] })]),
    PARAM_KEYS
)]
#[case::a_last_legacy_param_without_keys(with_params(vec![legacy(vec![])]), LAST_LEGACY)]
#[case::a_period_too_wide(
    with_params(vec![legacy(vec![legacy_key(1 << 24)])]),
    Error::Overflow { what: "LEGACY_ANIMATION::period" }
)]
fn keys_the_format_cannot_hold_are_refused(#[case] model: Material, #[case] expected: Error) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

#[rstest]
#[case::whole_words(8, None)]
#[case::one_byte_short(7, Some(CONSTANTS))]
fn the_constants_are_whole_words(#[case] constants: u32, #[case] refusal: Option<Error>) {
    let model = material(vec![path("a")], vec![info(block(1, true), None)]);
    let bytes = model.write(Layout::Pc).expect("writes");
    let bytes = set_word(bytes, RECORD + 8, 16 + constants);
    let read = Material::read(&bytes, Layout::Pc);
    match refusal {
        None => assert_eq!(read.as_ref(), Ok(&model)),
        Some(refusal) => assert_eq!(read, Err(refusal)),
    }
}
