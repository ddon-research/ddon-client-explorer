//! rEffectList: the header and the parameter buffer read, write back, refuse what their write
//! would not give back, and keep another version as bytes. The buffer's records are typed
//! where every reference to them agrees, shared as the file shares them, and kept as bytes
//! elsewhere.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use super::effect::{round_trip, set_word, word};
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::effect_list::{EffectList, Header, Record};
use ddon_client::{Error, Layout};
use rstest::rstest;

/// The header's bytes before the buffer: `ListNum` 2, `JointNum` 1, the unit fields
/// `UnitGeneratorType` 1, `UnitMoveType` 2, `JointShare` 3 and the reserved fields, and no head
/// offset.
fn file(params: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x30];
    for (at, value) in [
        (0, 0x004c_4645),
        (4, 0x2012_0306),
        (8, u32::try_from(params.len()).expect("a size")),
        (0xc, 30f32.to_bits()),
        (0x10, 0x0001_0002),
        (0x14, 0xabcd_f321),
        (0x18, 7),
        (0x1c, 8),
    ] {
        bytes = set_word(bytes, at, value);
    }
    bytes.extend_from_slice(params);
    bytes
}

/// An index word: a type code in its low byte, an offset in its high 24 bits.
fn typed(code: u32, offset: u32) -> u32 {
    code | offset << 8
}

/// A buffer of two units and a joint. Both units share the generator (0x30, whose boundary is
/// at 0x230), the particle (0xf0, an `EFL_PARTICLE_HIT` whose level correction is at 0x140) and
/// the life (0x160); the second unit moves by `EFL_MOVE_ADD` (0x170). The joint (0x1c0) and
/// the level correction, from the particle's start, name a keyframe block (0x260).
fn buffer() -> Vec<u8> {
    let mut bytes = vec![0u8; 0x270];
    for (at, value) in [
        (0x00, typed(0, 0x30)),
        (0x04, typed(11, 0xf0)),
        (0x08, typed(0x11, 0x160)),
        (0x0c, 0),
        (0x10, typed(0, 0x30)),
        (0x14, typed(11, 0xf0)),
        (0x18, typed(0x11, 0x160)),
        (0x1c, typed(1, 0x170)),
        (0x20, 0x1c0),
        (0x30 + 0xbc, 0x200 << 16),
        (0xf0 + 0x3c, 0x50),
        (0x140 + 0x1c, 0x170),
        (0x1c0 + 0x68, 0xa0),
        (0x260, 1),
    ] {
        bytes = set_word(bytes, at, value);
    }
    bytes
}

fn read(params: &[u8]) -> Result<EffectList, Error> {
    EffectList::read(&file(params), Layout::Pc)
}

fn header(params: &[u8]) -> Header {
    let header = match read(params).expect("reads") {
        EffectList::V20120306(header) => Some(header),
        EffectList::Unknown { .. } => None,
    };
    header.expect("the version reads")
}

/// Each region's offset and what it holds: a record's struct, or bytes.
fn regions(header: &Header) -> Vec<(u32, String)> {
    header
        .params
        .records
        .iter()
        .map(|placed| {
            let name = match &placed.record {
                Record::Unknown { bytes } => format!("{} bytes", bytes.len()),
                record => format!("{record:?}")
                    .split('(')
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
            };
            (placed.offset, name)
        })
        .collect()
}

#[test]
fn an_effect_list_types_its_records_where_they_are() {
    let header = header(&buffer());
    assert_eq!(header.params.index.len(), 2);
    assert_eq!(header.params.joints, [0x1c0]);
    let expected = [
        (0x30, "Generator"),
        (0xf0, "ParticleHit"),
        (0x140, "LevelCorrection"),
        (0x160, "LifeFrame"),
        (0x170, "MoveAdd"),
        (0x1c0, "Joint"),
        (0x230, "Boundary"),
        (0x260, "16 bytes"),
    ]
    .map(|(at, name)| (at, name.to_owned()));
    assert_eq!(regions(&header), expected);
    let bytes = round_trip(&EffectList::V20120306(header));
    assert_eq!(bytes, file(&buffer()));
}

#[rstest]
#[case::no_unit(vec![0u8; 0])]
#[case::one_byte(vec![1u8])]
fn an_effect_list_with_no_index_keeps_its_bytes(#[case] params: Vec<u8>) {
    let mut bytes = file(&params);
    bytes = set_word(bytes, 0x10, 0);
    let model = EffectList::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    assert_eq!(
        model.version_status(&Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::a_place_two_structs_name(|bytes: Vec<u8>| set_word(bytes, 0x20, 0x160), 0x160)]
#[case::a_generator_of_no_type(
    |bytes: Vec<u8>| set_word(set_word(bytes, 0x08, typed(0x10, 0x160)), 0x18, typed(0x10, 0x160)),
    0x30
)]
#[case::a_place_named_inside_a_record(|bytes: Vec<u8>| set_word(bytes, 0x1c0 + 0x68, 0x78), 0x230)]
#[case::an_offset_past_the_buffer(|bytes: Vec<u8>| set_word(bytes, 0x30 + 0xbc, 0x300 << 16), 0x30)]
fn an_effect_list_keeps_as_bytes_a_record_its_references_disagree_on(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] at: u32,
) {
    let params = spoil(buffer());
    let header = header(&params);
    let found = regions(&header)
        .into_iter()
        .find(|(offset, _)| *offset == at);
    assert!(
        found.is_some_and(|(_, name)| name.ends_with("bytes")),
        "{:?}",
        regions(&header)
    );
    let model = EffectList::V20120306(header);
    assert_eq!(model.write(Layout::Pc), Ok(file(&params)));
}

#[rstest]
#[case::a_region_moved(
    |header: &mut Header| header.params.records[1].offset += 4,
    Error::Invalid { what: "a region's offset", why: "it does not start where the region before it ends" }
)]
#[case::an_offset_inside_a_region(
    |header: &mut Header| header.params.index[0].life.offset = 0x164,
    Error::Invalid { what: "LifeParamOffset", why: "it names no region's start, or a region of another struct" }
)]
#[case::an_offset_to_another_struct(
    |header: &mut Header| header.params.index[1].moves.offset = 0x160,
    Error::Invalid { what: "MoveParamOffset", why: "it names no region's start, or a region of another struct" }
)]
#[case::a_record_s_offset(
    |header: &mut Header| {
        if let Record::Generator(generator) = &mut header.params.records[0].record {
            generator.word_bc.boundary_param_offset = 0x10;
        }
    },
    Error::Invalid { what: "BoundaryParamOffset", why: "it names no region's start, or a region of another struct" }
)]
fn an_effect_list_refuses_an_offset_its_regions_do_not_hold(
    #[case] spoil: fn(&mut Header),
    #[case] expected: Error,
) {
    let mut header = header(&buffer());
    spoil(&mut header);
    assert_eq!(
        EffectList::V20120306(header).write(Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::the_joint_index_fill(|bytes: Vec<u8>| set_word(bytes, 0x24, 1), "the joint index's fill")]
#[case::an_index_offset_past_the_buffer(|bytes: Vec<u8>| set_word(bytes, 0x04, typed(0, 0x400)), "ParticleParamOffset")]
#[case::an_index_offset_into_the_index(|bytes: Vec<u8>| set_word(bytes, 0x20, 0x10), "JointParamOffset")]
fn an_effect_list_refuses_a_buffer_its_write_would_not_give_back(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] what: &str,
) {
    let read = read(&spoil(buffer()));
    let refused = match &read {
        Err(Error::Unexpected { what, .. } | Error::Invalid { what, .. }) => *what,
        _ => "",
    };
    assert_eq!(refused, what, "{read:?}");
}

#[test]
fn an_effect_list_packs_its_bit_fields() {
    let bytes = EffectList::V20120306(header(&buffer()))
        .write(Layout::Pc)
        .expect("writes");
    let words = [0, 4, 8, 0x10, 0x14, 0x2c].map(|at| word(&bytes, at));
    assert_eq!(
        words,
        [0x004c_4645, 0x2012_0306, 0x270, 0x0001_0002, 0xabcd_f321, 0]
    );
}

#[rstest]
#[case::another_version(
    |bytes: Vec<u8>| set_word(bytes, 4, 0x2012_0224),
    Ok(EffectList::Unknown { version: 0x2012_0224, bytes: Rest(vec![]) })
)]
#[case::a_short_header(
    |mut bytes: Vec<u8>| { bytes.truncate(0x2e); bytes },
    Err(Error::Truncated { what: "rEffectList", at: 0 })
)]
#[case::a_size_past_the_end(
    |bytes: Vec<u8>| set_word(bytes, 8, 0x300),
    Err(Error::Truncated { what: "rEffectList", at: 0 })
)]
#[case::a_byte_after_the_buffer(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Err(Error::Trailing { at: 0x2a0, count: 1 })
)]
fn an_effect_list_s_other_bytes(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Result<EffectList, Error>,
) {
    let spoiled = spoil(file(&buffer()));
    let expected = expected.map(|model| match model {
        EffectList::Unknown { version, .. } => EffectList::Unknown {
            version,
            bytes: Rest(spoiled[8..].to_vec()),
        },
        model @ EffectList::V20120306(_) => model,
    });
    let read = EffectList::read(&spoiled, Layout::Pc);
    assert_eq!(read, expected);
    if let Ok(model) = read {
        assert_eq!(model.write(Layout::Pc), Ok(spoiled));
        assert!(matches!(
            model.version_status(&Layout::Pc.into()),
            VersionStatus::Uncited(_)
        ));
    }
}

#[rstest]
#[case::a_type_past_4_bits(|header: &mut Header| header.unit_move_type = 0x10, "UnitMoveType")]
#[case::reserved_bits_past_4(|header: &mut Header| header.header_0415 = 0x10, "EFLHeader0415")]
fn an_effect_list_the_header_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Header),
    #[case] what: &'static str,
) {
    let mut header = header(&buffer());
    spoil(&mut header);
    let model = EffectList::V20120306(header);
    assert_eq!(model.write(Layout::Pc), Err(Error::Overflow { what }));
}

#[test]
fn an_effect_list_s_field_table_names_each_bit_field() {
    let rows = EffectList::field_table(Layout::Pc);
    let at_0x14: Vec<_> = rows
        .iter()
        .filter(|row| row.offset == Some(0x14))
        .map(|row| (row.name, row.kind, row.width))
        .collect();
    assert_eq!(
        at_0x14,
        [
            ("UnitGeneratorType", "u32 : 4", Some(4)),
            ("UnitMoveType", "u32 : 4", Some(4)),
            ("JointShare", "u32 : 4", Some(4)),
            ("EFLHeader0415", "u32 : 4", Some(4)),
            ("EFLHeader1616", "u32 : 16", Some(4)),
        ]
    );
    let after: Vec<_> = rows.iter().map(|row| (row.name, row.offset)).collect();
    assert!(after.contains(&("EFLHeader3218", Some(0x18))), "{after:?}");
    assert!(after.contains(&("mpParamBuff", Some(0x30))), "{after:?}");
}

/// A buffer whose two units share one particle of type `code` at 0x30, `len` bytes long, with
/// the bytes `set` gives it.
fn particle_buffer(code: u32, len: usize, set: &[(usize, u8)]) -> Vec<u8> {
    let mut bytes = vec![0u8; len];
    bytes = set_word(bytes, 0x04, typed(code, 0x30));
    bytes = set_word(bytes, 0x14, typed(code, 0x30));
    for (at, value) in set {
        bytes[0x30 + at] = *value;
    }
    bytes
}

#[rstest]
#[case::a_lens_flare_and_its_elements(
    particle_buffer(7, 0x190, &[(0x40, 2)]),
    &[(0x30, "ParticleLensFlare"), (0x150, "LensFlareParam"), (0x170, "LensFlareParam")]
)]
#[case::a_fixed_line_and_its_offsets(
    particle_buffer(4, 0x110, &[(0x50, 1), (0x51, 1)]),
    &[(0x30, "ParticleLine"), (0x90, "LineFix"), (0x100, "LineOfs")]
)]
#[case::a_line_of_length(
    particle_buffer(4, 0xe0, &[(0x50, 4)]),
    &[(0x30, "ParticleLine"), (0x90, "LineLength")]
)]
#[case::a_cloth_chain(
    particle_buffer(14, 0x150, &[(0x50, 5)]),
    &[(0x30, "ParticleLine"), (0x90, "ClothChain")]
)]
#[case::a_cloth_curve(
    particle_buffer(14, 0x100, &[(0x50, 5), (0x53, 1 << 4)]),
    &[(0x30, "ParticleLine"), (0x90, "ClothCurve")]
)]
#[case::a_cloth_zigzag(
    particle_buffer(14, 0x150, &[(0x50, 5), (0x53, 2 << 4)]),
    &[(0x30, "ParticleLine"), (0x90, "ClothZigzag")]
)]
#[case::a_cloth_straight(
    particle_buffer(14, 0xb0, &[(0x50, 5), (0x53, 3 << 4)]),
    &[(0x30, "ParticleLine"), (0x90, "ClothStraight")]
)]
#[case::a_model_with_sub_tex_scrolls(
    particle_buffer(5, 0x1d0, &[(0x136, 0x40), (0x137, 0x01), (0x13b, 2)]),
    &[(0x30, "ParticleModel"), (0x170, "TexScrollBase"), (0x1a0, "TexScrollBase")]
)]
#[case::a_bloom_filter(particle_buffer(9, 0xb0, &[(0x40, 3)]), &[(0x30, "ParticleBloomFilter")])]
#[case::a_filter_of_no_struct(particle_buffer(9, 0x90, &[(0x40, 4)]), &[(0x30, "96 bytes")])]
#[case::a_spot_light(particle_buffer(10, 0x100, &[(0x45, 1)]), &[(0x30, "ParticleSpotLight")])]
#[case::a_point_light(particle_buffer(10, 0xb0, &[]), &[(0x30, "ParticleLight")])]
#[case::a_particle_past_the_buffer(particle_buffer(0, 0x80, &[]), &[(0x30, "80 bytes")])]
fn an_effect_list_types_a_particle_by_its_selectors(
    #[case] params: Vec<u8>,
    #[case] expected: &[(u32, &str)],
) {
    let header = header(&params);
    let expected: Vec<_> = expected
        .iter()
        .map(|(at, name)| (*at, (*name).to_owned()))
        .collect();
    assert_eq!(regions(&header), expected);
    assert_eq!(
        EffectList::V20120306(header).write(Layout::Pc),
        Ok(file(&params))
    );
}

#[rstest]
#[case::more_lens_flare_elements(
    particle_buffer(7, 0x190, &[(0x40, 2)]),
    |header: &mut Header| {
        if let Record::ParticleLensFlare(flare) = &mut header.params.records[0].record {
            flare.word_40.lens_flare_num = 3;
        }
    },
    "LensFlareNum"
)]
#[case::another_line_type(
    particle_buffer(4, 0xe0, &[(0x50, 4)]),
    |header: &mut Header| {
        if let Record::ParticleLine(line) = &mut header.params.records[0].record {
            line.word_50.line_type = 2;
        }
    },
    "LineType"
)]
#[case::another_cloth_type(
    particle_buffer(14, 0x150, &[(0x50, 5)]),
    |header: &mut Header| {
        if let Record::ParticleLine(line) = &mut header.params.records[0].record {
            line.word_50.cloth_type = 2;
        }
    },
    "ClothType"
)]
#[case::more_sub_tex_scrolls(
    particle_buffer(5, 0x1d0, &[(0x136, 0x40), (0x137, 0x01), (0x13b, 2)]),
    |header: &mut Header| {
        if let Record::ParticleModel(model) = &mut header.params.records[0].record {
            model.word_138.sub_tex_scroll_num = 3;
        }
    },
    "SubTexScrollParamOffset"
)]
fn an_effect_list_refuses_a_selector_its_regions_do_not_hold(
    #[case] params: Vec<u8>,
    #[case] spoil: fn(&mut Header),
    #[case] what: &'static str,
) {
    let mut header = header(&params);
    spoil(&mut header);
    assert_eq!(
        EffectList::V20120306(header).write(Layout::Pc),
        Err(Error::Invalid {
            what,
            why: "it names no region's start, or a region of another struct"
        })
    );
}

#[rstest]
#[case::u32_and_vector3_on_generator(
    {
        let mut bytes = vec![0u8; 0x120];
        bytes = set_word(bytes, 0x00, typed(0, 0x30));
        bytes = set_word(bytes, 0x08, 1);
        bytes = set_word(bytes, 0x30 + 0xb4, 0xc0 | (0xd0 << 16));
        bytes = set_word(bytes, 0xf0, 1);
        bytes = set_word(bytes, 0x100, 1);
        bytes
    },
    &[(0x30, "Generator"), (0xf0, "KeyframesU32"), (0x100, "KeyframesVector3")]
)]
#[case::f32_and_color_on_particle_light(
    {
        let mut bytes = vec![0u8; 0xd0];
        bytes = set_word(bytes, 0x04, typed(10, 0x30));
        bytes = set_word(bytes, 0x30 + 0x38, 0x80);
        bytes = set_word(bytes, 0x30 + 0x44, 0x90 << 16);
        bytes = set_word(bytes, 0xb0, 1);
        bytes = set_word(bytes, 0xc0, 1);
        bytes
    },
    &[(0x30, "ParticleLight"), (0xb0, "KeyframesF32"), (0xc0, "KeyframesColor")]
)]
#[case::move_rot_vector3_without_fix_angle(
    {
        let mut bytes = vec![0u8; 0xa0];
        bytes = set_word(bytes, 0x0c, typed(1, 0x30));
        bytes = set_word(bytes, 0x30 + 0x38, 0x50);
        bytes = set_word(bytes, 0x80, 1);
        bytes
    },
    &[(0x30, "MoveAdd"), (0x80, "KeyframesVector3")]
)]
#[case::move_rot_fix_angle_vector3(
    {
        let mut bytes = vec![0u8; 0xa0];
        bytes = set_word(bytes, 0x0c, typed(1, 0x30));
        bytes = set_word(bytes, 0x30, 0x100);
        bytes = set_word(bytes, 0x30 + 0x38, 0x50);
        bytes = set_word(bytes, 0x80, 1);
        bytes
    },
    &[(0x30, "MoveAdd"), (0x80, "KeyframesFixAngleVector3")]
)]
#[case::nonzero_padding_kept_as_unknown(
    {
        let mut bytes = vec![0u8; 0x90];
        bytes = set_word(bytes, 0x0c, typed(1, 0x30));
        bytes = set_word(bytes, 0x30 + 0x38, 0x50);
        bytes[0x8f] = 1;
        bytes
    },
    &[(0x30, "MoveAdd"), (0x80, "16 bytes")]
)]
fn an_effect_list_types_each_keyframe_evaluator(
    #[case] params: Vec<u8>,
    #[case] expected: &[(u32, &str)],
) {
    let header = header(&params);
    let expected: Vec<_> = expected
        .iter()
        .map(|(at, name)| (*at, (*name).to_owned()))
        .collect();
    assert_eq!(regions(&header), expected);
    assert_eq!(
        EffectList::V20120306(header).write(Layout::Pc),
        Ok(file(&params))
    );
}

#[test]
fn an_effect_list_refuses_toggling_fix_angle_flag_without_changing_keyframe_kind() {
    let mut bytes = vec![0u8; 0xa0];
    bytes = set_word(bytes, 0x0c, typed(1, 0x30));
    bytes = set_word(bytes, 0x30 + 0x38, 0x50);
    bytes = set_word(bytes, 0x80, 1);
    let mut header = header(&bytes);
    if let Record::MoveAdd(moves) = &mut header.params.records[0].record {
        moves.base.base.move_option_flag |= 0x100;
    }
    assert_eq!(
        EffectList::V20120306(header).write(Layout::Pc),
        Err(Error::Invalid {
            what: "KeyframeRotParamOffset",
            why: "it names no region's start, or a region of another struct"
        })
    );
}
