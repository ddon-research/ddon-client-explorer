//! The command line driven through `run` with a fake client folder: what each command prints
//! and how a run fails.
#![expect(
    clippy::expect_used,
    clippy::unreachable,
    clippy::unwrap_in_result,
    reason = "test code fails by panicking"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::tbl2::{Achievement, CAchievementData, Tbl2Body};
use ddon_client::xfs::{AiFsm, Class, Xfs, XfsFile};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

const CLIENT: &str = "D:/client/rom";
const ROM: &str = "D:/rom";
/// A folder whose every file round-trips.
const GOOD: &str = "D:/good";
fn context() -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: |path| path == Path::new(CLIENT),
        files: Files {
            walk: fake_walk,
            read: fake_read,
        },
    }
}

/// The fake client folder: one file of each outcome, and files no class reads.
fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    let files: &[&str] = match root.to_str() {
        Some(ROM) => &[
            "b/good.acv",
            "a/bad.acv",
            "q.fsm",
            "unread.btb",
            "notes.txt",
            "noext",
        ],
        Some(GOOD) => &["b/good.acv", "q.fsm", "notes.txt"],
        _ => return Err(io::Error::new(io::ErrorKind::NotFound, "no such folder")),
    };
    Ok(files.iter().map(|file| root.join(file)).collect())
}

fn fake_read(path: &Path) -> io::Result<Vec<u8>> {
    let achievement = Achievement::V2(Tbl2Body {
        head: (),
        records: vec![CAchievementData {
            id: 5,
            target_num: 1,
            message_index: 0,
            category: 1,
            trophy: 4,
        }],
    });
    let xfs = AiFsm(XfsFile::V15(Xfs {
        minor_version: 3,
        max_object_id: 0,
        reserved: 0,
        objects: vec![],
        root: Class::Null { inst: false, id: 0 },
    }));
    let bytes = match path.file_name().and_then(|name| name.to_str()) {
        Some("good.acv") => achievement.write(Layout::Pc),
        Some("q.fsm") => xfs.write(Layout::Pc),
        Some("bad.acv") => Ok(vec![2, 0, 0, 0]),
        _ => return Err(io::Error::other("unreadable")),
    };
    Ok(bytes.expect("the fake file writes"))
}

#[rstest]
#[case::the_header("class\tformat\tfiles\tread\tround trip\tlevel\tcarried\tfirst failure")]
#[case::a_class_with_a_refused_file(
    "rAchievement\trTbl2\t2\t1\t1\tload-deep\t0\ta/bad.acv: rAchievement at byte 0x0 runs past the end"
)]
#[case::an_xfs_class("rAIFSM\tXFS\t1\t1\t1\tload-deep\t0\t-")]
#[case::an_unreadable_file("rBitTable\trTbl2\t1\t0\t0\t-\t0\tunread.btb: not read: unreadable")]
#[case::a_class_with_no_file("rAdjustParam\trTbl2\t0\t0\t0\t-\t0\t-")]
#[case::the_totals("total\t-\t4\t2\t2\t-\t0\t-")]
// rAchievement and rBitTable hold no byte field; rAIFSM keeps raw bytes only for a value with no
// reading, and with no entries census it stays editable by files.
#[case::the_classes_with_files_editable_by_field("classes editable 2 of 3; by files 1")]
fn verify_reports_each_class(#[case] line: &str) {
    let (_, report) = outcome(&["verify", ROM], &context());
    assert!(report.lines().any(|found| found == line), "{report}");
}

#[rstest]
#[case::every_file_round_trips(GOOD, None, "total\t-\t2\t2\t2\t-\t0\t-")]
#[case::two_files_fail(ROM, Some(2), "total\t-\t4\t2\t2\t-\t0\t-")]
fn verify_fails_when_a_file_does_not_round_trip(
    #[case] rom: &str,
    #[case] findings: Option<usize>,
    #[case] totals: &str,
) {
    let (result, report) = outcome(&["verify", rom], &context());
    let found = match result {
        Ok(()) => None,
        Err(Failure::Findings(found)) => Some(found),
        Err(other) => unreachable!("verify failed otherwise: {other}"),
    };
    assert_eq!(found, findings);
    assert!(report.lines().any(|found| found == totals), "{report}");
}

#[test]
fn verify_of_a_folder_it_cannot_list_fails() {
    let argv = [
        "ddon-client-explorer",
        "verify",
        "D:/none",
        "--layout",
        "ps4",
    ];
    let mut out = Vec::new();
    let failed = run(argv, &context(), &mut out);
    assert!(matches!(failed, Err(Failure::Input(_))), "{failed:?}");
    assert_eq!(out, Vec::<u8>::new());
}

fn outcome(args: &[&str], context: &Context) -> (Result<(), Failure>, String) {
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, context, &mut out);
    (result, String::from_utf8(out).expect("the output is UTF-8"))
}

fn output(args: &[&str], context: &Context) -> String {
    let (result, out) = outcome(args, context);
    assert!(result.is_ok(), "{args:?} failed: {result:?}");
    out
}

#[rstest]
#[case::layouts(&["layouts"], "pc\nps4\n")]
#[case::client_unset(&["client"], "unavailable: DDON_CLIENT_DIR is not set\n")]
#[case::client_dir(&["client", "--dir", CLIENT], "available D:/client/rom (native folder D:/client)\n")]
#[case::client_not_a_dir(&["client", "--dir", "D:/none"], "unavailable: D:/none is not a directory\n")]
fn a_command_prints_its_data(#[case] args: &[&str], #[case] expected: &str) {
    assert_eq!(output(args, &context()), expected);
}

#[test]
fn without_dir_the_environment_folder_is_used() {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(CLIENT.into()), |path| {
            path == Path::new(CLIENT)
        }),
        ..context()
    };
    assert_eq!(
        output(&["client"], &context),
        "available D:/client/rom (native folder D:/client)\n"
    );
}

#[rstest]
#[case::no_command(&[])]
#[case::unknown_command(&["sound"])]
#[case::texture_without_target(&["texture", "a.tex", "--out", "b"])]
#[case::export_without_target(&["export", "a.ajp", "--out", "b"])]
#[case::import_without_out(&["import", "a.ajp.json"])]
#[case::sound_without_target(&["sound", "a.xsew", "--out", "b"])]
#[case::help(&["--help"])]
#[case::fields_in_another_form(&["fields", "--format", "csv"])]
fn other_arguments_are_left_to_clap(#[case] args: &[&str]) {
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let mut out = Vec::new();
    assert!(matches!(
        run(argv, &context(), &mut out),
        Err(Failure::Usage(_))
    ));
    assert_eq!(out, Vec::<u8>::new());
}

#[rstest]
#[case::a_member_cited_to_dwarf(
    &["fields", "rMsgSet"],
    "| 6 | `cMsgGroup` | `mGroupSerial` | `u32` | 0x0 | 4 | 0x8 | DWARF |"
)]
#[case::a_field_of_the_reader(
    &["fields", "rMsgSet"],
    "| 1 | `rMsgSet` | `MAGIC` | `u32` | 0x0 | 4 |  | reader |"
)]
#[case::a_width_per_layout(
    &["fields", "rGUIMessage"],
    "| 20 | `INDEX` | `offset` | `u32` / `u64` | 0xc / 0x10 | 4 / 8 | 0x10 | DWARF |"
)]
#[case::a_field_of_one_layout_after_its_neighbour(
    &["fields", "rGUIMessage"],
    "| 19 | `INDEX` | `padding` | `-` / `u32` | - / 0xc | - / 4 | 0xc | DWARF |"
)]
#[case::every_class(&["fields"], "## rAchievement (rTbl2)")]
#[case::the_json_form(&["fields", "rMsgSet", "--format", "json"], "    \"class\": \"rMsgSet\",")]
fn fields_prints_each_class_table(#[case] args: &[&str], #[case] line: &str) {
    let out = output(args, &context());
    assert!(out.lines().any(|found| found == line), "{out}");
}

#[rstest]
#[case::no_byte_field(&["fields", "--edits", "rAchievement"], "| rAchievement | yes | | | |")]
#[case::no_byte_field_counts(&["fields", "--edits", "rAchievement"], "classes editable 1 of 1")]
#[case::a_payload_with_its_route(
    &["fields", "--edits", "rBrowserFont"],
    "| rBrowserFont | yes | `data.class.browser_font.V20140000.texels` | payload | font import |"
)]
#[case::a_payload_counts(&["fields", "--edits", "rBrowserFont"], "classes editable 1 of 1")]
#[case::an_effect_list_is_editable(&["fields", "--edits", "rEffectList"], "| rEffectList | yes | | | |")]
#[case::an_effect_list_counts(&["fields", "--edits", "rEffectList"], "classes editable 1 of 1")]
#[case::a_buffer_typed_by_record(&["fields", "--edits", "rEffect2D"], "| rEffect2D | yes | | | |")]
#[case::a_shader_typed_whole(&["fields", "--edits", "rShader2"], "| rShader2 | yes | | | |")]
#[case::a_shader_counts(&["fields", "--edits", "rShader2"], "classes editable 1 of 1")]
#[case::payloads_alone(
    &["fields", "--edits", "rShaderPackage"],
    "| rShaderPackage | yes | `data.class.shader_package.data.V36.vertex[].code` | payload | shader pack |"
)]
#[case::payloads_alone_count(
    &["fields", "--edits", "rShaderPackage"],
    "classes editable 1 of 1"
)]
#[case::by_files(
    &["fields", "--edits", "rAIFSM"],
    "| rAIFSM | by-files | `data.xfs.ai_fsm.V15.root.instance.properties[].raw.bytes` | by-files |  |"
)]
#[case::by_files_counts(&["fields", "--edits", "rAIFSM"], "classes editable 0 of 1; by files 1")]
#[case::an_xfs_class_typed_whole(&["fields", "--edits", "rStartPos"], "| rStartPos | yes | | | |")]
#[case::many(
    &["fields", "--edits", "rAchievement", "rBrowserFont", "rEffectList"],
    "classes editable 3 of 3"
)]
#[case::many_with_by_files(
    &["fields", "--edits", "rAchievement", "rBrowserFont", "rAIFSM"],
    "classes editable 2 of 3; by files 1"
)]
#[case::the_json_form(
    &["fields", "--edits", "rBrowserFont", "--format", "json"],
    "        \"route\": \"font import\""
)]
fn fields_edits_prints_each_byte_field_and_the_count(#[case] args: &[&str], #[case] line: &str) {
    let out = output(args, &context());
    assert!(out.lines().any(|found| found == line), "{out}");
}

#[test]
fn fields_edits_non_regression_guard_has_zero_opaque_and_meets_floor() {
    let out = output(&["fields", "--edits", "--format", "json"], &context());
    let (json_part, summary) = out
        .rsplit_once("\nclasses editable ")
        .expect("trailing classes editable summary line");
    let entries: Vec<serde_json::Value> =
        serde_json::from_str(json_part).expect("valid ledger json");
    let opaque_classes = entries
        .iter()
        .filter(|entry| {
            entry
                .get("fields")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|fields| {
                    fields.iter().any(|field| {
                        field.get("kind").and_then(serde_json::Value::as_str) == Some("opaque")
                    })
                })
        })
        .count();
    let editable = entries
        .iter()
        .filter(|entry| entry.get("editable").and_then(serde_json::Value::as_bool) == Some(true))
        .count();
    assert_eq!(
        opaque_classes, 0,
        "unexpected opaque classes: classes editable {summary}"
    );
    assert!(
        editable >= 276,
        "editable class count regressed: {editable} < 276 (classes editable {summary})"
    );
}

#[test]
fn fields_refuses_a_class_the_schema_does_not_read() {
    let (result, out) = outcome(&["fields", "rMsgSet", "rNone"], &context());
    assert!(
        matches!(&result, Err(Failure::UnknownClass(name)) if name == "rNone"),
        "{result:?}"
    );
    assert_eq!(out, "");
}
