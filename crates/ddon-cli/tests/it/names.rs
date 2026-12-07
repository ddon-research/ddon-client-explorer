//! `names export` over a fake client folder whose archives hold a stage list and the stage
//! names' message file: the stage's row written with its name, `--check` passing on the names
//! it wrote and failing on a changed name, and `names compare` counting the cells alike.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource as _;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::List;
use ddon_client::{Layout, Text, dti};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use rstest::rstest;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// An archive of one entry, `path` of class `class`.
fn archive(path: &str, class: &str, data: &[u8]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    let name = EntryName {
        path,
        type_id: dti::type_id_of_class(class).expect("a class the DTI table holds"),
        quality: 2,
    };
    archive
        .entries
        .push(Entry::new(name, data).expect("the entry compresses"));
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
        .write(&Cipher::pc().expect("the PC key suits Blowfish"))
        .expect("the archive writes")
}

/// A fake client of build 02030004 whose `base.arc` holds a stage list of stage 200, named by
/// message 1 of the stage names in `ui/gui_cmn.arc`; its native folder.
fn client(root: &Path) -> PathBuf {
    let rom = root.join("nativePC/rom");
    std::fs::create_dir_all(rom.join("ui")).expect("the folders are made");
    std::fs::create_dir_all(root.join("dlinfo")).expect("the folder is made");
    std::fs::write(root.join("dlinfo/versionlist"), "02030004\n").expect("the versionlist writes");
    let stages = StageList::V34(Stages {
        stages: List(vec![Info {
            stage_no: 200,
            stage_type: 4,
            message_id: 1,
            ..Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("the stage list writes");
    let names = GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("stage_list"),
        hash_table: None,
        indices: vec![Index {
            index: 1,
            same_hash_different_name: None,
            hash_a: None,
            hash_b: None,
            name: Text::from("STAGE_NAME_2"),
            link: None,
        }],
        messages: vec![
            Text::from("Lestania"),
            Text::from("The White Dragon Temple"),
        ],
    })
    .write(Layout::Pc)
    .expect("the stage names write");
    let base = archive("scr\\stage_list", "rStageList", &stages);
    std::fs::write(rom.join("base.arc"), base).expect("the archive is written");
    let ui = archive("ui\\00_message\\common\\stage_list", "rGUIMessage", &names);
    std::fs::write(rom.join("ui/gui_cmn.arc"), ui).expect("the archive is written");
    root.join("nativePC")
}

/// A run of the command line and its output lines.
struct Ran {
    result: Result<(), Failure>,
    lines: Vec<String>,
}

fn ran(args: &[&str]) -> Ran {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(None, Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let args: Vec<String> = std::iter::once("ddon-client-explorer")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    let mut output = Vec::new();
    let result = run(args, &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(str::to_owned)
        .collect();
    Ran { result, lines }
}

/// `names export` of a fake client into a folder beside it: the folders and the names' file.
fn exported() -> (TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let native = client(root.path());
    let out = root.path().join("names");
    let export = ran(&[
        "names",
        "export",
        &native.display().to_string(),
        "--out",
        &out.display().to_string(),
    ]);
    assert!(export.result.is_ok(), "{:?}", export.lines);
    assert!(export.lines.contains(&"space\tstages\t1 rows".to_owned()));
    (root, native, out.join("names.tsv"))
}

const STAGE: &str = "stages\t200\tSTAGE_NAME_2\tui/gui_cmn/ui/00_message/common/stage_list.gmd\tThe White Dragon Temple\t\t\t4\t\t\t\t\t\t\t\t\t";

#[test]
fn the_export_writes_the_stage_s_row_with_its_name() {
    let (_root, _native, names) = exported();
    let text = std::fs::read_to_string(names).expect("the names are written");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("space\tid\tkey\tfile\ten\t"));
    assert_eq!(lines[1], STAGE);
}

#[rstest]
#[case::unchanged(None, &[], 0)]
#[case::a_changed_name(
    Some("The Audience Chamber"),
    &["differs\tstages\t200\ten: \"The White Dragon Temple\" became \"The Audience Chamber\""],
    1
)]
fn the_check_compares_the_names_by_value(
    #[case] name: Option<&str>,
    #[case] differs: &[&str],
    #[case] count: usize,
) {
    let (_root, native, names) = exported();
    if let Some(name) = name {
        let text = std::fs::read_to_string(&names).expect("the names are written");
        std::fs::write(&names, text.replace("The White Dragon Temple", name))
            .expect("the names are rewritten");
    }
    let out = names.parent().expect("a folder").display().to_string();
    let check = ran(&[
        "names",
        "export",
        &native.display().to_string(),
        "--out",
        &out,
        "--check",
    ]);
    let found: Vec<&str> = check
        .lines
        .iter()
        .map(String::as_str)
        .filter(|line| line.starts_with("differs\t"))
        .collect();
    assert_eq!(found, differs);
    assert!(check.lines.contains(&format!("check\t{count} differences")));
    match count {
        0 => assert!(check.result.is_ok()),
        _ => assert!(matches!(check.result, Err(Failure::Findings(n)) if n == count)),
    }
}

#[test]
fn the_comparison_counts_the_cells_alike_per_column() {
    let (root, _native, names) = exported();
    let changed = root.path().join("changed.tsv");
    let text = std::fs::read_to_string(&names).expect("the names are written");
    std::fs::write(&changed, text.replace("\t4\t", "\tDUNGEON\t")).expect("written");
    let compared = ran(&[
        "names",
        "compare",
        &changed.display().to_string(),
        &names.display().to_string(),
    ]);
    assert!(compared.result.is_ok());
    for line in [
        "space\tstages\texpected 1\tfound 1\tshared 1\talike 0",
        "column\tstages\ten\talike 1 of 1",
        "column\tstages\ttype\talike 0 of 1\tfirst\tstages\t200\ttype: \"DUNGEON\" became \"4\"",
    ] {
        assert!(
            compared.lines.contains(&line.to_owned()),
            "{line}: {:?}",
            compared.lines
        );
    }
}

#[rstest]
#[case::a_check_with_no_names_written(&["names", "export", "{native}", "--out", "{root}/none", "--check"], "names.tsv")]
#[case::a_folder_that_is_no_client(&["names", "export", "{root}/none", "--out", "{root}/out"], "no client folder")]
#[case::a_comparison_with_no_names(&["names", "compare", "{root}/none.tsv", "{root}/none.tsv"], "none.tsv")]
fn a_run_without_its_files_is_refused(#[case] args: &[&str], #[case] reason: &str) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let native = client(root.path()).display().to_string();
    let at = root.path().display().to_string();
    let args: Vec<String> = args
        .iter()
        .map(|arg| arg.replace("{native}", &native).replace("{root}", &at))
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let refused = ran(&args);
    assert!(
        matches!(&refused.result, Err(Failure::Refused(why)) if why.contains(reason)),
        "{:?}",
        refused.result
    );
}
