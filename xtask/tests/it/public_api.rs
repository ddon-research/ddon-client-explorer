//! `cargo xtask public-api --check`: a crate's public API against its snapshot. An item gone
//! fails; an item added is listed and passes.

use rstest::rstest;
use xtask::public_api::{compare, report};

#[rstest]
#[case::the_same("pub fn a\npub fn b\n", "pub fn a\npub fn b\n", &[], &[])]
#[case::empty_both("", "", &[], &[])]
#[case::an_item_added("pub fn a\n", "pub fn a\npub fn b\n", &[], &["pub fn b"])]
#[case::an_item_gone("pub fn a\npub fn b\n", "pub fn a\n", &["pub fn b"], &[])]
#[case::an_item_changed(
    "pub fn a(u32)\n",
    "pub fn a(u64)\n",
    &["pub fn a(u32)"],
    &["pub fn a(u64)"]
)]
#[case::every_item_gone("pub fn a\n", "", &["pub fn a"], &[])]
#[case::line_endings_and_order("pub fn b\r\npub fn a\r\n", "pub fn a\npub fn b", &[], &[])]
fn a_listing_against_its_snapshot(
    #[case] snapshot: &str,
    #[case] current: &str,
    #[case] gone: &[&str],
    #[case] added: &[&str],
) {
    let comparison = compare(snapshot, current);
    assert_eq!(comparison.gone, gone);
    assert_eq!(comparison.added, added);
    assert_eq!(comparison.passes(), gone.is_empty());
}

#[rstest]
#[case::clean("pub fn a\n", "pub fn a\n", &[])]
#[case::gone_and_added(
    "pub fn a\n",
    "pub fn b\npub fn c\n",
    &[
        "public-api: ddon-client: gone: pub fn a",
        "public-api: ddon-client: 2 item(s) added; `cargo xtask public-api` writes them into \
         xtask/public-api/ddon-client.txt",
    ]
)]
fn the_report_names_each_item_gone_and_counts_those_added(
    #[case] snapshot: &str,
    #[case] current: &str,
    #[case] lines: &[&str],
) {
    assert_eq!(report("ddon-client", &compare(snapshot, current)), lines);
}
