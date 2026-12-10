//! `cargo xtask enums`: the enum table from the headers, each enum by its qualified name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use rstest::rstest;
use xtask::enums::{Enumerators, render, render_with_docs, scan, scan_docs};

const STAMINA: &str = "\
#pragma once
namespace nStamina {
    enum VALUE_TYPE
    {
        TYPE_REAL = 0,
        TYPE_RATE = 1,
    };
}  // namespace nStamina
";

const GROUP: &str = "\
class cGroupParam;
namespace sce { namespace Gnm { class Texture; } }
class cGroupParam : public MtObject
{
    friend class cLayoutSetEnemy;
public:
    enum KILL_AREA_TYPE
    {
        KILL_AREA_ALL = 0, // every area
        KILL_AREA_SHAPE = 1,
    };
    enum
    {
        INVALID_NONE = 0,
    };
    void set(KILL_AREA_TYPE type) { mKillAreaType = type; }
    enum LATER : int32_t
    {
        LATER_LOW = -1,
        LATER_HIGH = 0x10,
        LATER_TOP = 0xffffffffu,
    };
};
enum KILL_AREA_TYPE
{
    OUTER = 7,
};
";

fn found(header: &str, wanted: &[&str]) -> Vec<(String, Enumerators)> {
    scan(header, wanted).expect("the header scans")
}

fn enumerators(pairs: &[(i64, &str)]) -> Enumerators {
    pairs
        .iter()
        .map(|(value, name)| (*value, (*name).to_owned()))
        .collect()
}

#[rstest]
#[case::in_a_namespace(
    STAMINA,
    "nStamina::VALUE_TYPE",
    &[(0, "TYPE_REAL"), (1, "TYPE_RATE")]
)]
#[case::in_a_class_after_forward_declarations_and_a_friend(
    GROUP,
    "cGroupParam::KILL_AREA_TYPE",
    &[(0, "KILL_AREA_ALL"), (1, "KILL_AREA_SHAPE")]
)]
#[case::with_a_base_type_and_signed_and_hexadecimal_values(
    GROUP,
    "cGroupParam::LATER",
    &[(-1, "LATER_LOW"), (16, "LATER_HIGH"), (4_294_967_295, "LATER_TOP")]
)]
#[case::at_file_scope_after_the_class_closes(GROUP, "KILL_AREA_TYPE", &[(7, "OUTER")])]
fn each_wanted_enum_is_found_by_its_qualified_name(
    #[case] header: &str,
    #[case] name: &str,
    #[case] expected: &[(i64, &str)],
) {
    assert_eq!(
        found(header, &[name]),
        vec![(name.to_owned(), enumerators(expected))]
    );
}

#[rstest]
#[case::an_enum_not_wanted(STAMINA, "nStamina::OTHER")]
#[case::a_name_in_another_scope(STAMINA, "VALUE_TYPE")]
fn an_enum_not_wanted_is_not_found(#[case] header: &str, #[case] name: &str) {
    assert_eq!(found(header, &[name]), vec![]);
}

#[rstest]
#[case::an_enumerator_without_its_value(
    vec!["namespace n { enum E { A, B = 1, }; }"],
    "n::E",
    "an enumerator without its value"
)]
#[case::a_value_that_is_no_number(
    vec!["namespace n { enum E { A = B + 1, }; }"],
    "n::E",
    "is not a number"
)]
#[case::in_no_header(vec![STAMINA], "nStamina::UPDATE_TYPE", "is in no header")]
#[case::declared_twice_differently(
    vec![STAMINA, "namespace nStamina { enum VALUE_TYPE { TYPE_REAL = 2, }; }"],
    "nStamina::VALUE_TYPE",
    "declared twice"
)]
fn a_table_that_cannot_be_written_fails_naming_why(
    #[case] headers: Vec<&str>,
    #[case] name: &str,
    #[case] reason: &str,
) {
    let error = render(headers.into_iter(), &[name]).expect_err("the table is refused");
    assert!(format!("{error:#}").contains(reason), "{error:#}");
}

#[test]
fn the_table_lists_each_enum_in_the_order_asked() {
    let text = render(
        [STAMINA, STAMINA, GROUP].into_iter(),
        &["nStamina::VALUE_TYPE", "cGroupParam::KILL_AREA_TYPE"],
    )
    .expect("the table renders");
    assert!(text.contains("pub(crate) const ENUMS: [(&str, &[(i64, &str)]); 2] = ["));
    let stamina = text.find("\"nStamina::VALUE_TYPE\"").expect("listed");
    let group = text
        .find("\"cGroupParam::KILL_AREA_TYPE\"")
        .expect("listed");
    assert!(stamina < group);
    assert!(text.contains("(1, \"KILL_AREA_SHAPE\"),"));
    assert!(text.ends_with("];\n"));
}

const DOCS_ENUMS: &str = "\
# Pawn enums

### `cScenarioArg_BootFSM::(unnamed)`

| Enumerator | Value | Rendered bodies naming it |
| --- | --- | --- |
| `SKIP_ME` | 0 | 0 |

### `AIPAWN_ACT_GROUP`

| Enumerator | Value | Rendered bodies naming it | For example |
| --- | --- | --- | --- |
| `AIPAWN_ACT_GROUP_NONE` | 0 | 0 |  |
| `AIPAWN_ACT_GROUP_ATK_PHYS` | 1 | 0 |  |

### `LIST_TYPE` (cMenuFriendList, [`DD_ONLINE/prog/cMenuBase.h`](/recompilation/src/DD_ONLINE/prog/cMenuBase.h))

| Enumerator | Value | Rendered bodies naming it |
| --- | --- | --- |
| `LIST_TYPE_APPLYING` | 0 | 0 |
| `LIST_TYPE_FRIEND` | 2 | 1 |

### `VALUE_TYPE` (nStamina)

| Enumerator | Value |
| --- | --- |
| `TYPE_REAL` | 99 |
";

#[rstest]
#[case::top_level_markdown_table(
    DOCS_ENUMS,
    "AIPAWN_ACT_GROUP",
    &[(0, "AIPAWN_ACT_GROUP_NONE"), (1, "AIPAWN_ACT_GROUP_ATK_PHYS")]
)]
#[case::parenthesized_scope_with_header_link(
    DOCS_ENUMS,
    "cMenuFriendList::LIST_TYPE",
    &[(0, "LIST_TYPE_APPLYING"), (2, "LIST_TYPE_FRIEND")]
)]
fn docs_fallback_scans_markdown_enum_tables(
    #[case] markdown: &str,
    #[case] name: &str,
    #[case] expected: &[(i64, &str)],
) {
    assert_eq!(
        scan_docs(markdown, &[name]).expect("the docs table scans"),
        vec![(name.to_owned(), enumerators(expected))]
    );
}

#[test]
fn headers_remain_authoritative_when_both_headers_and_docs_define_an_enum() {
    let text = render_with_docs(
        [STAMINA].into_iter(),
        [DOCS_ENUMS].into_iter(),
        &["nStamina::VALUE_TYPE", "AIPAWN_ACT_GROUP"],
    )
    .expect("renders from headers and docs fallback");
    assert!(text.contains("(0, \"TYPE_REAL\")"));
    assert!(!text.contains("(99, \"TYPE_REAL\")"));
    assert!(text.contains("(1, \"AIPAWN_ACT_GROUP_ATK_PHYS\")"));
}

#[test]
fn docs_fallback_fails_when_an_enum_is_declared_twice_differently_in_docs() {
    let other_docs = "\
### `AIPAWN_ACT_GROUP`

| Enumerator | Value |
| --- | --- |
| `AIPAWN_ACT_GROUP_NONE` | 42 |
";
    let error = render_with_docs(
        std::iter::empty(),
        [DOCS_ENUMS, other_docs].into_iter(),
        &["AIPAWN_ACT_GROUP"],
    )
    .expect_err("conflicting docs declarations are refused");
    assert!(format!("{error:#}").contains("declared twice"), "{error:#}");
}
