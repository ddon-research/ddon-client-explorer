//! `shader source`: an effect file's functions written as HLSL into one file, with the counts;
//! a file that is not an effect file, or is absent, refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::Shader;
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::fixture::model::{effect, extra};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

/// What the input file holds.
enum Input {
    /// An effect file with no functions.
    Effect,
    /// Bytes that are no effect file.
    Garbage,
    /// No file.
    Absent,
}

#[rstest]
#[case::effect_without_functions(
    Input::Effect,
    Some("0 functions: 0 written (0 naming what the tree does not resolve), 0 refused\n")
)]
#[case::not_an_effect_file(Input::Garbage, None)]
#[case::absent(Input::Absent, None)]
fn an_effect_files_functions_are_written_or_the_file_refused(
    #[case] input: Input,
    #[case] printed: Option<&str>,
    #[values("tree", "d3d9")] dialect: &str,
) {
    let folder = TempDir::new().expect("a temporary folder");
    let path = folder.path().join("effect.mfx");
    match input {
        Input::Effect => {
            // The fixture's texture object holds a constant buffer's body: written as one.
            let mut effect = effect(&extra(vec![], &[]));
            if let Some(Some(object)) = effect.objects.get_mut(2) {
                object.kind = ddon_client::shader::CBUFFER;
            }
            let bytes = Shader::V33(effect)
                .write(Layout::Pc)
                .expect("the effect file writes");
            std::fs::write(&path, bytes).expect("a file");
        }
        Input::Garbage => std::fs::write(&path, b"not an effect").expect("a file"),
        Input::Absent => {}
    }
    let out = folder.path().join("functions.hlsl");
    let (result, output) = run_args(&[
        "shader",
        "source",
        path.to_str().expect("UTF-8"),
        "--out",
        out.to_str().expect("UTF-8"),
        "--dialect",
        dialect,
    ]);
    if let Some(printed) = printed {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(output, printed);
        assert_eq!(std::fs::read_to_string(&out).expect("written"), "");
    } else {
        assert!(result.is_err(), "{output}");
        assert!(!out.exists());
    }
}

/// `shader programs`: an effect file with no technique writes no program and an empty list;
/// a file that is not an effect file, or is absent, is refused.
#[rstest]
#[case::effect_without_techniques(
    Input::Effect,
    Some("0 pass stages: 0 programs written, 0 refused\n")
)]
#[case::not_an_effect_file(Input::Garbage, None)]
#[case::absent(Input::Absent, None)]
fn an_effect_files_programs_are_written_or_the_file_refused(
    #[case] input: Input,
    #[case] printed: Option<&str>,
) {
    let folder = TempDir::new().expect("a temporary folder");
    let path = folder.path().join("effect.mfx");
    match input {
        Input::Effect => {
            // The fixture's texture object holds a constant buffer's body: written as one.
            let mut effect = effect(&extra(vec![], &[]));
            if let Some(Some(object)) = effect.objects.get_mut(2) {
                object.kind = ddon_client::shader::CBUFFER;
            }
            let bytes = Shader::V33(effect)
                .write(Layout::Pc)
                .expect("the effect file writes");
            std::fs::write(&path, bytes).expect("a file");
        }
        Input::Garbage => std::fs::write(&path, b"not an effect").expect("a file"),
        Input::Absent => {}
    }
    let out = folder.path().join("programs");
    let (result, output) = run_args(&[
        "shader",
        "programs",
        path.to_str().expect("UTF-8"),
        "--out",
        out.to_str().expect("UTF-8"),
    ]);
    if let Some(printed) = printed {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(output, printed);
        let listing = std::fs::read_to_string(out.join("programs.tsv")).expect("written");
        assert_eq!(listing, "");
    } else {
        assert!(result.is_err(), "{output}");
        assert!(!out.exists());
    }
}
