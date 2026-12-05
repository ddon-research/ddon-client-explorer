//! `cargo xtask docs-check` through its entry, over a fake docs folder and data repository:
//! the report in each form, the XFS classes left out, and the failures.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_fs::verify::Files;
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};
use xtask::docs_check::{DocsCheckArgs, run};

/// The client docs: rMsgSet's page.
const DOCS: &str = "D:/docs";
/// rMsgSet's page: `cMsgGroup`'s members in memory's order, not the file's, and no
/// `cMsgData`.
const MSG_SET_PAGE: &str = r"# rMsgSet

| | |
| --- | --- |
| Header | `src/rMsgSet.h` |

#### `rMsgSet::cMsgGroup`

| Offset | Field | Type |
| --- | --- | --- |
| 0x8 | `mGroupSerial` | `u32` |
| 0xc | `mGroupType` | `u32` |
| 0x10 | `mNpcId` | `u32` |
| 0x14 | `mGroupNameSerial` | `u32` |
| 0x18 | `mNameDispOff` | `bool` |
";
const MSG_SET_HEADER: &str = r"class rMsgSet : public cResource
{
    class cMsgData : public MtObject
    {
    };
};
";

const FILES: Files = Files {
    walk: fake_walk,
    read: fake_read,
};

/// The fake docs folder: rMsgSet's page and a file that is not a page.
fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    match root.to_str() {
        Some(DOCS) => Ok(["reference/rMsgSet.md", "notes.txt"]
            .iter()
            .map(|file| root.join(file))
            .collect()),
        _ => Err(io::Error::new(io::ErrorKind::NotFound, "no such folder")),
    }
}

fn fake_read(path: &Path) -> io::Result<Vec<u8>> {
    match path.file_name().and_then(|name| name.to_str()) {
        Some("rMsgSet.md") => Ok(MSG_SET_PAGE.as_bytes().to_vec()),
        Some("rMsgSet.h") => Ok(MSG_SET_HEADER.as_bytes().to_vec()),
        _ => Err(io::Error::other("unreadable")),
    }
}

fn args(classes: &[&str], docs: &str, sources: Option<&str>, json: bool) -> DocsCheckArgs {
    DocsCheckArgs {
        classes: classes.iter().map(|class| (*class).to_owned()).collect(),
        docs: PathBuf::from(docs),
        sources: sources.map(PathBuf::from),
        json,
    }
}

fn outcome(args: &DocsCheckArgs) -> (Result<(), String>, String) {
    let mut out = Vec::new();
    let result = run(args, &FILES, &mut out).map_err(|error| error.to_string());
    (result, String::from_utf8(out).expect("UTF-8"))
}

#[rstest]
#[case::the_order(
    "| order | `cMsgGroup` | mGroupSerial, mNpcId, mGroupNameSerial, mGroupType, mNameDispOff | mGroupSerial, mGroupType, mNpcId, mGroupNameSerial, mNameDispOff | schema |"
)]
#[case::a_record_no_page_lists(
    "| record missing | `cMsgData` | members mMsgSerial, mGmdIndex, mMsgType, mJumpGroupSerial, mDispType, mDispTime, mSetMotion, mVoiceReqNo, mTalkFaceType | no member list | schema |"
)]
#[case::the_count("| Classes compared | 1 |")]
fn docs_check_reports_each_disagreement(#[case] line: &str) {
    let (result, out) = outcome(&args(&["rMsgSet"], DOCS, Some("D:/data"), false));
    assert_eq!(
        result,
        Err("2 findings, listed in the output".to_owned()),
        "{out}"
    );
    assert!(out.lines().any(|found| found == line), "{out}");
}

#[test]
fn docs_check_writes_json_and_leaves_out_xfs_classes() {
    let (result, out) = outcome(&args(&["rMsgSet", "rAIFSM"], DOCS, None, true));
    assert_eq!(result, Err("2 findings, listed in the output".to_owned()));
    let report: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!(report["classes"], 1);
    assert_eq!(report["xfs"], 1);
    assert_eq!(report["findings"][0]["side"], "unresolved");
}

#[rstest]
#[case::a_folder_it_cannot_list(&[][..], "D:/none", "reading the input failed: no such folder")]
#[case::a_class_the_schema_does_not_read(
    &["rNone"][..],
    DOCS,
    "no class `rNone` is one the schema reads"
)]
fn docs_check_fails_naming_what_it_cannot_read(
    #[case] classes: &[&str],
    #[case] docs: &str,
    #[case] reason: &str,
) {
    let (result, out) = outcome(&args(classes, docs, None, false));
    assert_eq!(result, Err(reason.to_owned()));
    assert_eq!(out, "");
}
