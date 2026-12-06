//! `event list` over fake client folders whose register the schema writes: each event's line
//! with its type, flags and archive, a later record of a pair warned, the archives no record
//! names, the totals, and each refusal.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::core::{Resource, Rest};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

/// The fake folders, each `D:/<case>/rom`: their register's records and their files under
/// `rom/event`.
const MANY: &str = "D:/many/rom";
const EMPTY: &str = "D:/empty/rom";
const ONE: &str = "D:/one/rom";
const FUTURE: &str = "D:/future/rom";
const MISSING: &str = "D:/missing/rom";
const UNLISTED: &str = "D:/unlisted/rom";

/// Each folder's records.
fn records(case: &str) -> Option<Vec<CEventParam>> {
    Some(match case {
        "many" => vec![
            record(0, 100, 10, 1),
            record(1, 100, 15, 0x7e),
            record(2, 201, 5, 0x80),
            record(7, 201, 10, 0),
            record(2, 100, 10, 0),
        ],
        "one" | "unlisted" => vec![record(2, 100, 10, 0)],
        "empty" => vec![],
        _ => return None,
    })
}

/// The files under each folder's `rom/event`, `None` for a folder with none.
fn event_files(case: &str) -> Option<&'static [&'static str]> {
    Some(match case {
        "many" => &[
            "st0100/st0100ev010.arc",
            "st0201/st0201ev005.arc",
            "st0201/st0201ev005/rom/wp/wp301019.arc",
            "st0201/st0201ev010.arc",
            "st0570/st0570ev000.arc",
            "readme.txt",
        ],
        "one" => &["st0100/st0100ev010.arc"],
        "empty" => &[],
        _ => return None,
    })
}

/// The case a fake path is under: its folder below `D:/`.
fn case_of(path: &Path) -> String {
    let under = path.strip_prefix("D:/").expect("a fake path is under D:/");
    let first = under.components().next().expect("a case folder");
    first.as_os_str().to_string_lossy().into_owned()
}

/// A record of `mType`, `mStage`, `mEvNo` and `mFlag`.
fn record(type_: u16, stage: u16, ev_no: u16, flag: u16) -> CEventParam {
    let fname = format!("event\\st{stage:04}\\ev{ev_no:03}\\fsm\\st{stage:04}ev{ev_no:03}");
    CEventParam {
        type_,
        stage,
        ev_no,
        flag,
        fname: Text::from(fname.as_str()),
        quest_id: 0,
        light_ctrl: 0,
        start_fade_type: 0,
        end_fade_type: 0,
        sub_mixer_before: -1,
        sub_mixer_after: -1,
        om_aqc_scale: F32(1.0),
        om_list: List(Vec::new()),
    }
}

fn fake_read(path: &Path) -> io::Result<Vec<u8>> {
    let case = case_of(path);
    if !path.ends_with("base/event/event_list.evp") {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no such file"));
    }
    let param = match (case.as_str(), records(&case)) {
        (_, Some(records)) => EventParam::V18(Tbl2Body { head: (), records }),
        ("future", None) => EventParam::Unknown {
            version: 19,
            bytes: Rest(vec![0; 4]),
        },
        _ => return Err(io::Error::new(io::ErrorKind::NotFound, "no such file")),
    };
    param.write(Layout::Pc).map_err(io::Error::other)
}

fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    let files = event_files(&case_of(root))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such folder"))?;
    Ok(files.iter().map(|file| root.join(file)).collect())
}

fn context(client_from_env: ClientFolder) -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env,
        is_dir: |path| path.ends_with("rom"),
        files: Files {
            walk: fake_walk,
            read: fake_read,
        },
    }
}

fn unset() -> ClientFolder {
    ClientFolder::Unavailable(Unavailable::NotNamed)
}

fn outcome(args: &[&str], context: &Context) -> (Result<(), Failure>, String) {
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, context, &mut out);
    (result, String::from_utf8(out).expect("the output is UTF-8"))
}

fn listed(rom: &str) -> String {
    let (result, out) = outcome(&["event", "list", "--rom", rom], &context(unset()));
    assert!(result.is_ok(), "{result:?}: {out}");
    out
}

#[rstest]
#[case::the_header("id\tname\ttype\tflags\tfname\tarchive")]
#[case::a_cutin_with_its_archive(
    "0\tst0100ev010\tTYPE_CUTIN\tFLAG_LIGHT1\tevent\\st0100\\ev010\\fsm\\st0100ev010\tarchive"
)]
#[case::a_movie_without_its_archive(
    "1\tst0100ev015\tTYPE_MOVIE\tFLAG_DUMMY|FLAG_NO_FSM_SDL|FLAG_NO_PARTY|FLAG_CHG_SUB_MIXER|\
     FLAG_ON_STG_BGM|FLAG_ON_BTL_BGM\tevent\\st0100\\ev015\\fsm\\st0100ev015\tno archive"
)]
#[case::an_fsm_with_an_unknown_bit(
    "2\tst0201ev005\tTYPE_FSM\t0x80\tevent\\st0201\\ev005\\fsm\\st0201ev005\tarchive"
)]
#[case::an_unknown_type("3\tst0201ev010\t7\t-\tevent\\st0201\\ev010\\fsm\\st0201ev010\tarchive")]
#[case::a_repeated_pair_listed(
    "4\tst0100ev010\tTYPE_FSM\t-\tevent\\st0100\\ev010\\fsm\\st0100ev010\tarchive"
)]
#[case::a_repeated_pair_warned(
    "warning\t4\tthe game's lookup finds id 0 for the same stage and number"
)]
#[case::an_archive_with_no_record("no record\tst0570ev000\tevent/st0570/st0570ev000.arc")]
#[case::the_events("total\tevents\t5")]
#[case::the_cutins("total\tTYPE_CUTIN\t1")]
#[case::the_movies("total\tTYPE_MOVIE\t1")]
#[case::the_fsms("total\tTYPE_FSM\t2")]
#[case::the_unknown_type("total\t7\t1")]
#[case::with_archives("total\tarchive\t4")]
#[case::without_archives("total\tno archive\t1")]
#[case::archives_with_no_record("total\tno record\t1")]
fn many_events_list_each_line(#[case] line: &str) {
    let out = listed(MANY);
    assert!(out.lines().any(|found| found == line), "{out}");
}

#[test]
fn only_the_event_archives_count() {
    let out = listed(MANY);
    assert!(!out.contains("wp301019"), "{out}");
    assert!(!out.contains("readme"), "{out}");
}

#[rstest]
#[case::no_record(
    EMPTY,
    "id\tname\ttype\tflags\tfname\tarchive\ntotal\tevents\t0\ntotal\tarchive\t0\n\
     total\tno archive\t0\ntotal\tno record\t0\n"
)]
#[case::one(
    ONE,
    "id\tname\ttype\tflags\tfname\tarchive\n\
     0\tst0100ev010\tTYPE_FSM\t-\tevent\\st0100\\ev010\\fsm\\st0100ev010\tarchive\n\
     total\tevents\t1\ntotal\tTYPE_FSM\t1\ntotal\tarchive\t1\ntotal\tno archive\t0\n\
     total\tno record\t0\n"
)]
fn a_small_register_lists_whole(#[case] rom: &str, #[case] expected: &str) {
    assert_eq!(listed(rom), expected);
}

#[test]
fn without_rom_the_environment_folder_is_used() {
    let from_env = ClientFolder::resolve(Some(ONE.into()), |path| path.ends_with("rom"));
    let (result, out) = outcome(&["event", "list"], &context(from_env));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(out, listed(ONE));
}

#[rstest]
#[case::a_version_with_no_layout(
    &["event", "list", "--rom", FUTURE],
    "its version has no layout here"
)]
#[case::no_client_folder(&["event", "list"], "no client folder: DDON_CLIENT_DIR is not set")]
#[case::not_a_client_folder(&["event", "list", "--rom", "D:/none"], "no client folder")]
fn a_register_it_cannot_list_is_refused(#[case] args: &[&str], #[case] why: &str) {
    let (result, out) = outcome(args, &context(unset()));
    assert!(
        matches!(&result, Err(Failure::Refused(found)) if found.contains(why)),
        "{result:?}"
    );
    assert_eq!(out, "");
}

#[rstest]
#[case::a_missing_register(MISSING)]
#[case::an_event_folder_that_does_not_list(UNLISTED)]
fn a_folder_it_cannot_read_is_an_input_failure(#[case] rom: &str) {
    let (result, out) = outcome(&["event", "list", "--rom", rom], &context(unset()));
    assert!(matches!(result, Err(Failure::Input(_))), "{result:?}");
    assert_eq!(out, "");
}
