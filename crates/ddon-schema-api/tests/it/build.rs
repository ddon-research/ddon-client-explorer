//! The client build: a build number's eight digits, ranges of builds, a version cited for some
//! builds and the read that selects a layout by the context's build.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_schema_api::core::{Ps4Route, ReadContext, Resource, Rest, VersionStatus, resource};
use ddon_schema_api::{
    BuildNumber, BuildRange, ClientBuild, Error, Layout, MalformedBuild, Platform, SEASON1,
    SEASON1_TO_2, SEASON2,
};
use rstest::rstest;

fn number(text: &str) -> BuildNumber {
    text.parse().expect("eight digits")
}

fn build(number_text: Option<&str>) -> ReadContext {
    ReadContext::new(ClientBuild {
        platform: Platform::Pc,
        number: number_text.map(number),
    })
}

fn range(from: Option<&str>, to: Option<&str>) -> BuildRange {
    BuildRange {
        from: from.map(number),
        to: to.map(number),
    }
}

#[rstest]
#[case::season_2("02030004", Ok(2_030_004))]
#[case::season_1("01010004", Ok(1_010_004))]
#[case::the_largest("99999999", Ok(99_999_999))]
#[case::zero("00000000", Ok(0))]
#[case::seven_digits("2030004", Err(()))]
#[case::nine_digits("020300040", Err(()))]
#[case::a_letter("0203000a", Err(()))]
#[case::a_sign("+2030004", Err(()))]
#[case::empty("", Err(()))]
fn a_build_number_is_exactly_eight_digits(#[case] text: &str, #[case] expected: Result<u32, ()>) {
    let parsed = text.parse::<BuildNumber>();
    match expected {
        Ok(value) => {
            let parsed = parsed.expect("it parses");
            assert_eq!(parsed.get(), value);
            assert_eq!(parsed.to_string(), text);
        }
        Err(()) => assert_eq!(parsed, Err(MalformedBuild(text.to_owned()))),
    }
}

#[rstest]
#[case::the_first(range(Some("02030004"), Some("02030010")), "02030004", true)]
#[case::the_last(range(Some("02030004"), Some("02030010")), "02030010", true)]
#[case::one_before(range(Some("02030004"), Some("02030010")), "02030003", false)]
#[case::one_after(range(Some("02030004"), Some("02030010")), "02030011", false)]
#[case::open_start(range(None, Some("01999999")), "01010004", true)]
#[case::open_end(range(Some("03000000"), None), "03040008", true)]
#[case::season1_before(SEASON1, "01010003", false)]
#[case::season1_first(SEASON1, "01010004", true)]
#[case::season1_last(SEASON1, "01020003", true)]
#[case::season1_after(SEASON1, "01020004", false)]
#[case::season1_to_2_before(SEASON1_TO_2, "01010003", false)]
#[case::season1_to_2_s1_first(SEASON1_TO_2, "01010004", true)]
#[case::season1_to_2_s1_last(SEASON1_TO_2, "01020003", true)]
#[case::season1_to_2_s2_first(SEASON1_TO_2, "02030004", true)]
#[case::season1_to_2_s2_last(SEASON1_TO_2, "02030010", true)]
#[case::season1_to_2_after(SEASON1_TO_2, "02030011", false)]
#[case::open_both(range(None, None), "00000000", true)]
fn a_range_holds_the_builds_between_its_ends(
    #[case] builds: BuildRange,
    #[case] text: &str,
    #[case] expected: bool,
) {
    assert_eq!(builds.contains(number(text)), expected);
}

#[rstest]
#[case::disjoint(range(None, Some("01999999")), range(Some("02000000"), None), false)]
#[case::touching(range(None, Some("02000000")), range(Some("02000000"), None), true)]
#[case::nested(SEASON2, range(Some("02030005"), Some("02030006")), true)]
#[case::season1_and_season2(SEASON1, SEASON2, false)]
#[case::season1_to_2_and_season1(SEASON1_TO_2, SEASON1, true)]
#[case::season1_to_2_and_season2(SEASON1_TO_2, SEASON2, true)]
#[case::both_open(range(None, None), range(Some("03040008"), None), true)]
fn two_ranges_overlap_where_they_share_a_build(
    #[case] first: BuildRange,
    #[case] second: BuildRange,
    #[case] expected: bool,
) {
    assert_eq!(first.overlaps(second), expected);
    assert_eq!(second.overlaps(first), expected);
}

/// A synthetic class whose version 2 has two layouts, one per build range, and a version 3
/// cited for the season 2 builds.
#[resource(class = "rRanged", ext = "rng", ps4 = Ps4Route::Same)]
#[derive(Debug, Clone, PartialEq)]
enum Ranged {
    #[brw(magic = 2u32)]
    #[builds(from = 01000000, to = 01999999)]
    Early(u8),
    #[brw(magic = 2u32)]
    #[builds(from = 02000000)]
    Later(u16),
    #[brw(magic = 3u32)]
    Season2(u32),
    Unknown {
        version: u32,
        bytes: Rest,
    },
}

#[rstest]
#[case::the_early_build(Some("01010004"), &[2, 0, 0, 0, 7], Ranged::Early(7))]
#[case::the_later_build(Some("02030004"), &[2, 0, 0, 0, 7, 8], Ranged::Later(0x0807))]
fn a_version_of_several_layouts_reads_the_one_its_build_cites(
    #[case] number_text: Option<&str>,
    #[case] bytes: &[u8],
    #[case] expected: Ranged,
) {
    let ctx = build(number_text);
    assert_eq!(Ranged::read(bytes, ctx).as_ref(), Ok(&expected));
    assert_eq!(expected.write(ctx).as_deref(), Ok(bytes));
}

#[rstest]
#[case::no_build_number(None)]
#[case::a_build_no_range_covers(Some("00000000"))]
fn a_version_read_in_a_build_its_ranges_leave_out_is_refused_by_name(
    #[case] number_text: Option<&str>,
) {
    let ctx = build(number_text);
    assert_eq!(
        Ranged::read(&[2, 0, 0, 0, 7, 8], ctx),
        Err(Error::UnknownBuild {
            class: "rRanged",
            build: ctx.build,
        })
    );
}

#[rstest]
#[case::early_truncated("01010004", &[2, 0, 0, 0])]
#[case::later_truncated("02030004", &[2, 0, 0, 0, 7])]
fn a_parse_error_in_the_matching_build_variant_is_preserved(
    #[case] number_text: &str,
    #[case] bytes: &[u8],
) {
    assert_eq!(
        Ranged::read(bytes, build(Some(number_text))),
        Err(Error::Truncated {
            what: "rRanged",
            at: 0,
        })
    );
}

#[rstest]
#[case::its_own_build(Ranged::Season2(1), Some("02030004"), VersionStatus::Expected)]
#[case::no_build_number(Ranged::Season2(1), None, VersionStatus::Expected)]
#[case::another_build(
    Ranged::Season2(1),
    Some("03040008"),
    VersionStatus::OtherBuild(SEASON2)
)]
#[case::uncited(
    Ranged::Unknown { version: 9, bytes: Rest(vec![1]) },
    Some("02030004"),
    VersionStatus::Uncited(9)
)]
fn a_version_status_is_relative_to_the_build_read(
    #[case] model: Ranged,
    #[case] number_text: Option<&str>,
    #[case] expected: VersionStatus,
) {
    assert_eq!(model.version_status(&build(number_text)), expected);
}

#[rstest]
#[case::cited(Ranged::Season2(1), None)]
#[case::uncited(Ranged::Unknown { version: 9, bytes: Rest(vec![1]) }, Some(9))]
fn a_typed_view_of_a_file_kept_as_bytes_is_refused_by_name(
    #[case] model: Ranged,
    #[case] uncited: Option<u32>,
) {
    let ctx = build(Some("02030004"));
    let expected = match uncited {
        None => Ok(model.clone()),
        Some(word) => Err(Error::UncitedVersion {
            class: "rRanged",
            word,
            build: ctx.build,
        }),
    };
    assert_eq!(model.cited(&ctx), expected);
}

#[test]
fn every_cited_version_lists_its_builds() {
    let versions: Vec<_> = Ranged::VERSIONS
        .iter()
        .map(|version| (version.word, version.builds))
        .collect();
    assert_eq!(
        versions,
        [
            (2, range(Some("01000000"), Some("01999999"))),
            (2, range(Some("02000000"), None)),
            (3, SEASON2),
        ]
    );
}

#[rstest]
#[case::pc(Layout::Pc, "pc (no build number)")]
#[case::ps4(Layout::Ps4, "ps4 (no build number)")]
fn a_layout_reads_as_a_build_without_a_number(#[case] layout: Layout, #[case] shown: &str) {
    let ctx = ReadContext::from(layout);
    assert_eq!(ctx.layout(), layout);
    assert_eq!(ctx.build.to_string(), shown);
}
