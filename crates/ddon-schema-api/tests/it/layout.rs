//! A layout's name, and text that keeps its bytes.

use ddon_schema_api::{Layout, Text, UnknownLayout};
use rstest::rstest;

#[rstest]
#[case::pc("pc", Ok(Layout::Pc))]
#[case::ps4("ps4", Ok(Layout::Ps4))]
#[case::empty("", Err(UnknownLayout(String::new())))]
#[case::other_case("PC", Err(UnknownLayout("PC".to_owned())))]
#[case::unknown("xbox", Err(UnknownLayout("xbox".to_owned())))]
fn a_name_parses_to_its_layout(
    #[case] text: &str,
    #[case] expected: Result<Layout, UnknownLayout>,
) {
    assert_eq!(text.parse::<Layout>(), expected);
}

#[rstest]
#[case::pc(Layout::Pc)]
#[case::ps4(Layout::Ps4)]
fn every_layout_parses_back_from_its_name(#[case] layout: Layout) {
    assert_eq!(layout.to_string().parse::<Layout>(), Ok(layout));
}

#[rstest]
#[case::empty(b"", Text::Utf8(String::new()))]
#[case::ascii(b"mSeqNo", Text::Utf8("mSeqNo".to_owned()))]
#[case::code_page_932(&[0x94, 0xad], Text::Bytes(vec![0x94, 0xad]))]
fn text_keeps_its_bytes(#[case] bytes: &[u8], #[case] expected: Text) {
    let text = Text::from(bytes);
    assert_eq!(text, expected);
    assert_eq!(text.as_bytes(), bytes);
    let json = serde_json::to_string(&text).expect("text serializes");
    assert_eq!(serde_json::from_str::<Text>(&json).expect("and back"), text);
}
