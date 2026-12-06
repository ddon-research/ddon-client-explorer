//! `stage deps` over a fake client folder: a stage list and its names, a stage archive whose
//! stage info names a scheduler of two scenery models (one absent), a layout archive beside it
//! whose layout places an object with a model, an object with none, an object with no record
//! and a non-player character, and the object parameter table. The tree is checked node for
//! node, and its exit with `--strict` and `--strict-applied`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::collision as collision_fixture;
use ddon_client_test::fixture::model as model_fixture;
#[expect(dead_code, reason = "the deps rows read no place of a record")]
mod stage_client;

use ddon_cli::{Context, Failure, run};
use ddon_client::dti::ResPathId;
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Node};
use rstest::rstest;
use stage_client::{Collision, MODEL, OBJECT_MODEL, SCENERY, STAGE, client};
use std::path::Path;

/// `stage deps` of the fake stage with `flags`: its result and output lines.
fn deps(flags: &[&str]) -> (Result<(), Failure>, Vec<String>) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path(), Collision::None);
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut args = vec![
        "ddon-client-explorer".to_owned(),
        "stage".to_owned(),
        "deps".to_owned(),
        STAGE.to_string(),
    ];
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    let mut output = Vec::new();
    let result = run(args, &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(|line| line.replace(&root.path().display().to_string(), "<root>"))
        .collect();
    (result, lines)
}

/// Each node of the tree `--json` prints: its path of edges, its key and its status.
fn nodes(lines: &[String]) -> Vec<String> {
    let json = lines
        .iter()
        .skip(1)
        .take_while(|line| !line.starts_with("missing\t") && !line.starts_with("not-applied\t"))
        .take_while(|line| !line.starts_with("completeness\t"))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let tree: Node = serde_json::from_str(&json).expect("the tree reads");
    tree.walk()
        .iter()
        .map(|placed| {
            format!(
                "{}\t{}\t{:?}",
                placed.path,
                placed.node.key,
                placed.node.status()
            )
        })
        .collect()
}

#[test]
fn the_tree_holds_each_class_of_stage_dependency() {
    let (result, lines) = deps(&["--json"]);
    assert!(result.is_ok(), "{result:?}: {lines:?}");
    assert_eq!(
        lines.first().map(String::as_str),
        Some("stage\t7\tThe Test Stage\tscr\\st0007\\etc\\st0007.sti")
    );
    let layout = "layout stage/st0007/lot/st0007_00.arc";
    let table = "obj\\om\\pmparam.omp";
    let lot = "scr\\st0007\\etc\\st0007_s00.lot";
    let expected = [
        "\tscr\\st0007\\etc\\st0007.sti\tResolved".to_owned(),
        "scheduler model\tscr\\sdl\\m00.sdl\tResolved".to_owned(),
        format!("scheduler model/unit md01 mpModel\t{SCENERY}.mod\tResolved"),
        format!("scheduler model/unit md01 mpModel/material\t{SCENERY}.mrl\tAbsent"),
        "scheduler model/unit md01 mpModel/effect\tusershader/DDOShaderPackage.mfx\tResolved"
            .to_owned(),
        "scheduler model/unit md02 mpModel\tscr\\md02.mod\tAbsent".to_owned(),
        format!("{layout}\t{lot}\tResolved"),
        format!("{layout}/object 1\t{table} #1\tResolved"),
        format!(
            "{layout}/object 1/model\trModel 0x{:016x}\tResolved",
            ResPathId::of(MODEL, OBJECT_MODEL.as_bytes()).0
        ),
        format!("{layout}/object 1/model/material\t{OBJECT_MODEL}.mrl\tAbsent"),
        format!("{layout}/object 1/model/effect\tusershader/DDOShaderPackage.mfx\tResolved"),
        format!("{layout}/object 2\t{table} #2\tResolved"),
        format!("{layout}/object 3\t{table} #3\tAbsent"),
        format!("{layout}/npc 13\t{lot} #13\tNotApplied"),
    ];
    assert_eq!(nodes(&lines), expected, "{lines:#?}");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("completeness\t9 resolved, 4 missing (0 run-time only), 1 not applied")
    );
}

#[rstest]
#[case::lenient(&[], None)]
#[case::strict(&["--strict"], Some(4))]
#[case::strict_applied(&["--strict-applied"], Some(5))]
fn strict_counts_the_missing_and_strict_applied_the_not_applied(
    #[case] flags: &[&str],
    #[case] expected: Option<usize>,
) {
    let findings = match deps(flags).0 {
        Ok(()) => Ok(None),
        Err(Failure::Findings(count)) => Ok(Some(count)),
        Err(other) => Err(other.to_string()),
    };
    assert_eq!(findings, Ok(expected));
}

#[rstest]
#[case::not_in_the_list("8", "no stage 8 in the stage list")]
fn a_stage_the_list_does_not_hold_is_refused(#[case] number: &str, #[case] why: &str) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path(), Collision::None);
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let args = ["ddon-client-explorer", "stage", "deps", number].map(str::to_owned);
    let result = run(args.to_vec(), &context, &mut Vec::new());
    assert!(
        matches!(&result, Err(Failure::Refused(message)) if message == why),
        "{result:?}"
    );
}
