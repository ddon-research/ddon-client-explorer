//! CLI tests for `shader reverse`: `reverse.json` output, TSV summary, `--top-k`,
//! `--validate-tier`, `--unhashed-only`, and `--program`.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_cli::{Context, run};
use ddon_client::Layout;
use ddon_client::core::{Resource, Word};
use ddon_client::shader::{
    Attribute, CBUFFER, ConstantBuffer, Effect, Expression, FUNCTION, FunctionBody, FunctionObject,
    HANDLE_ID_SHIFT, Object, ObjectBody, Pass, Sequence, Shader as EffectFile, Statement,
    TECHNIQUE, Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_package::key::{RequestHead, States, request_words, shader_id};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader, ShaderInput, ShaderPackage, ShaderTable, TABLE_SIZE,
};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::Unavailable;
use ddon_client_fs::verify::Files;
use std::path::Path;
use tempfile::TempDir;

pub(super) fn run_args(args: &[&str]) -> (Result<(), ddon_cli::Failure>, String) {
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

fn dummy_var() -> Variable {
    Variable {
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
    }
}

fn fn_object(name: &str, depends: &[u16], stmt: Option<Statement>) -> Object {
    Object {
        name: Some(ddon_client::Text::from(name)),
        sname: None,
        kind: FUNCTION,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute { kind: 0, count: 0 },
            tessellation: 0,
            body: FunctionBody {
                arguments: 0,
                ret: dummy_var(),
                locals: Vec::new(),
                immediates: Vec::new(),
                statement: stmt,
            },
            objects: Vec::new(),
            depends: depends.to_vec(),
            annotations: Vec::new(),
        })),
    }
}

fn minimal_program(version: u32) -> Program {
    let words = [
        version,
        0x0200_0001u32,
        0xe00f_0000,
        0xa0e4_0000,
        0x0000_ffff,
    ];
    Program {
        reserved: false,
        compiled: true,
        regcount: 1,
        crc: 0,
        code: words.into_iter().flat_map(u32::to_le_bytes).collect(),
    }
}

pub(super) fn build_cli_effect() -> (Effect, Pass, u16) {
    let mut packed = dummy_var();
    packed.name = Some(ddon_client::Text::from("fScale"));
    packed.attr = 0x8000;
    packed.ctype = 2;
    packed.type_info = 1 << 20;

    let mut objects: Vec<Option<Object>> = vec![None];
    let cb_idx = u16::try_from(objects.len()).expect("cb");
    objects.push(Some(Object {
        name: Some(ddon_client::Text::from("CBTest")),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 0,
            variables: vec![packed],
            initial_values: Vec::new(),
        }),
    }));
    let vs_idx = objects.len();
    objects.push(Some(fn_object(
        "VSN",
        &[cb_idx],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Variable {
                cbuffer: cb_idx,
                variable: 0,
            }],
        })),
    )));
    let ps_idx = objects.len();
    objects.push(Some(fn_object("PSN", &[], None)));

    let tech_idx = u16::try_from(objects.len()).expect("tech");
    let vs_handle = (object_id(b"VSN") << HANDLE_ID_SHIFT) | u32::try_from(vs_idx).expect("vs");
    let ps_handle = (object_id(b"PSN") << HANDLE_ID_SHIFT) | u32::try_from(ps_idx).expect("ps");
    let pass = Pass {
        vs_handle,
        ps_handle,
        technique: tech_idx,
        ..Pass::default()
    };
    objects.push(Some(Object {
        name: Some(ddon_client::Text::from("TMaterialNull")),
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
                pass,
                name: Some(ddon_client::Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    }));

    let effect = Effect {
        shader_version: 1,
        objects,
        string_pool: vec![ddon_client::Text::from("")],
        fill: 0,
    };
    (effect, pass, cb_idx)
}

pub(super) fn build_cli_package(effect: &Effect, pass: &Pass, cb_idx: u16) -> ShaderPackage {
    let states = States::defaults(effect);
    let req_id = shader_id(
        &request_words(
            effect,
            pass,
            &states,
            &RequestHead {
                layouts: [0x1111_0000, 0, 0, 0],
                encode_targets: 0,
            },
        )
        .expect("words"),
    );
    let mut buckets = vec![0u64; TABLE_SIZE];
    buckets[usize::try_from(req_id & 0xfff).expect("bucket")] = 1;
    ShaderPackage {
        shader_version: 1,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![Shader {
                desc: 1,
                desc_padding: 0,
                params: Word(0),
                param_info: [0, 0],
                stage_param_info: [0; 4],
                pvs: Word(0),
                pps: Word(0),
                stage_programs: [Word(0); 4],
                playout: Word(0),
                resources: Word(0),
                resource_num: 1,
                padding: 0,
            }],
            params: Vec::new(),
            resources: vec![u32::from(cb_idx)],
            inputs: vec![ShaderInput {
                layouts: [0x1111_0000, 0, 0, 0],
                crc: 0,
            }],
            vertex: vec![minimal_program(0xfffe_0300)],
            pixel: vec![minimal_program(0xffff_0300)],
            geometry: Vec::new(),
            tables: vec![
                ShaderTable {
                    id: 0,
                    next: 0,
                    index: 0,
                    conflict: false,
                },
                ShaderTable {
                    id: req_id,
                    next: 0,
                    index: 0,
                    conflict: false,
                },
            ],
        }),
    }
}

#[test]
fn shader_reverse_writes_json_and_prints_tsv_summary() {
    let dir = TempDir::new().expect("tempdir");
    let (effect, pass, cb_idx) = build_cli_effect();
    let package = build_cli_package(&effect, &pass, cb_idx);

    let mfx_path = dir.path().join("effect.mfx");
    let spkg_path = dir.path().join("pkg.spkg");
    let out_dir = dir.path().join("out");
    std::fs::write(
        &mfx_path,
        EffectFile::V33(effect).write(Layout::Pc).expect("mfx"),
    )
    .expect("write mfx");
    std::fs::write(&spkg_path, package.write(Layout::Pc).expect("spkg")).expect("write spkg");

    let (res, stdout) = run_args(&[
        "shader",
        "reverse",
        spkg_path.to_str().expect("utf8"),
        "--effect",
        mfx_path.to_str().expect("utf8"),
        "-o",
        out_dir.to_str().expect("utf8"),
        "--top-k",
        "2",
        "--validate-tier",
        "tier1",
        "--program",
        "0",
    ]);
    assert!(res.is_ok(), "{res:?}");
    assert!(stdout.contains("total shaders\t1"), "{stdout}");
    assert!(stdout.contains("total programs\t2"), "{stdout}");
    assert!(stdout.contains("resources resolved\t1/1"), "{stdout}");
    assert!(stdout.contains("ground-truth hits\t1"), "{stdout}");
    assert!(stdout.contains("Top-1\t1.0000"), "{stdout}");

    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out_dir.join("reverse.json")).expect("json"))
            .expect("valid json");
    assert_eq!(json["programs"].as_array().expect("arr").len(), 1);
    assert_eq!(
        json["shaders"][0]["candidates"][0]["technique"],
        "TMaterialNull"
    );
}
