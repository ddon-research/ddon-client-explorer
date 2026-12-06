//! Which parts a character draws: the montages, the hide word over the body-part lists, the
//! scars, the gun rule and the underwear.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::montage_builder;

use ddon_client::parts_display::{
    Display, DisplayInput, FirstWeapon, Piece, Scars, Slot, Underwear, display,
};
use ddon_client::parts_info::{PartList, PartsTable};
use montage_builder::{Parts, kind, montage};
use rstest::rstest;

/// Body-part lists shaped as the game's: list `i` holds the parts at `LISTS[i]`.
const LISTS: [&[i16]; 21] = [
    &[65],
    &[60],
    &[50],
    &[1],
    &[2],
    &[3],
    &[4],
    &[140],
    &[5, 11],
    &[6],
    &[7],
    &[145],
    &[155],
    &[100],
    &[105],
    &[8],
    &[9],
    &[10],
    &[110],
    &[117],
    &[150],
];

/// The body's parts, among them the scars (13, 14) and the underwear's (250, 251).
const BODY: &[u16] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 13, 14, 250, 251];
const HAIR: &[u16] = &[50];

fn table(lists: &[&[i16]]) -> PartsTable {
    PartsTable {
        lists: lists
            .iter()
            .map(|parts| PartList {
                parts: parts.to_vec(),
                end: -1,
            })
            .collect(),
    }
}

/// A piece: its slot, model type, its montage's hide word (no montage for `None`) and parts,
/// and its model's part numbers. Its one montage hides the parts of type 1 and draws those of
/// type 2 whose group bit 0 is set.
type PieceCase<'a> = (Slot, u32, Option<u32>, Parts<'a>, &'a [u16]);

/// A piece's case, its arrays given as slices.
const fn piece<'a>(
    slot: Slot,
    model_type: u32,
    hide: Option<u32>,
    montage_parts: Parts<'a>,
    parts: &'a [u16],
) -> PieceCase<'a> {
    (slot, model_type, hide, montage_parts, parts)
}

/// The display of the pieces `cases`.
fn shown(cases: &[PieceCase<'_>], scars: Scars, weapon: FirstWeapon) -> Display {
    let montages: Vec<_> = cases
        .iter()
        .map(|&(_, model_type, hide, parts, _)| {
            hide.map(|hide| montage(model_type, parts, &[kind(&[(1, 255)])], &[Some(0)], &[hide]))
        })
        .collect();
    let pieces: Vec<Piece<'_>> = cases
        .iter()
        .zip(&montages)
        .map(|(&(slot, model_type, _, _, parts), montage)| Piece {
            slot,
            model_type,
            montage: montage.as_ref(),
            model_parts: 0,
            parts,
        })
        .collect();
    let pl_parts = table(&LISTS);
    let equip_parts = table(&[&[120], &[130, 150], &[160], &[150], &[100], &[110], &[170]]);
    let input = DisplayInput {
        body: BODY,
        pieces: &pieces,
        hair: HAIR,
        beard: &[60],
        makeup: &[],
        pl_parts: &pl_parts,
        equip_parts: &equip_parts,
        scars,
        weapon,
    };
    display(&input).expect("the montages read")
}

/// A model of the display.
#[derive(Clone, Copy, Debug)]
enum Model {
    Body,
    Piece,
    Hair,
}

const NONE: Scars = Scars {
    arisen: false,
    pawn: false,
};
const ARISEN: Scars = Scars {
    arisen: true,
    pawn: false,
};
const PAWN: Scars = Scars {
    arisen: false,
    pawn: true,
};
const OTHER: FirstWeapon = FirstWeapon::Other;
const GUN: FirstWeapon = FirstWeapon::Gun;
const ARM: Slot = Slot::ArmorArm;

#[rstest]
#[case::no_piece(&[], NONE, OTHER, &[(Model::Body, 7, true), (Model::Body, 0, true), (Model::Hair, 50, true)])]
#[case::a_list_hidden_by_the_hide_word(&[piece(ARM, 3, Some(0x400), &[], &[])], NONE, OTHER, &[(Model::Body, 7, false), (Model::Body, 6, true)])]
#[case::a_bit_outside_the_mask(&[piece(ARM, 1, Some(0x400), &[], &[])], NONE, OTHER, &[(Model::Body, 7, true)])]
#[case::a_piece_with_no_montage(&[piece(ARM, 3, None, &[], &[])], NONE, OTHER, &[(Model::Body, 7, true)])]
#[case::the_montage_s_choice(&[piece(ARM, 0, Some(0), &[(150, 1, 1), (151, 2, 1), (152, 2, 2)], &[150, 151, 152])], NONE, OTHER, &[(Model::Piece, 150, false), (Model::Piece, 151, true), (Model::Piece, 152, false)])]
#[case::hair_drawn_by_flag_alone(&[piece(ARM, 0, Some(0), &[(50, 1, 1)], &[50])], NONE, OTHER, &[(Model::Hair, 50, true), (Model::Piece, 50, false)])]
#[case::hair_under_a_hidden_list(&[piece(ARM, 0, Some(0x4), &[], &[])], NONE, OTHER, &[(Model::Hair, 50, false)])]
#[case::no_scar_set(&[], NONE, OTHER, &[(Model::Body, 13, false), (Model::Body, 14, false)])]
#[case::the_arisen_scar_shown(&[], ARISEN, OTHER, &[(Model::Body, 13, true), (Model::Body, 14, false)])]
#[case::the_arisen_scar_under_list_8(&[piece(ARM, 7, Some(0x100), &[], &[])], ARISEN, OTHER, &[(Model::Body, 13, false)])]
#[case::the_arisen_scar_hidden_by_a_montage(&[piece(ARM, 0, Some(0), &[(13, 1, 1)], &[])], ARISEN, OTHER, &[(Model::Body, 13, false)])]
#[case::the_pawn_scar_shown(&[], PAWN, OTHER, &[(Model::Body, 14, true), (Model::Body, 13, false)])]
#[case::the_pawn_scar_under_list_10(&[piece(ARM, 3, Some(0x400), &[], &[])], PAWN, OTHER, &[(Model::Body, 14, false)])]
#[case::a_gun_on_model_type_3(&[piece(ARM, 3, None, &[], &[150, 105])], NONE, GUN, &[(Model::Piece, 150, false), (Model::Piece, 105, true), (Model::Body, 7, false)])]
#[case::a_gun_on_model_type_4(&[piece(ARM, 4, None, &[], &[150, 105])], NONE, GUN, &[(Model::Piece, 150, true), (Model::Piece, 105, false)])]
#[case::a_gun_on_another_type(&[piece(ARM, 1, None, &[], &[150, 105])], NONE, GUN, &[(Model::Piece, 150, true), (Model::Piece, 105, true), (Model::Body, 7, false)])]
#[case::no_gun(&[piece(ARM, 3, None, &[], &[150])], NONE, OTHER, &[(Model::Piece, 150, true), (Model::Body, 7, true)])]
fn the_display_follows_the_rules(
    #[case] pieces: &[PieceCase<'_>],
    #[case] scars: Scars,
    #[case] weapon: FirstWeapon,
    #[case] expected: &[(Model, u16, bool)],
) {
    let display = shown(pieces, scars, weapon);
    for &(model, part, drawn) in expected {
        let set = match model {
            Model::Body => &display.body,
            Model::Piece => &display.pieces[0],
            Model::Hair => &display.hair,
        };
        assert_eq!(set.contains(&part), drawn, "{model:?} part {part}");
    }
}

#[rstest]
#[case::bare(&[], true, true)]
#[case::model_type_5(&[piece(ARM, 5, None, &[], &[])], false, true)]
#[case::model_type_4(&[piece(ARM, 4, None, &[], &[])], true, false)]
#[case::model_type_7(&[piece(ARM, 7, None, &[], &[])], false, false)]
#[case::model_type_9(&[piece(ARM, 9, None, &[], &[])], false, false)]
#[case::the_waist_hidden(&[piece(ARM, 2, Some(0x8000), &[], &[])], false, true)]
#[case::the_wear_leg_hidden(&[piece(ARM, 2, Some(0x4_0000), &[], &[])], false, true)]
#[case::the_breast_hidden(&[piece(ARM, 1, Some(0x100), &[], &[])], true, false)]
#[case::the_wear_body_hidden(&[piece(ARM, 1, Some(0x2000), &[], &[])], true, false)]
fn the_underwear_follows_the_armour_and_the_body(
    #[case] pieces: &[PieceCase<'_>],
    #[case] trousers: bool,
    #[case] brassiere: bool,
) {
    let display = shown(pieces, NONE, OTHER);
    assert_eq!(
        display.underwear,
        Underwear {
            trousers,
            brassiere
        }
    );
    assert_eq!(display.body.contains(&251), trousers);
    assert_eq!(display.body.contains(&250), brassiere);
}

#[test]
fn the_hide_word_is_the_pieces_words_together() {
    let pieces = [
        piece(ARM, 3, Some(0x400), &[], &[]),
        piece(Slot::WearBody, 5, Some(0x3_8000), &[], &[]),
    ];
    assert_eq!(shown(&pieces, NONE, OTHER).hide, 0x3_8400);
}
