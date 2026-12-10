//! CLI tests for `shader enumerate <mfx> <spkg>`.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::{Resource, Word};
use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, Shader as EffectFile, TECHNIQUE, TEXTURE, Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_package::key::{
    RequestHead, States, TextureUsage, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader, ShaderInput, ShaderPackage, ShaderTable, TABLE_SIZE,
};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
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

fn fn_obj(name: &str, depends: &[u16]) -> Object {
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
                statement: None,
            },
            objects: Vec::new(),
            depends: depends.to_vec(),
            annotations: Vec::new(),
        })),
    }
}

fn tex_obj(name: &str) -> Object {
    Object {
        name: Some(ddon_client::Text::from(name)),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(ddon_client::shader::Texture {
            ttype: 2,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn prog(code: Vec<u8>) -> Program {
    Program {
        reserved: false,
        compiled: true,
        regcount: 1,
        crc: 0,
        code,
    }
}

fn build_test_effect() -> (Effect, Pass, u16) {
    let mut objects = vec![None];
    let tex_idx = u16::try_from(objects.len()).expect("idx");
    objects.push(Some(tex_obj("tAlbedoMap")));
    let vs_idx = objects.len();
    objects.push(Some(fn_obj("VSEntry", &[tex_idx])));
    let ps_idx = objects.len();
    objects.push(Some(fn_obj("PSEntry", &[])));

    let tech_idx = u16::try_from(objects.len()).expect("idx");
    let pass = Pass {
        vs_handle: (object_id(b"VSEntry") << HANDLE_ID_SHIFT) | u32::try_from(vs_idx).expect("vs"),
        ps_handle: (object_id(b"PSEntry") << HANDLE_ID_SHIFT) | u32::try_from(ps_idx).expect("ps"),
        technique: tech_idx,
        ..Pass::default()
    };
    objects.push(Some(Object {
        name: Some(ddon_client::Text::from("TMaterialVelocity")),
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
    (effect, pass, tex_idx)
}

fn build_test_files(folder: &Path) -> (std::path::PathBuf, std::path::PathBuf, String) {
    let (effect, pass, tex_idx) = build_test_effect();
    let layout = 0x1234_5000u32;
    let head = RequestHead {
        layouts: [layout, 0, 0, 0],
        encode_targets: 3,
    };
    let mut states = States::defaults(&effect);
    states
        .set(
            usize::from(tex_idx),
            ((object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT) & 0xffff_f000)
                | texture_crc(47, TextureUsage::DEFAULT),
        )
        .expect("set tex");
    let words = request_words(&effect, &pass, &states, &head).expect("words");
    let expected_id = shader_id(&words);

    let mut buckets = vec![0u64; TABLE_SIZE];
    buckets[usize::try_from(expected_id & 0xfff).expect("bucket")] = 1;
    let spkg = ShaderPackage {
        shader_version: 1,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![Shader {
                playout: Word(0),
                ..Shader::default()
            }],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: vec![ShaderInput {
                layouts: [layout, 0, 0, 0],
                crc: 0,
            }],
            vertex: vec![prog(vec![0x00, 0x03, 0xfe, 0xff, 0xff, 0xff, 0x00, 0x00])],
            pixel: vec![prog(vec![0x00, 0x03, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00])],
            geometry: Vec::new(),
            tables: vec![
                ShaderTable {
                    id: 0,
                    next: 0,
                    index: 0,
                    conflict: false,
                },
                ShaderTable {
                    id: expected_id,
                    next: 0,
                    index: 0,
                    conflict: false,
                },
            ],
        }),
    };

    let mfx_path = folder.join("test.mfx");
    let spkg_path = folder.join("test.spkg");
    std::fs::write(
        &mfx_path,
        EffectFile::V33(effect).write(Layout::Pc).expect("mfx"),
    )
    .expect("write mfx");
    std::fs::write(&spkg_path, spkg.write(Layout::Pc).expect("spkg")).expect("write spkg");
    (mfx_path, spkg_path, format!("{expected_id:016x}"))
}

#[test]
fn enumerate_subcommand_prints_hits_and_summaries_for_both_modes() {
    let folder = TempDir::new().expect("tempdir");
    let (mfx_path, spkg_path, id_hex) = build_test_files(folder.path());
    let mfx_str = mfx_path.to_str().expect("utf8");
    let spkg_str = spkg_path.to_str().expect("utf8");

    for mode in ["playout-bloom", "unfiltered-bitset"] {
        let (result, printed) = run_args(&[
            "shader",
            "enumerate",
            mfx_str,
            spkg_str,
            "--technique",
            "TMaterialVelocity",
            "--mode",
            mode,
        ]);
        assert!(result.is_ok(), "{mode}: {result:?}\n{printed}");
        assert!(
            printed.contains(&format!("hit\t{id_hex}\tTMaterialVelocity\t0\t")),
            "{mode}: {printed}"
        );
        assert!(
            printed.contains("technique\tTMaterialVelocity\t1\t1\tpasses\t1\tsuffixes\t17\t"),
            "{mode}: {printed}"
        );
        assert!(
            printed.contains("total\t1\t1\ttechniques\t1\tsuffixes\t17\t"),
            "{mode}: {printed}"
        );
    }

    let (bad_tech, _) = run_args(&[
        "shader",
        "enumerate",
        mfx_str,
        spkg_str,
        "--technique",
        "NoSuchTechnique",
    ]);
    assert!(matches!(bad_tech, Err(Failure::Refused(_))));

    let (missing_arg, _) = run_args(&["shader", "enumerate"]);
    assert!(matches!(missing_arg, Err(Failure::Usage(_))));
}
