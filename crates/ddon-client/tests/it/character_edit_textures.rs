//! The textures a character edit gives its models: each of the eyebrow, makeup and scar fields
//! picks the palette record whose `mUID` is its value, or none with why; the eyebrow's UV
//! offset; the part display bits of the eyebrow texture and the two scar flags; the palette set
//! of each unit type; a palette of another version refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Error;
use ddon_client::character_edit::textures::{
    EYEBROW_PALETTE, EditTexture, NoTexture, PaletteSet, PartsDisp, Picked,
    TEXTURE_PALETTE_VERSION, TexturePalettes, edit_textures,
};
use ddon_client::character_edit::{EditParam, EditValue, EditValues, UnitType, VALUE_NAMES};
use ddon_client::core::Rest;
use ddon_client::dti::ResPathId;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{CCharacterEditTexturePalette, CharacterEditTexturePalette, Tbl2Body};
use rstest::rstest;

/// A palette whose records hold `uids` in row order, the record of uid `u` the texture
/// `base + u`; a uid of 99 holds no path.
fn palette(base: u64, uids: &[u32]) -> CharacterEditTexturePalette {
    CharacterEditTexturePalette::V34(Tbl2Body {
        head: (),
        records: uids
            .iter()
            .map(|&uid| CCharacterEditTexturePalette {
                icon_no: 0,
                release_version: 0,
                flag: 0,
                uid,
                path: if uid == 99 { 0 } else { base + u64::from(uid) },
                random: 0,
            })
            .collect(),
    })
}

/// Eyebrow uids 0 to 2 (textures from 1000), makeup uids 0, 1, 3 and 99 (from 2000), scar uids
/// 0, 100 and 101 (from 3000).
fn palettes() -> TexturePalettes {
    TexturePalettes::new(
        &palette(1000, &[0, 1, 2]),
        &palette(2000, &[0, 1, 3, 99]),
        &palette(3000, &[0, 100, 101]),
    )
    .expect("the palettes read")
}

/// The three texture fields of an edit, its flag and its eyebrow offset.
#[derive(Clone, Copy, Default)]
struct Fields {
    eyebrow: i32,
    makeup: i32,
    scar: i32,
    flag: u32,
    offset: [f32; 2],
}

/// An edit of `fields`, every other member 0.
fn param(fields: Fields) -> EditParam {
    let mut values = EditValues::default();
    for (name, value) in VALUE_NAMES.iter().zip(values.0.iter_mut()) {
        let slider = match *name {
            "mEyebrowUVOffsetX" => fields.offset[0],
            "mEyebrowUVOffsetY" => fields.offset[1],
            _ => 0.0,
        };
        *value = EditValue {
            value: F32(slider),
            ..EditValue::default()
        };
    }
    EditParam {
        version: 0,
        unit_type: 3,
        flag: fields.flag,
        body_type: 0,
        hair: 0,
        beard: 0,
        makeup: fields.makeup,
        scar: fields.scar,
        voice: 0,
        voice_pitch: 0,
        race: 0,
        personality: 0,
        speech_freq: 0,
        eye_preset_no: 0,
        nose_preset_no: 0,
        mouth_preset_no: 0,
        eyebrow_tex_no: fields.eyebrow,
        color_skin: 0,
        color_hair: 0,
        color_beard: 0,
        color_eyebrow: 0,
        color_r_eye: 0,
        color_l_eye: 0,
        color_makeup: 0,
        values,
    }
}

/// A record picked at `row` with the texture `id`.
const fn at(row: usize, id: u64) -> Picked {
    Picked {
        row,
        path: ResPathId(id),
    }
}

#[rstest]
#[case::the_first(0, Ok(at(0, 1000)))]
#[case::the_last(2, Ok(at(2, 1002)))]
#[case::one_past(3, Err(NoTexture::NoRecord))]
#[case::below_0(-1, Err(NoTexture::Negative))]
fn the_eyebrow_number_picks_its_record(
    #[case] value: i32,
    #[case] expected: Result<Picked, NoTexture>,
) {
    let fields = Fields {
        eyebrow: value,
        ..Fields::default()
    };
    let textures = edit_textures(&param(fields), &palettes());
    assert_eq!(
        textures.eyebrow,
        EditTexture {
            field: "mEyebrowTexNo",
            value,
            picked: expected
        }
    );
    assert_eq!(textures.parts_disp.eyebrow, expected.is_ok());
}

#[rstest]
#[case::makeup_0_and_scar_0(0, 0, Ok(at(0, 2000)), Ok(at(0, 3000)))]
#[case::a_uid_past_its_row(3, 100, Ok(at(2, 2003)), Ok(at(1, 3100)))]
#[case::a_uid_past_the_row_count(1, 101, Ok(at(1, 2001)), Ok(at(2, 3101)))]
#[case::a_uid_no_record_holds(2, 1, Err(NoTexture::NoRecord), Err(NoTexture::NoRecord))]
#[case::a_row_number_that_is_no_uid(1, 2, Ok(at(1, 2001)), Err(NoTexture::NoRecord))]
#[case::a_record_without_a_path(99, 0, Err(NoTexture::NoPath { row: 3 }), Ok(at(0, 3000)))]
#[case::below_0(-1, -100, Err(NoTexture::Negative), Err(NoTexture::Negative))]
#[case::the_least(i32::MIN, i32::MAX, Err(NoTexture::Negative), Err(NoTexture::NoRecord))]
fn the_makeup_and_the_scar_pick_the_record_of_their_uid(
    #[case] makeup: i32,
    #[case] scar: i32,
    #[case] expected_makeup: Result<Picked, NoTexture>,
    #[case] expected_scar: Result<Picked, NoTexture>,
) {
    let fields = Fields {
        makeup,
        scar,
        ..Fields::default()
    };
    let textures = edit_textures(&param(fields), &palettes());
    assert_eq!(
        (textures.makeup, textures.scar),
        (
            EditTexture {
                field: "mMakeup",
                value: makeup,
                picked: expected_makeup
            },
            EditTexture {
                field: "mScar",
                value: scar,
                picked: expected_scar
            }
        )
    );
}

#[rstest]
#[case::no_bit(0, 0, 0x1000)]
#[case::the_set_bits_alone(3, 0, 0x1000)]
#[case::the_arisen_scar_shown(4, 0, 0x3000)]
#[case::the_pawn_scar_shown(8, 0, 0x5000)]
#[case::both_shown(12, 0, 0x7000)]
#[case::every_bit(0xf, 0, 0x7000)]
#[case::no_eyebrow_texture(12, 9, 0x6000)]
fn the_part_bits_follow_the_eyebrow_texture_and_the_scar_flags(
    #[case] flag: u32,
    #[case] eyebrow: i32,
    #[case] bits: u32,
) {
    let fields = Fields {
        eyebrow,
        flag,
        ..Fields::default()
    };
    let parts = edit_textures(&param(fields), &palettes()).parts_disp;
    assert_eq!(parts.bits(), bits);
    assert_eq!(parts.bits() & !PartsDisp::MASK, 0);
    assert_eq!(
        (parts.arisen_scar, parts.pawn_scar),
        (flag & 4 != 0, flag & 8 != 0)
    );
}

#[rstest]
#[case::at_rest([0.0, 0.0], [0.0, 0.0])]
#[case::x_is_negated([0.25, 0.0], [-0.25, 0.0])]
#[case::y_is_kept([0.0, 0.5], [0.0, 0.5])]
#[case::both([-0.125, -0.5], [0.125, -0.5])]
fn the_eyebrow_offset_negates_x(#[case] sliders: [f32; 2], #[case] expected: [f32; 2]) {
    let fields = Fields {
        offset: sliders,
        ..Fields::default()
    };
    let offset = edit_textures(&param(fields), &palettes()).uv_offset;
    assert_eq!(offset, expected);
}

/// A palette set, its folder's name and its two palettes' paths under the palettes' folder.
#[derive(Clone, Copy)]
struct SetPaths {
    set: PaletteSet,
    name: &'static str,
    makeup: &'static str,
    scar: &'static str,
}

const PLAYER: SetPaths = SetPaths {
    set: PaletteSet::Player,
    name: "pl",
    makeup: "pl\\pl_makeup",
    scar: "pl\\pl_scar",
};
const NPC: SetPaths = SetPaths {
    set: PaletteSet::Npc,
    name: "np",
    makeup: "np\\npc_makeup",
    scar: "np\\npc_scar",
};
const ONE_OFF_NPC: SetPaths = SetPaths {
    set: PaletteSet::OneOffNpc,
    name: "np_one",
    makeup: "np_one\\npc_one_makeup",
    scar: "np_one\\npc_one_scar",
};

#[rstest]
#[case::player(0, Some(PLAYER))]
#[case::pawn(1, Some(PLAYER))]
#[case::npc(2, Some(NPC))]
#[case::one_off_npc(3, Some(ONE_OFF_NPC))]
#[case::past_the_names(4, None)]
fn each_unit_type_reads_its_set_of_palettes(
    #[case] unit_type: u32,
    #[case] expected: Option<SetPaths>,
) {
    let set = PaletteSet::of(UnitType::from_value(unit_type));
    assert_eq!(set, expected.map(|paths| paths.set));
    let folder = EYEBROW_PALETTE
        .strip_suffix("common\\eyebrow")
        .expect("the palettes' folder");
    if let (Some(set), Some(paths)) = (set, expected) {
        assert_eq!(set.name(), paths.name);
        assert_eq!(set.makeup_palette(), format!("{folder}{}", paths.makeup));
        assert_eq!(set.scar_palette(), format!("{folder}{}", paths.scar));
    }
}

#[rstest]
#[case::eyebrow(0)]
#[case::makeup(1)]
#[case::scar(2)]
fn a_texture_palette_of_another_version_is_refused(#[case] which: usize) {
    let mut three = [palette(0, &[0]), palette(0, &[0]), palette(0, &[0])];
    three[which] = CharacterEditTexturePalette::Unknown {
        version: 33,
        bytes: Rest(Vec::new()),
    };
    let [eyebrow, makeup, scar] = &three;
    let refused: Result<TexturePalettes, Error> = TexturePalettes::new(eyebrow, makeup, scar);
    assert_eq!(refused, Err(TEXTURE_PALETTE_VERSION));
}

#[test]
fn an_empty_palette_picks_nothing() {
    let empty = TexturePalettes::default();
    let textures = edit_textures(&param(Fields::default()), &empty);
    assert_eq!(textures.eyebrow.picked, Err(NoTexture::NoRecord));
    assert_eq!(textures.makeup.picked, Err(NoTexture::NoRecord));
    assert_eq!(textures.scar.picked, Err(NoTexture::NoRecord));
    assert_eq!(textures.parts_disp.bits(), 0);
    assert_eq!(
        NoTexture::NoRecord.to_string(),
        "no record of the palette has the value as its mUID"
    );
}
