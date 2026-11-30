use super::{EffectAnim, MAGIC, SEQ_INDEX, SEQ_PAT, Sequence, VERSION};
use crate::core::{FieldTable, Resource};
use crate::record::{Member, Record, size};
use crate::stream::Reader;
use crate::{Error, Layout};
use rstest::rstest;

fn record(members: &[Member], byte: u8) -> Record {
    let bytes = vec![byte; size(members).expect("a known size")];
    Record::read(&mut Reader::new(&bytes), members).expect("reads")
}

/// An animation whose sequences have `pats[i]` patterns each.
fn anim(option_flag: u8, pats: &[usize]) -> EffectAnim {
    EffectAnim {
        option_flag,
        sequences: pats
            .iter()
            .map(|count| Sequence {
                index: record(&SEQ_INDEX, 0x12),
                pats: vec![record(&SEQ_PAT, 0x3c); *count],
            })
            .collect(),
    }
}

#[rstest]
#[case::one_sequence_of_no_pattern(anim(0, &[0]))]
#[case::one_sequence(anim(0, &[1]))]
#[case::many_with_an_option(anim(0xff, &[3, 0, 2]))]
fn an_animation_round_trips_in_both_layouts(#[case] anim: EffectAnim) {
    let pc = anim.write(Layout::Pc).expect("writes");
    for layout in Layout::ALL {
        let read = EffectAnim::read(&pc, layout).expect("reads");
        assert_eq!(read, anim, "{layout}");
        assert_eq!(read.write(layout), Ok(pc.clone()), "{layout}");
    }
}

#[test]
fn the_header_and_the_indices_are_computed() {
    assert_eq!(size(&SEQ_INDEX), Ok(0x20 - 6));
    assert_eq!(size(&SEQ_PAT), Ok(0x18));
    let bytes = anim(0x78, &[2, 1]).write(Layout::Pc).expect("writes");
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    assert_eq!(
        [word(0), word(4), word(8), word(12)],
        [MAGIC, VERSION, 2 * 0x20 + 3 * 0x18, 0x7800_0002]
    );
    assert_eq!([word(16), word(16 + 0x20)], [0x40, 0x40 + 2 * 0x18]);
    assert_eq!(bytes[20..22], [2, 0]);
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
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 8, 0x100); bytes },
    Error::Truncated { what: "the parameter buffer", at: 16 }
)]
#[case::a_byte_after_the_buffer(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 16 + 0x38, count: 1 }
)]
#[case::patterns_elsewhere(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 16, 0); bytes },
    Error::Unexpected { what: "SeqPatTopOffset", at: 16, found: 0, expected: 0x20 }
)]
#[case::a_pattern_past_the_buffer(
    |mut bytes: Vec<u8>| { bytes[20] = 2; bytes },
    Error::Truncated { what: "U", at: 16 + 0x38 }
)]
#[case::bytes_after_the_patterns(
    |mut bytes: Vec<u8>| { bytes[20] = 0; bytes },
    Error::Trailing { at: 16 + 0x20, count: 0x18 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = anim(0, &[1]).write(Layout::Pc).expect("writes");
    assert_eq!(EffectAnim::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::no_sequence(
    anim(0, &[]),
    Error::Invalid { what: "ParamBuffSize", why: "the load refuses an empty parameter buffer" }
)]
#[case::patterns_past_16_bits(anim(0, &[0x1_0000]), Error::Overflow { what: "SeqPatNum" })]
fn a_model_the_file_cannot_hold_is_refused(#[case] anim: EffectAnim, #[case] expected: Error) {
    assert_eq!(anim.write(Layout::Pc), Err(expected));
}

#[test]
fn an_animation_exports_to_json_and_back() {
    let anim = anim(1, &[1]);
    let json = serde_json::to_string(&anim).expect("serializes");
    assert!(
        json.contains(r#""DefaultPatCenter":[303174162,303174162]"#),
        "{json}"
    );
    assert_eq!(
        serde_json::from_str::<EffectAnim>(&json).expect("and back"),
        anim
    );
    assert_eq!(EffectAnim::field_table(Layout::Pc).len(), 22);
}
