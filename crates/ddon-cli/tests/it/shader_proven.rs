//! Integration tests for `shader programs --proven`: package requirement refusal,
//! two-level deduplication, L1–L4 comparison, unavailable `fxc` handling, and backward
//! compatibility when `--proven` is absent.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use super::shader_programs::{dir_filenames, write_mock_fxc};
use ddon_cli::{Context, Failure, run};
use ddon_client::core::{Resource, Word};
use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, Shader, Statement, TECHNIQUE, Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_package::key::{RequestHead, States, request_words, shader_id};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader as PkgShader, ShaderInput, ShaderPackage, ShaderTable,
    TABLE_SIZE,
};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::{Path, PathBuf};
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

fn fn_obj(name: &str) -> Object {
    Object {
        name: Some(Text::from(name)),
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
    }
}

fn synthetic_effect() -> (Effect, Pass) {
    let vs = fn_obj("VSEntry");
    let ps = fn_obj("PSEntry");
    let pass = Pass {
        vs_handle: (object_id(b"VSEntry") << HANDLE_ID_SHIFT) | 1,
        ps_handle: (object_id(b"PSEntry") << HANDLE_ID_SHIFT) | 2,
        technique: 3,
        ..Pass::default()
    };
    let tech = Object {
        name: Some(Text::from("TMaterialVelocity")),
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
                name: Some(Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    };
    let effect = Effect {
        shader_version: 1,
        objects: vec![None, Some(vs), Some(ps), Some(tech)],
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    (effect, pass)
}

fn synthetic_effect_and_package(folder: &Path) -> (PathBuf, PathBuf, Vec<u8>) {
    let (mfx, spkg, vs_code, _ps_code) = synthetic_effect_and_package_with_ptrs(folder, 0, 0);
    (mfx, spkg, vs_code)
}

fn synthetic_effect_and_package_with_ptrs(
    folder: &Path,
    pvs: u64,
    pps: u64,
) -> (PathBuf, PathBuf, Vec<u8>, Vec<u8>) {
    let (effect, pass) = synthetic_effect();
    let layouts = [0x1111_1000, 0, 0, 0];
    let states = States::defaults(&effect);
    let ids = [0u32, 0x10].map(|encode_targets| {
        shader_id(
            &request_words(
                &effect,
                &pass,
                &states,
                &RequestHead {
                    layouts,
                    encode_targets,
                },
            )
            .expect("words"),
        )
    });

    let mut buckets = vec![0u64; TABLE_SIZE];
    let mut tables = vec![ShaderTable {
        id: 0,
        next: 0,
        index: 0,
        conflict: false,
    }];
    for id in ids {
        let bucket = usize::try_from(id & 0xfff).expect("bucket");
        let new_idx = tables.len();
        let prev = buckets[bucket];
        buckets[bucket] = u64::try_from(new_idx).expect("idx");
        tables.push(ShaderTable {
            id,
            next: u32::try_from(prev).expect("prev"),
            index: 0,
            conflict: prev != 0,
        });
    }

    let mov = 0x0200_0001u32;
    let end = 0x0000_ffffu32;
    let vs_code: Vec<u8> = [0xfffe_0300, mov, 0xe00f_0000, 0x90e4_0000, end]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let ps_code: Vec<u8> = [0xffff_0300, mov, 0x800f_0800, 0x90e4_0000, end]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();

    let prog = |code: Vec<u8>| Program {
        reserved: false,
        compiled: true,
        regcount: 1,
        crc: 0,
        code,
    };

    let pkg = ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![PkgShader {
                pvs: Word(pvs),
                pps: Word(pps),
                playout: Word(0),
                ..PkgShader::default()
            }],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: vec![ShaderInput { layouts, crc: 0 }],
            vertex: vec![prog(vs_code.clone())],
            pixel: vec![prog(ps_code.clone())],
            geometry: Vec::new(),
            tables,
        }),
    };

    let mfx_path = folder.join("effect.mfx");
    let spkg_path = folder.join("pkg.spkg");
    std::fs::write(
        &mfx_path,
        Shader::V33(effect).write(Layout::Pc).expect("mfx writes"),
    )
    .expect("write mfx");
    std::fs::write(&spkg_path, pkg.write(Layout::Pc).expect("spkg writes")).expect("write spkg");
    (mfx_path, spkg_path, vs_code, ps_code)
}

#[test]
fn proven_without_package_is_refused() {
    let folder = TempDir::new().expect("tempdir");
    let (mfx, _, _) = synthetic_effect_and_package(folder.path());
    let out = folder.path().join("out");
    let (result, output) = run_args(&[
        "shader",
        "programs",
        mfx.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
        "--proven",
    ]);
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
    assert!(!out.exists(), "{output}");
}

#[rstest]
#[case::with_mock_fxc(true)]
#[case::without_fxc(false)]
fn proven_deduplicates_hits_runs_l1_l4_and_writes_proven_json(#[case] has_fxc: bool) {
    let folder = TempDir::new().expect("tempdir");
    let (mfx, spkg, vs_code) = synthetic_effect_and_package(folder.path());
    let out = folder.path().join("proven_out");

    let fxc_path = if has_fxc {
        let bytes_path = folder.path().join("compiled_vs.vso");
        std::fs::write(&bytes_path, &vs_code).expect("write vso");
        write_mock_fxc(folder.path(), "mock_fxc", Some(&bytes_path))
    } else {
        folder.path().join("missing-fxc.exe")
    };

    let (result, stdout) = run_args(&[
        "shader",
        "programs",
        mfx.to_str().expect("utf8"),
        "--package",
        spkg.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
        "--fxc",
        fxc_path.to_str().expect("utf8"),
        "--proven",
        "--tier",
        "tier1",
    ]);
    assert!(result.is_ok(), "{result:?}\n{stdout}");
    assert!(stdout.contains("enumerated-requests\t2\tof\t2"), "{stdout}");
    assert!(stdout.contains("enumerated-hits\t2"), "{stdout}");
    assert!(stdout.contains("unique-hlsl\t4"), "{stdout}");
    assert!(stdout.contains("targets\t2"), "{stdout}");
    assert!(
        stdout.contains("by-encode-targets\t0x0\ttargets=2\tvs=1\tps=1\thits=2\t"),
        "{stdout}"
    );
    assert!(
        stdout.contains("by-encode-targets\t0x10\ttargets=2\tvs=1\tps=1\thits=2\t"),
        "{stdout}"
    );
    assert!(
        stdout.contains("by-playout\t0\ttargets=2\tvs=1\tps=1\thits=4\t"),
        "{stdout}"
    );
    assert!(
        stdout.contains("by-technique-pass\tTMaterialVelocity:0\ttargets=2\tvs=1\tps=1\thits=4\t"),
        "{stdout}"
    );

    let files = dir_filenames(&out);
    assert_eq!(files.len(), 3, "{files:?}");
    assert!(files.iter().any(|f| f == "proven.json"));
    assert!(files.iter().any(|f| {
        f.starts_with("0000_vs_")
            && Path::new(f)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("hlsl"))
    }));
    assert!(files.iter().any(|f| {
        f.starts_with("0001_ps_")
            && Path::new(f)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("hlsl"))
    }));

    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("proven.json")).expect("proven.json"))
            .expect("valid json");
    assert_eq!(report["enumerated_requests"], 2);
    assert_eq!(report["enumerated_hits"], 2);
    assert_eq!(report["unique_hlsl_generated"], 4);
    assert_eq!(report["hlsl_refused"], 0);
    assert_eq!(report["invalid_program_refs"], 0);
    assert_eq!(report["by_encode_targets"]["0x00000000"]["hits"], 2);
    assert_eq!(report["by_encode_targets"]["0x00000000"]["targets"], 2);
    assert_eq!(report["by_encode_targets"]["0x00000000"]["vs_targets"], 1);
    assert_eq!(report["by_encode_targets"]["0x00000000"]["ps_targets"], 1);
    assert_eq!(report["by_encode_targets"]["0x00000010"]["hits"], 2);
    assert_eq!(report["by_encode_targets"]["0x00000010"]["targets"], 2);
    assert_eq!(report["by_encode_targets"]["0x00000010"]["vs_targets"], 1);
    assert_eq!(report["by_encode_targets"]["0x00000010"]["ps_targets"], 1);
    assert_eq!(report["by_playout"]["0"]["hits"], 4);
    assert_eq!(
        report["by_technique_pass"]["TMaterialVelocity:0"]["hits"],
        4
    );
    assert_eq!(
        report["by_layouts"]["[0x11111000,0x00000000,0x00000000,0x00000000]"]["hits"],
        4
    );
    let targets = report["targets"].as_array().expect("targets array");
    assert_eq!(targets.len(), 2);

    let vs_target = &targets[0];
    assert_eq!(vs_target["program_index"], 0);
    assert_eq!(vs_target["stage"], "vs");
    assert_eq!(vs_target["hit_count"], 2);
    assert_eq!(vs_target["request_count"], 2);
    assert_eq!(
        vs_target["sample_request_ids"]
            .as_array()
            .expect("ids")
            .len(),
        2
    );
    assert_eq!(vs_target["encode_targets"], serde_json::json!([0, 16]));
    assert_eq!(vs_target["playouts"], serde_json::json!([0]));
    assert_eq!(
        vs_target["technique_passes"],
        serde_json::json!(["TMaterialVelocity:0"])
    );
    assert!(vs_target["reached_by_materials"].is_null());

    if has_fxc {
        assert_eq!(vs_target["verdict"], "byte_identical");
        assert_eq!(vs_target["semantic"]["status"], "equivalent");
        assert_eq!(vs_target["canonical"]["verdict"], "byte_identical");
    } else {
        assert!(stdout.contains("compile unavailable:"), "{stdout}");
        assert!(vs_target["verdict"]["unavailable"].is_string());
    }
}

#[test]
fn programs_without_proven_preserves_legacy_behavior() {
    let folder = TempDir::new().expect("tempdir");
    let (mfx, _, _) = synthetic_effect_and_package(folder.path());
    let out = folder.path().join("legacy_out");
    let (result, stdout) = run_args(&[
        "shader",
        "programs",
        mfx.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
    ]);
    assert!(result.is_ok(), "{result:?}");
    assert!(
        stdout.contains("2 pass stages: 2 programs written, 0 refused"),
        "{stdout}"
    );
    assert_eq!(
        dir_filenames(&out),
        vec!["0001_vs.hlsl", "0002_ps.hlsl", "programs.tsv"]
    );
    assert!(!out.join("proven.json").exists());
}

#[rstest]
#[case::sentinel_pvs(0xffff_ffff, 0, "ps", "vs", 1)]
#[case::sentinel_pps(0, 0xffff_ffff, "vs", "ps", 0)]
fn proven_skips_sentinel_program_ptr_without_cross_stage_compare(
    #[case] pvs: u64,
    #[case] pps: u64,
    #[case] kept_stage: &str,
    #[case] refused_stage: &str,
    #[case] expected_program_index: usize,
) {
    let folder = TempDir::new().expect("tempdir");
    let (mfx, spkg, vs_code, ps_code) =
        synthetic_effect_and_package_with_ptrs(folder.path(), pvs, pps);
    let out = folder.path().join("sentinel_out");

    let expected_code = if kept_stage == "vs" { vs_code } else { ps_code };
    let bytes_path = folder.path().join("compiled.bin");
    std::fs::write(&bytes_path, &expected_code).expect("write compiled");
    let fxc_path = write_mock_fxc(folder.path(), "mock_fxc", Some(&bytes_path));

    let (result, stdout) = run_args(&[
        "shader",
        "programs",
        mfx.to_str().expect("utf8"),
        "--package",
        spkg.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
        "--fxc",
        fxc_path.to_str().expect("utf8"),
        "--proven",
        "--tier",
        "tier1",
    ]);
    assert!(result.is_ok(), "{result:?}\n{stdout}");
    assert!(stdout.contains("invalid-program-refs\t2"), "{stdout}");

    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("proven.json")).expect("proven.json"))
            .expect("valid json");
    assert_eq!(report["invalid_program_refs"], 2);
    let targets = report["targets"].as_array().expect("targets array");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0]["stage"], kept_stage);
    assert_eq!(targets[0]["program_index"], expected_program_index);
    assert_eq!(targets[0]["verdict"], "byte_identical");

    let refusals = report["refusals"].as_array().expect("refusals array");
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0]["kind"], "invalid_program_index");
    assert_eq!(refusals[0]["stage"], refused_stage);

    assert_eq!(report["by_encode_targets"]["0x00000000"]["hits"], 1);
    assert_eq!(report["by_encode_targets"]["0x00000000"]["targets"], 1);
    assert_eq!(report["by_encode_targets"]["0x00000010"]["hits"], 1);
    assert_eq!(report["by_encode_targets"]["0x00000010"]["targets"], 1);
}

fn build_vs_pos_effect() -> (Effect, Pass) {
    let mut vs = fn_obj("VSEntry");
    if let ObjectBody::Function(ref mut f) = vs.body {
        f.body.ret = Variable {
            name: Some(Text::from("ret")),
            attr: 0,
            ctype: 3,
            size: 1,
            type_info: 1 | (4 << 4) | (1 << 8) | (1 << 20),
            sname: Some(Text::from("SV_Position")),
            sindex: 0,
            offset: 0,
            svalue: 0,
            annotations: Vec::new(),
            initial_values: None,
        };
        f.body.locals = vec![Variable {
            name: Some(Text::from("pos")),
            attr: 0,
            ctype: 3,
            size: 1,
            type_info: 1 | (4 << 4) | (1 << 8) | (1 << 20),
            sname: None,
            sindex: 0,
            offset: 0,
            svalue: 0,
            annotations: Vec::new(),
            initial_values: None,
        }];
        f.body.statement = Some(Statement::Block {
            attribute: Attribute::default(),
            statements: vec![Statement::Return(Some(ddon_client::shader::Expression {
                sequences: vec![ddon_client::shader::Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                }],
            }))],
        });
    }
    let ps = fn_obj("PSEntry");
    let pass = Pass {
        vs_handle: (object_id(b"VSEntry") << HANDLE_ID_SHIFT) | 1,
        ps_handle: (object_id(b"PSEntry") << HANDLE_ID_SHIFT) | 2,
        technique: 3,
        ..Pass::default()
    };
    let tech = Object {
        name: Some(Text::from("TMaterialVelocity")),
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
                name: Some(Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    };
    let effect = Effect {
        shader_version: 1,
        objects: vec![None, Some(vs), Some(ps), Some(tech)],
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    (effect, pass)
}

fn write_vs_encode_targets_fixture(folder: &Path) -> (PathBuf, PathBuf) {
    let (effect, pass) = build_vs_pos_effect();
    let layouts = [0x1111_1000, 0, 0, 0];
    let states = States::defaults(&effect);
    let ids = [0x6u32, 0xau32].map(|encode_targets| {
        shader_id(
            &request_words(
                &effect,
                &pass,
                &states,
                &RequestHead {
                    layouts,
                    encode_targets,
                },
            )
            .expect("words"),
        )
    });
    let mut buckets = vec![0u64; TABLE_SIZE];
    let mut tables = vec![ShaderTable {
        id: 0,
        next: 0,
        index: 0,
        conflict: false,
    }];
    for id in ids {
        let bucket = usize::try_from(id & 0xfff).expect("bucket");
        let new_idx = tables.len();
        let prev = buckets[bucket];
        buckets[bucket] = u64::try_from(new_idx).expect("idx");
        tables.push(ShaderTable {
            id,
            next: u32::try_from(prev).expect("prev"),
            index: 0,
            conflict: prev != 0,
        });
    }
    let mov = 0x0200_0001u32;
    let end = 0x0000_ffffu32;
    let code: Vec<u8> = [0xfffe_0300, mov, 0xe00f_0000, 0x90e4_0000, end]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let prog = Program {
        reserved: false,
        compiled: true,
        regcount: 1,
        crc: 0,
        code,
    };
    let pkg = ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![PkgShader {
                pvs: Word(0),
                pps: Word(0),
                playout: Word(0),
                ..PkgShader::default()
            }],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: vec![ShaderInput { layouts, crc: 0 }],
            vertex: vec![prog.clone()],
            pixel: vec![prog],
            geometry: Vec::new(),
            tables,
        }),
    };
    let mfx = folder.join("effect.mfx");
    let spkg = folder.join("pkg.spkg");
    std::fs::write(&mfx, Shader::V33(effect).write(Layout::Pc).expect("mfx")).expect("write");
    std::fs::write(&spkg, pkg.write(Layout::Pc).expect("spkg")).expect("write");
    (mfx, spkg)
}

#[test]
fn proven_vs_hlsl_key_distinguishes_encode_targets() {
    let folder = TempDir::new().expect("tempdir");
    let (mfx, spkg) = write_vs_encode_targets_fixture(folder.path());
    let out = folder.path().join("out");
    let (result, stdout) = run_args(&[
        "shader",
        "programs",
        mfx.to_str().expect("utf8"),
        "--package",
        spkg.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
        "--proven",
        "--tier",
        "tier1",
    ]);
    assert!(result.is_ok(), "{result:?}\n{stdout}");
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("proven.json")).expect("proven.json"))
            .expect("json");
    assert_eq!(report["unique_hlsl_generated"], 4);
    let vs_targets: Vec<_> = report["targets"]
        .as_array()
        .expect("targets")
        .iter()
        .filter(|t| t["stage"] == "vs")
        .collect();
    assert_eq!(vs_targets.len(), 2, "{vs_targets:?}");

    let vs_06 = vs_targets
        .iter()
        .find(|t| t["encode_targets"] == serde_json::json!([6]))
        .expect("0x6 vs target");
    let vs_0a = vs_targets
        .iter()
        .find(|t| t["encode_targets"] == serde_json::json!([10]))
        .expect("0xa vs target");
    let text_06 =
        std::fs::read_to_string(out.join(vs_06["file"].as_str().expect("file"))).expect("read 0x6");
    let text_0a =
        std::fs::read_to_string(out.join(vs_0a["file"].as_str().expect("file"))).expect("read 0xa");
    assert!(!text_06.contains("__svpos_zw"), "{text_06}");
    assert!(text_0a.contains("float2 __svpos_zw : COLOR0;"), "{text_0a}");
}

fn vs_with_ctab_c(reg_index: u16, name: &str) -> Vec<u8> {
    let mut table = vec![0u8; 28 + 20];
    table[0..4].copy_from_slice(&28u32.to_le_bytes());
    table[8..12].copy_from_slice(&0xfffe_0300u32.to_le_bytes());
    table[12..16].copy_from_slice(&1u32.to_le_bytes());
    table[16..20].copy_from_slice(&28u32.to_le_bytes());

    let creator_off = u32::try_from(table.len()).expect("off");
    table.extend_from_slice(b"mock\0");
    table[4..8].copy_from_slice(&creator_off.to_le_bytes());

    let target_off = u32::try_from(table.len()).expect("off");
    table.extend_from_slice(b"vs_3_0\0");
    table[24..28].copy_from_slice(&target_off.to_le_bytes());

    let name_off = u32::try_from(table.len()).expect("off");
    table.extend_from_slice(name.as_bytes());
    table.push(0);
    while !table.len().is_multiple_of(4) {
        table.push(0);
    }
    let type_off = u32::try_from(table.len()).expect("off");
    table.extend_from_slice(&1u16.to_le_bytes());
    table.extend_from_slice(&3u16.to_le_bytes());
    table.extend_from_slice(&1u16.to_le_bytes());
    table.extend_from_slice(&4u16.to_le_bytes());
    table.extend_from_slice(&1u16.to_le_bytes());
    table.extend_from_slice(&0u16.to_le_bytes());

    table[28..32].copy_from_slice(&name_off.to_le_bytes());
    table[32..34].copy_from_slice(&2u16.to_le_bytes());
    table[34..36].copy_from_slice(&reg_index.to_le_bytes());
    table[36..38].copy_from_slice(&1u16.to_le_bytes());
    table[40..44].copy_from_slice(&type_off.to_le_bytes());

    let body_dwords = 1 + table.len() / 4;
    let mut words = Vec::with_capacity(1 + body_dwords + 5);
    words.push(0xfffe_0300);
    words.push(0xfffe | (u32::try_from(body_dwords).expect("dwords") << 16));
    words.push(u32::from_le_bytes(*b"CTAB"));
    for chunk in table.as_chunks::<4>().0 {
        words.push(u32::from_le_bytes(*chunk));
    }
    // mov o0, c[reg_index]
    words.extend_from_slice(&[
        0x0200_0001,
        0xe00f_0000,
        0xa0e4_0000 | u32::from(reg_index),
        0x0000_ffff,
    ]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[rstest]
#[case::strict_default(false, "diverged")]
#[case::ctab_align(true, "equivalent")]
fn proven_ctab_align_flag_controls_semantic_binding_mode(
    #[case] ctab_align: bool,
    #[case] expected_status: &str,
) {
    let folder = TempDir::new().expect("tempdir");
    let (mfx, spkg, _) = synthetic_effect_and_package(folder.path());

    // Replace vertex program 0 in pkg.spkg with a shader reading c1 ("g_Color"), while the mock
    // fxc returns the equivalent shader reading c0 ("g_Color").
    let mut pkg =
        ShaderPackage::read(&std::fs::read(&spkg).expect("read"), Layout::Pc).expect("pkg");
    assert!(matches!(pkg.data, PackageData::V36(_)));
    if let PackageData::V36(ref mut inner) = pkg.data {
        inner.vertex[0].code = vs_with_ctab_c(1, "g_Color");
    }
    std::fs::write(&spkg, pkg.write(Layout::Pc).expect("write")).expect("save");

    let compiled_vs = folder.path().join("compiled_c0.vso");
    std::fs::write(&compiled_vs, vs_with_ctab_c(0, "g_Color")).expect("write compiled");
    let fxc_path = write_mock_fxc(folder.path(), "mock_fxc", Some(&compiled_vs));

    let out = folder.path().join("out");
    let mut argv = vec![
        "shader",
        "programs",
        mfx.to_str().expect("utf8"),
        "--package",
        spkg.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
        "--fxc",
        fxc_path.to_str().expect("utf8"),
        "--proven",
        "--tier",
        "tier1",
    ];
    if ctab_align {
        argv.push("--ctab-align");
    }
    let (result, stdout) = run_args(&argv);
    assert!(result.is_ok(), "{result:?}\n{stdout}");

    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("proven.json")).expect("proven.json"))
            .expect("json");
    let vs_target = report["targets"]
        .as_array()
        .expect("targets")
        .iter()
        .find(|t| t["stage"] == "vs")
        .expect("vs target");
    assert_eq!(vs_target["semantic"]["status"], expected_status);
    if ctab_align {
        assert_eq!(report["binding_mode"], "ctab_name");
        assert!(stdout.contains("binding-mode\tctab_name"), "{stdout}");
    } else {
        assert!(report["binding_mode"].is_null());
    }
}
