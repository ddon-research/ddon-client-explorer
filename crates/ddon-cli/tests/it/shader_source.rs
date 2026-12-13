//! `shader source`: an effect file's functions written as HLSL into one file, with the counts;
//! a file that is not an effect file, or is absent, refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use super::shader_programs::{dir_filenames, write_mock_fxc};
use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::shader::{
    Attribute, CBUFFER, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Kept,
    Object, ObjectBody, Pass, Shader, Statement, TECHNIQUE, Technique, TechniquePass, Variable,
    object_id,
};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::fixture::colour::{buffer, effect_with, kept, object};
use ddon_client_test::fixture::model::{effect, extra};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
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
                object.kind = CBUFFER;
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
                object.kind = CBUFFER;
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

/// A PC technique of one pass whose vertex and pixel stages are the functions `vs` and `ps`,
/// a stage left out where its name is absent.
fn technique(name: &str, vs: Option<&str>, ps: Option<&str>) -> Object {
    let handle = |function: Option<&str>| {
        function.map_or(0, |function| {
            object_id(function.as_bytes()) << HANDLE_ID_SHIFT
        })
    };
    let mut bytes = vec![1, 0, 0, 0];
    bytes.extend_from_slice(&handle(vs).to_le_bytes());
    bytes.extend_from_slice(&handle(ps).to_le_bytes());
    bytes.resize(4 + 40, 0);
    object(
        name,
        TECHNIQUE,
        ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes,
        }),
    )
}

/// `shader programs` on an effect of two techniques: each pass stage is a row of
/// `programs.tsv`, a stage function two passes share is written once, and a function whose
/// body does not read is refused, naming its file and entry.
#[test]
fn each_pass_stage_is_listed_and_its_program_written_once_or_refused() {
    let folder = TempDir::new().expect("a temporary folder");
    let path = folder.path().join("effect.mfx");
    let mut effect = effect_with([
        object("FVertex", FUNCTION, kept()),
        object("FPixel", FUNCTION, kept()),
        technique("TBoth", Some("FVertex"), Some("FPixel")),
        technique("TVertex", Some("FVertex"), None),
        object("$Globals", CBUFFER, buffer(vec![], 0)),
    ]);
    // The fixture's texture object holds a constant buffer's body: written as one.
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = CBUFFER;
    }
    // A kept object is written only at the offset it was read at: each is placed where the
    // objects before it end: the string pool's offset (the header's word at 0x10) of the effect
    // with only those.
    for index in 0..effect.objects.len() {
        let mut before = effect.clone();
        before.objects[index..].fill(None);
        let written = Shader::V33(before)
            .write(Layout::Pc)
            .expect("the objects before it write");
        let pool_at = u32::from_le_bytes(written[0x10..0x14].try_into().expect("a word"));
        if let Some(Some(Object {
            body: ObjectBody::Kept(kept),
            ..
        })) = effect.objects.get_mut(index)
        {
            kept.at = u64::from(pool_at);
        }
    }
    let bytes = Shader::V33(effect)
        .write(Layout::Pc)
        .expect("the effect file writes");
    std::fs::write(&path, bytes).expect("a file");
    let out = folder.path().join("programs");
    let (result, output) = run_args(&[
        "shader",
        "programs",
        path.to_str().expect("UTF-8"),
        "--out",
        out.to_str().expect("UTF-8"),
    ]);
    assert!(result.is_ok(), "{result:?}");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 3, "{output}");
    assert_eq!(lines[0], "3 pass stages: 0 programs written, 2 refused");
    assert!(
        lines[1].starts_with("refused: 0003_vs.hlsl (FVertex): "),
        "{output}"
    );
    assert!(
        lines[2].starts_with("refused: 0004_ps.hlsl (FPixel): "),
        "{output}"
    );
    let listing = std::fs::read_to_string(out.join("programs.tsv")).expect("written");
    assert_eq!(
        listing,
        "0003_vs.hlsl\tFVertex\tvs_3_0\tTBoth\t0\n\
         0004_ps.hlsl\tFPixel\tps_3_0\tTBoth\t0\n\
         0003_vs.hlsl\tFVertex\tvs_3_0\tTVertex\t0\n"
    );
}

fn compilable_effect_file(folder: &Path) -> std::path::PathBuf {
    let vs = Object {
        name: Some(Text::from("VSEntry")),
        sname: None,
        kind: FUNCTION,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute::default(),
            tessellation: 0,
            body: FunctionBody {
                arguments: 0,
                ret: Variable {
                    name: None,
                    attr: 0,
                    ctype: 0,
                    size: 0,
                    type_info: 0,
                    sname: None,
                    sindex: 0,
                    offset: 0,
                    svalue: 0,
                    annotations: Vec::new(),
                    initial_values: None,
                },
                locals: Vec::new(),
                immediates: Vec::new(),
                statement: Some(Statement::Block {
                    attribute: Attribute::default(),
                    statements: Vec::new(),
                }),
            },
            objects: Vec::new(),
            depends: Vec::new(),
            annotations: Vec::new(),
        })),
    };
    let tech = Object {
        name: Some(Text::from("TTest")),
        sname: None,
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes: vec![TechniquePass {
                pass: Pass {
                    vs_handle: (object_id(b"VSEntry") << HANDLE_ID_SHIFT) | 1,
                    ps_handle: 0,
                    gs_handle: 0,
                    hs_handle: 0,
                    ds_handle: 0,
                    cs_handle: 0,
                    states: 0,
                    technique: 2,
                },
                name: Some(Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    };
    let effect = Effect {
        shader_version: 1,
        objects: vec![None, Some(vs), Some(tech)],
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    let path = folder.join("compilable.mfx");
    let bytes = Shader::V33(effect).write(Layout::Pc).expect("writes");
    std::fs::write(&path, bytes).expect("effect writes");
    path
}

#[rstest]
#[case::succeeds_with_log(true, true)]
#[case::fails_without_log(false, false)]
#[case::fails_with_log(false, true)]
fn programs_keeps_out_clean_and_writes_errors_only_to_log_dir(
    #[case] succeeds: bool,
    #[case] use_log: bool,
) {
    let folder = TempDir::new().expect("tempdir");
    let effect = compilable_effect_file(folder.path());
    let out = folder.path().join("programs");
    let log_dir = folder.path().join("logs");
    let bytes_path = folder.path().join("ok.vso");
    std::fs::write(&bytes_path, b"compiled").expect("bytes write");
    let fxc = write_mock_fxc(
        folder.path(),
        "fxc_mock",
        succeeds.then_some(bytes_path.as_path()),
    );
    let mut args = vec![
        "shader",
        "programs",
        effect.to_str().expect("UTF-8"),
        "--out",
        out.to_str().expect("UTF-8"),
        "--fxc",
        fxc.to_str().expect("UTF-8"),
    ];
    if use_log {
        args.extend(["--log", log_dir.to_str().expect("UTF-8")]);
    }
    let (result, _) = run_args(&args);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        dir_filenames(&out),
        vec!["0001_vs.hlsl", "compiled.tsv", "programs.tsv"]
    );
    let compiled = std::fs::read_to_string(out.join("compiled.tsv")).expect("compiled.tsv");
    if succeeds {
        assert_eq!(compiled, "0001_vs.hlsl\tcompiled\t\n");
        if use_log {
            assert_eq!(dir_filenames(&log_dir), Vec::<String>::new());
        }
    } else {
        assert_eq!(
            compiled,
            "0001_vs.hlsl\tcompile failed\terror X3000: mock failure\n"
        );
        if use_log {
            assert_eq!(dir_filenames(&log_dir), vec!["0001_vs.hlsl.err"]);
            let err = std::fs::read_to_string(log_dir.join("0001_vs.hlsl.err")).expect("err log");
            assert!(err.contains("error X3000: mock failure"), "{err}");
        } else {
            assert!(!log_dir.exists());
        }
    }
}
