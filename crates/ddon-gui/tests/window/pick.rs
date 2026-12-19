//! The drop-down: its search over the choices, and a list of a hundred thousand choices opened,
//! searched, moved through with the arrows, picked with Enter and closed with Escape, drawing a
//! screenful of rows at most.

use ddon_gui::pick::{self, Choices, ROWS};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Key};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;

fn choices() -> Choices {
    Choices::new(
        ["any", "rTexture", "rModel", "rGUIFont", "rSoundBank"]
            .map(str::to_owned)
            .to_vec(),
    )
}

#[rstest]
#[case::the_empty_search("", &[0, 1, 2, 3, 4])]
#[case::one("texture", &[1])]
#[case::in_any_case("RMODEL", &[2])]
#[case::anywhere_in_the_label("o", &[2, 3, 4])]
#[case::none("sky", &[])]
fn the_search_keeps_the_choices_holding_it(#[case] query: &str, #[case] kept: &[usize]) {
    assert_eq!(choices().matching(query), kept);
}

#[rstest]
#[case::cjk_suffix("龍の剣", "の剣", true)]
#[case::mixed_ascii_suffix("テスト.arc", ".arc", true)]
#[case::accented_suffix("café", "fé", true)]
#[case::digit_prefix("boss_100_hp", "100_hp", true)]
#[case::zero_prefix("item_00_a", "00_a", true)]
#[case::combining_exact("a\u{301}", "a\u{301}", true)]
#[case::combining_mismatch("e\u{301}é", "eé", false)]
#[case::full_fold_dotted_i("İ", "i\u{307}", true)]
#[case::lone_combining_mark_inside_fold("İ", "\u{307}", false)]
fn substring_matching_handles_unicode_digits_and_combining_marks(
    #[case] label: &str,
    #[case] query: &str,
    #[case] matches: bool,
) {
    let found = Choices::new(vec![label.to_owned()]).matching(query);
    assert_eq!(!found.is_empty(), matches, "{label:?} vs {query:?}");
}

/// How many choices the large list holds.
const MANY: usize = 100_000;

/// A window of one drop-down over [`MANY`] choices, and the choice last picked.
fn many() -> Harness<'static, (Choices, Option<usize>)> {
    let labels = (0..MANY).map(|at| format!("choice {at:06}")).collect();
    Harness::builder()
        .with_size(egui::vec2(600.0, 600.0))
        .build_ui_state(
            |ui, (choices, picked): &mut (Choices, Option<usize>)| {
                let shown = picked
                    .and_then(|at| choices.label(at))
                    .unwrap_or("none")
                    .to_owned();
                if let Some(at) = pick::combo(ui, "Many", &shown, choices) {
                    *picked = Some(at);
                }
            },
            (Choices::new(labels), None),
        )
}

fn rows_drawn(harness: &Harness<'_, (Choices, Option<usize>)>) -> usize {
    harness.query_all_by_label_contains("choice 0").count()
}

#[test]
fn a_long_list_draws_a_screenful_and_is_picked_from_the_keyboard() {
    let mut harness = many();
    harness.run();
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    let drawn = rows_drawn(&harness);
    assert!(drawn > 0 && drawn <= ROWS + 2, "{drawn} rows drawn");
    harness
        .get_by_role_and_label(Role::TextInput, "Many search")
        .type_text("99");
    harness.run();
    // Thousands of labels hold 99, 000099 the first and 000199 the second: the list still
    // draws a screenful.
    let drawn = rows_drawn(&harness);
    assert!(drawn > 0 && drawn <= ROWS + 2, "{drawn} rows drawn");
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().1, Some(199));
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Many search")
            .is_none(),
        "the list closes on a pick"
    );
}

#[test]
fn escape_closes_the_list_without_a_pick() {
    let mut harness = many();
    harness.run();
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    harness.get_by_role_and_label(Role::TextInput, "Many search");
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Many search")
            .is_none()
    );
    assert_eq!(harness.state().1, None);
}

#[test]
fn a_click_picks_a_row_and_the_search_starts_empty_again() {
    let mut harness = many();
    harness.run();
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "Many search")
        .type_text("042");
    harness.run();
    harness.get_by_label("choice 000420").click();
    harness.run();
    assert_eq!(harness.state().1, Some(420));
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    assert!(rows_drawn(&harness) > 1, "the search is empty again");
}
