use super::{EffectAnim, MAGIC, VERSION};
use crate::{Error, Layout};
use rstest::rstest;

fn anim(seq_num: u32, option_flag: u8, params: usize) -> EffectAnim {
    EffectAnim {
        seq_num,
        option_flag,
        params: (0..=250).cycle().take(params).collect(),
    }
}

#[rstest]
#[case::one_byte(anim(0, 0, 1))]
#[case::one_sequence(anim(1, 0, 0x20))]
#[case::many_with_an_option(anim(0x00ff_ffff, 0xff, 0x400))]
fn an_animation_round_trips_in_both_layouts(#[case] anim: EffectAnim) {
    let pc = anim.write(Layout::Pc).expect("writes");
    for layout in Layout::ALL {
        let read = EffectAnim::read(&pc, layout).expect("reads");
        assert_eq!(read, anim, "{layout}");
        assert_eq!(read.write(layout), Ok(pc.clone()), "{layout}");
    }
}

#[test]
fn the_header_packs_the_sequences_and_the_option() {
    let bytes = anim(0x12_3456, 0x78, 2).write(Layout::Pc).expect("writes");
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    assert_eq!(
        [word(0), word(4), word(8), word(12)],
        [MAGIC, VERSION, 2, 0x7812_3456]
    );
    assert_eq!(bytes.len(), 18);
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "Magic", at: 0 })]
#[case::not_ean(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0, 0x0044_4d47); bytes },
    Error::Unexpected { what: "Magic", at: 0, found: 0x0044_4d47, expected: MAGIC.into() }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 0x2012_0223); bytes },
    Error::Unexpected { what: "Version", at: 4, found: 0x2012_0223, expected: VERSION.into() }
)]
#[case::no_parameters(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 8, 0); bytes },
    Error::Invalid { what: "ParamBuffSize", why: "the load refuses an empty parameter buffer" }
)]
#[case::a_size_past_the_end(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 8, 5); bytes },
    Error::Truncated { what: "the parameter buffer", at: 16 }
)]
#[case::a_byte_after_the_buffer(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 20, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = anim(1, 0, 4).write(Layout::Pc).expect("writes");
    assert_eq!(EffectAnim::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::no_parameters(
    anim(1, 0, 0),
    Error::Invalid { what: "ParamBuffSize", why: "the load refuses an empty parameter buffer" }
)]
#[case::a_sequence_count_past_24_bits(anim(1 << 24, 0, 1), Error::Overflow { what: "SeqNum" })]
fn a_model_the_file_cannot_hold_is_refused(#[case] anim: EffectAnim, #[case] expected: Error) {
    assert_eq!(anim.write(Layout::Pc), Err(expected));
}

#[test]
fn an_animation_exports_to_json_and_back() {
    let anim = anim(3, 1, 3);
    let json = serde_json::to_string(&anim).expect("serializes");
    assert_eq!(json, r#"{"seq_num":3,"option_flag":1,"params":[0,1,2]}"#);
    assert_eq!(
        serde_json::from_str::<EffectAnim>(&json).expect("and back"),
        anim
    );
    assert_eq!(EffectAnim::field_table(Layout::Pc).len(), 6);
}
