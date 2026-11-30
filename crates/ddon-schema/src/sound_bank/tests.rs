use super::{Bus, ELEMENT_PARAMS, Element, MAGIC, Program, SoundBank, VERSION, element_members};
use crate::core::{FieldTable, Resource};
use crate::record::{Record, size};
use crate::stream::Reader;
use crate::{Error, Layout, Text};
use rstest::rstest;

fn program(first_element: u64) -> Program {
    Program {
        program_number: 0xffff,
        monophonic: true,
        element_num: 0x3ff,
        historical_random: false,
        padding: 0xf,
        first_element,
        random_amount: 0x00ab_cdef,
        output_bus: 3,
    }
}

fn element(path: &str) -> Element {
    Element {
        path: Text::from(path),
        dti_id: 0x724d_f879,
        params: {
            let bytes: Vec<u8> = (0..200).cycle().take(ELEMENT_PARAMS).collect();
            assert_eq!(size(&element_members()), Ok(ELEMENT_PARAMS));
            Record::read(&mut Reader::new(&bytes), &element_members()).expect("reads")
        },
    }
}

fn bus() -> Bus {
    Bus {
        level: 0.5,
        bus_no: 1,
        padding: 0,
        pitch: -12,
    }
}

fn bank(programs: usize, elements: usize, buses: usize) -> SoundBank {
    SoundBank {
        programs: (0..programs).map(|at| program(at as u64)).collect(),
        elements: (0..elements)
            .map(|at| element(if at == 0 { "" } else { "sound\\se\\wave\\a" }))
            .collect(),
        buses: vec![bus(); buses],
    }
}

#[rstest]
#[case::empty(bank(0, 0, 0))]
#[case::one_each(bank(1, 1, 1))]
#[case::many(bank(3, 5, 2))]
fn a_bank_round_trips_and_crosses_layouts(#[case] bank: SoundBank) {
    for layout in Layout::ALL {
        let bytes = bank.write(layout).expect("writes");
        let read = SoundBank::read(&bytes, layout).expect("reads");
        assert_eq!(read, bank, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = bank.write(Layout::Pc).expect("writes");
    let ps4 = SoundBank::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = SoundBank::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
}

#[rstest]
#[case::pc(Layout::Pc, 12)]
#[case::ps4(Layout::Ps4, 0x18)]
fn a_program_takes_the_layout_width(#[case] layout: Layout, #[case] program: usize) {
    let bytes = bank(2, 0, 0).write(layout).expect("writes");
    assert_eq!(bytes.len(), 0x14 + 2 * program);
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    assert_eq!([word(0), word(4), word(8)], [MAGIC, VERSION, 2]);
    // The bit fields: 0xffff | 1 << 16 | 0x3ff << 17 | 0xf << 28.
    assert_eq!(word(0x14), 0xf7ff_ffff);
    let pointer = layout.pointer_width();
    assert_eq!(
        word(0x14 + program + pointer),
        1,
        "the second program's first element"
    );
    assert_eq!(word(0x14 + 2 * pointer), 0x03ab_cdef);
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "mMagic", at: 0 })]
#[case::not_sbkr(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0, 1); bytes },
    Error::Unexpected { what: "mMagic", at: 0, found: 1, expected: MAGIC.into() }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 3); bytes },
    Error::Unexpected { what: "mVersion", at: 4, found: 3, expected: 4 }
)]
#[case::a_short_element(
    |mut bytes: Vec<u8>| { bytes.truncate(0x14 + 12 + 1 + 4 + 10); bytes },
    Error::Truncated { what: "mRandomPanRight", at: 0x14 + 12 + 1 + 4 + 10 }
)]
#[case::a_byte_after_the_buses(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0x14 + 12 + 1 + 4 + ELEMENT_PARAMS + 8, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = bank(1, 1, 1).write(Layout::Pc).expect("writes");
    assert_eq!(SoundBank::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_long_path_and_ps4_padding_are_refused() {
    let mut long = bank(0, 1, 0);
    long.elements[0].path = Text::from("p".repeat(64).as_str());
    let why = "it is 64 bytes or more, past readString's buffer";
    let refused = Error::Invalid {
        what: "an element's path",
        why,
    };
    assert_eq!(long.write(Layout::Pc), Err(refused.clone()));
    let mut bytes = bank(0, 1, 0).write(Layout::Pc).expect("writes");
    bytes.splice(0x14..0x14, std::iter::repeat_n(b'p', 64));
    assert_eq!(SoundBank::read(&bytes, Layout::Pc), Err(refused));
    let mut ps4 = bank(1, 0, 0).write(Layout::Ps4).expect("writes");
    ps4[0x18] = 1;
    assert_eq!(
        SoundBank::read(&ps4, Layout::Ps4),
        Err(Error::NonZero {
            what: "Program's padding",
            at: 0x18
        })
    );
}

#[rstest]
#[case::a_program_number_bit_field(
    |bank: &mut SoundBank| bank.programs[0].element_num = 0x400,
    Error::Overflow { what: "mElementNum" }
)]
#[case::a_random_amount_past_24_bits(
    |bank: &mut SoundBank| bank.programs[0].random_amount = 1 << 24,
    Error::Overflow { what: "mRandomAmount" }
)]
#[case::an_element_index_past_32_bits(
    |bank: &mut SoundBank| bank.programs[0].first_element = 1 << 32,
    Error::Overflow { what: "Program::mpElements" }
)]
#[case::short_params(
    |bank: &mut SoundBank| { bank.elements[0].params.0.pop(); },
    Error::Invalid { what: "a record", why: "it does not hold one value per member of its type" }
)]
fn a_model_the_pc_layout_cannot_hold_is_refused(
    #[case] spoil: fn(&mut SoundBank),
    #[case] expected: Error,
) {
    let mut bank = bank(1, 1, 0);
    spoil(&mut bank);
    assert_eq!(bank.write(Layout::Pc), Err(expected));
}

#[test]
fn a_bank_exports_to_json_and_back() {
    let bank = bank(1, 2, 1);
    let json = serde_json::to_string(&bank).expect("serializes");
    assert_eq!(
        serde_json::from_str::<SoundBank>(&json).expect("and back"),
        bank
    );
    let table = SoundBank::field_table(Layout::Ps4);
    let pointer = table
        .iter()
        .find(|row| row.name == "mpElements")
        .expect("a row");
    assert_eq!((pointer.offset, pointer.kind), (Some(8), "u64"));
    assert!(table.iter().any(|row| row.name == "mFlangingTime"));
}

#[rstest]
#[case::the_signed_magic("Header", "mMagic", "s32")]
#[case::a_count("Header", "mVersion", "u32")]
#[case::a_wide_bit_field("Program", "mProgramNumber", "u32 : 16")]
#[case::a_one_bit_field("Program", "mMonophonic", "u32 : 1")]
fn the_field_table_types_each_member_as_dwarf_does(
    #[case] record: &str,
    #[case] name: &str,
    #[case] kind: &str,
) {
    let table = SoundBank::field_table(Layout::Ps4);
    let row = table
        .iter()
        .find(|row| (row.record, row.name) == (record, name))
        .expect("the member's row");
    assert_eq!(row.kind, kind);
}
