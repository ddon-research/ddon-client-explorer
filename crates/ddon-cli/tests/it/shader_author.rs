//! Integration tests for `shader replace --fork`, `shader add`, and `shader mfx`.
#![expect(
    clippy::expect_used,
    reason = "test fixtures and helpers fail through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::shader::{
    CBUFFER, ConstantBuffer, Effect, HANDLE_ID_SHIFT, INPUTLAYOUT, InputElement, InputLayout,
    Object, ObjectBody, SAMPLER, Sampler, Shader as MfxShader, TEXTURE, Texture, Variable,
    object_id,
};
use ddon_client::shader_package::synth::NewShaderEntry;
use ddon_client::shader_package::{self, Package, PackageData, Program, ShaderPackage};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub(super) fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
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

pub(super) fn path_str(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

fn mfx_text(s: &str) -> Text {
    Text::from(s.as_bytes())
}

const fn inst(opcode: u16, len: u32) -> u32 {
    (opcode as u32) | ((len & 0xf) << 24)
}

const fn reg_token(kind: u32, number: u32, swizzle_or_mask: u32) -> u32 {
    0x8000_0000
        | (number & 0x7ff)
        | ((kind & 7) << 28)
        | ((kind & 0x18) << 8)
        | ((swizzle_or_mask & 0xff) << 16)
}

struct CtabEntry<'a> {
    name: &'a str,
    reg_set: u16,
    reg_index: u16,
    reg_count: u16,
    type_kind: u16,
}

fn build_sm3(version_token: u32, entries: &[CtabEntry<'_>], body: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&version_token.to_le_bytes());

    let count = u32::try_from(entries.len()).expect("count fits u32");
    let info_table_offset = 28_u32;
    let type_table_offset = info_table_offset + count * 20_u32;
    let strings_offset = type_table_offset + count * 16_u32;

    let mut string_blob = Vec::new();
    let creator_offset = strings_offset;
    string_blob.extend_from_slice(b"fxc\0");
    let target_offset = strings_offset + u32::try_from(string_blob.len()).expect("fits");
    string_blob.extend_from_slice(if (version_token >> 16) == 0xfffe {
        b"vs_3_0\0"
    } else {
        b"ps_3_0\0"
    });

    let mut name_offsets = Vec::with_capacity(entries.len());
    for entry in entries {
        name_offsets.push(strings_offset + u32::try_from(string_blob.len()).expect("fits"));
        string_blob.extend_from_slice(entry.name.as_bytes());
        string_blob.push(0);
    }
    while !string_blob.len().is_multiple_of(4) {
        string_blob.push(0);
    }

    let mut ctab = Vec::new();
    for word in [
        28_u32,
        creator_offset,
        version_token,
        count,
        info_table_offset,
        0_u32,
        target_offset,
    ] {
        ctab.extend_from_slice(&word.to_le_bytes());
    }
    for (idx, entry) in entries.iter().enumerate() {
        let type_off = type_table_offset + u32::try_from(idx).expect("fits") * 16_u32;
        ctab.extend_from_slice(&name_offsets[idx].to_le_bytes());
        ctab.extend_from_slice(&entry.reg_set.to_le_bytes());
        ctab.extend_from_slice(&entry.reg_index.to_le_bytes());
        ctab.extend_from_slice(&entry.reg_count.to_le_bytes());
        ctab.extend_from_slice(&0_u16.to_le_bytes());
        ctab.extend_from_slice(&type_off.to_le_bytes());
        ctab.extend_from_slice(&0_u32.to_le_bytes());
    }
    for entry in entries {
        for word in [1_u16, entry.type_kind, 1, 4, 1, 0, 0, 0] {
            ctab.extend_from_slice(&word.to_le_bytes());
        }
    }
    ctab.extend_from_slice(&string_blob);

    let comment_words = u32::try_from(1 + ctab.len() / 4).expect("fits");
    out.extend_from_slice(&(0x0000_fffe | (comment_words << 16)).to_le_bytes());
    out.extend_from_slice(b"CTAB");
    out.extend_from_slice(&ctab);
    for word in body {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&0x0000_ffff_u32.to_le_bytes());
    out
}

fn minimal_vs() -> Vec<u8> {
    build_sm3(
        0xfffe_0300,
        &[CtabEntry {
            name: "gWorld",
            reg_set: 2,
            reg_index: 0,
            reg_count: 1,
            type_kind: 3,
        }],
        &[
            inst(0x1f, 2),
            0x8000_0000,
            0x900f_0000,
            inst(0x1f, 2),
            0x8000_0000,
            0xe00f_0000,
            inst(1, 2),
            reg_token(6, 0, 0x0f),
            reg_token(2, 0, 0xe4),
        ],
    )
}

fn alt_vs() -> Vec<u8> {
    build_sm3(
        0xfffe_0300,
        &[CtabEntry {
            name: "gView",
            reg_set: 2,
            reg_index: 0,
            reg_count: 1,
            type_kind: 3,
        }],
        &[
            inst(0x1f, 2),
            0x8000_0000,
            0x900f_0000,
            inst(0x1f, 2),
            0x8000_0000,
            0xe00f_0000,
            inst(1, 2),
            reg_token(6, 0, 0x0f),
            reg_token(2, 0, 0xe4),
        ],
    )
}

pub(super) fn minimal_ps() -> Vec<u8> {
    build_sm3(
        0xffff_0300,
        &[],
        &[inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4)],
    )
}

fn two_target_ps() -> Vec<u8> {
    build_sm3(
        0xffff_0300,
        &[CtabEntry {
            name: "SLinear__tAlbedo",
            reg_set: 3,
            reg_index: 0,
            reg_count: 1,
            type_kind: 10,
        }],
        &[
            inst(1, 2),
            reg_token(8, 0, 0x0f),
            reg_token(2, 0, 0xe4),
            inst(1, 2),
            reg_token(8, 1, 0x0f),
            reg_token(2, 0, 0xe4),
        ],
    )
}

fn obj(name: &str, kind: u8, index: u16, body: ObjectBody) -> Object {
    Object {
        name: Some(mfx_text(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index,
        hash: 0,
        body,
    }
}

fn cbuf_var(name: &str, offset: u16) -> Variable {
    Variable {
        name: Some(mfx_text(name)),
        attr: 0,
        ctype: 3,
        size: 4,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

pub(super) fn test_effect() -> Effect {
    Effect {
        shader_version: 0x4363_cdf4,
        objects: vec![
            Some(obj(
                "$Globals",
                CBUFFER,
                0,
                ObjectBody::ConstantBuffer(ConstantBuffer {
                    id: 0,
                    variables: vec![cbuf_var("gWorld", 0), cbuf_var("gView", 4)],
                    initial_values: Vec::new(),
                }),
            )),
            Some(obj(
                "SLinear",
                SAMPLER,
                1,
                ObjectBody::Sampler(Sampler {
                    filter: 0,
                    address_u: 0,
                    address_v: 0,
                    address_w: 0,
                    max_aniso: 0,
                    cmp_func: 0,
                    reserved: 0,
                    lod_bias: 0.0,
                    lod_min: 0.0,
                    lod_max: 0.0,
                    border_color: [0.0; 4],
                    annotations: Vec::new(),
                }),
            )),
            Some(obj(
                "tAlbedo",
                TEXTURE,
                2,
                ObjectBody::Texture(Texture {
                    ttype: 2,
                    bits: 2,
                    values: [0.0; 4],
                    annotations: Vec::new(),
                }),
            )),
            Some(obj(
                "IA_Mesh",
                INPUTLAYOUT,
                3,
                ObjectBody::InputLayout(InputLayout {
                    stride: 12,
                    elements: vec![InputElement {
                        sname: Some(mfx_text("Position")),
                        sindex: 0,
                        format: 3,
                        count: 3,
                        start: 0,
                        offset: 0,
                        instance: false,
                    }],
                }),
            )),
        ],
        string_pool: vec![mfx_text("")],
        fill: 0,
    }
}

fn write_effect(dir: &Path, name: &str, effect: &Effect) -> PathBuf {
    let bytes = MfxShader::V33(effect.clone())
        .write(Layout::Pc)
        .expect("write mfx");
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("mfx writes");
    path
}

pub(super) fn write_shared_spkg(dir: &Path, effect: &Effect) -> PathBuf {
    let mut pkg = Package {
        buckets: vec![0; shader_package::TABLE_SIZE],
        shaders: Vec::new(),
        params: Vec::new(),
        resources: Vec::new(),
        inputs: Vec::new(),
        vertex: Vec::new(),
        pixel: Vec::new(),
        geometry: Vec::new(),
        tables: Vec::new(),
    };
    pkg.add_shader_entry(NewShaderEntry {
        vs_code: &minimal_vs(),
        ps_code: &minimal_ps(),
        layouts: [0x1111_1000, 0, 0, 0],
        effect,
        request_ids: &[0x1000_0001],
    })
    .expect("seed shader 0");
    let s0 = pkg.shaders[0];
    pkg.shaders.push(s0);
    pkg.upsert_request(0x2000_0002, 1).expect("req b");
    let path = dir.join("shared.spkg");
    let spkg = ShaderPackage {
        shader_version: effect.shader_version,
        data: PackageData::V36(pkg),
    };
    std::fs::write(&path, spkg.write(Layout::Pc).expect("write spkg")).expect("spkg writes");
    path
}

fn write_fo_mock_fxc(folder: &Path, name: &str, compiled_file: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let path = folder.join(format!("{name}.cmd"));
        let body = format!(
            "@echo off\r\nsetlocal enabledelayedexpansion\r\nset \"OUT=\"\r\n:loop\r\nif \"%~1\"==\"\" goto done\r\nif /i \"%~1\"==\"/Fo\" (\r\n  set \"OUT=%~2\"\r\n  shift\r\n)\r\nshift\r\ngoto loop\r\n:done\r\ncopy /y \"{}\" \"%OUT%\" >nul\r\n",
            compiled_file.display()
        );
        std::fs::write(&path, body).expect("mock fxc writes");
        path
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join(format!("{name}.sh"));
        let body = format!(
            "#!/bin/sh\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"/Fo\" ]; then OUT=\"$2\"; shift 2; continue; fi\n  shift\ndone\ncp \"{}\" \"$OUT\"\n",
            compiled_file.display()
        );
        std::fs::write(&path, body).expect("mock fxc writes");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

#[test]
fn shader_replace_fork_by_shader_isolates_and_rebuilds_params() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let mfx = write_effect(dir.path(), "root.mfx", &effect);
    let spkg = write_shared_spkg(dir.path(), &effect);
    let new_vs = dir.path().join("new.vso");
    let new_vs_bytes = alt_vs();
    std::fs::write(&new_vs, &new_vs_bytes).expect("vso");
    let out_spkg = dir.path().join("forked.spkg");

    let (res, stdout) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&new_vs),
        "--fork",
        "--shader",
        "0",
        "--effect",
        path_str(&mfx),
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(res.is_ok(), "{res:?}");
    assert!(
        stdout.contains("fork\tshader_index=0\tprogram_index=1\tstage=vs\tparams_rebuilt=true"),
        "{stdout}"
    );

    let read = ShaderPackage::read(&std::fs::read(&out_spkg).expect("read"), Layout::Pc)
        .expect("valid spkg");
    let pkg = read.package().expect("v36");
    assert_eq!(pkg.vertex.len(), 2);
    assert_eq!(pkg.vertex[1].code, new_vs_bytes);
    assert_eq!(pkg.shaders[0].pvs.0, 1);
    assert_eq!(pkg.shaders[1].pvs.0, 0);
    assert_ne!(pkg.shaders[0].params.0, pkg.shaders[1].params.0);
}

#[test]
fn shader_replace_fork_hlsl_by_request_id_isolates_sibling_request() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let mfx = write_effect(dir.path(), "root.mfx", &effect);
    let mut pkg = Package {
        buckets: vec![0; shader_package::TABLE_SIZE],
        shaders: Vec::new(),
        params: Vec::new(),
        resources: Vec::new(),
        inputs: Vec::new(),
        vertex: Vec::new(),
        pixel: Vec::new(),
        geometry: Vec::new(),
        tables: Vec::new(),
    };
    pkg.add_shader_entry(NewShaderEntry {
        vs_code: &minimal_vs(),
        ps_code: &minimal_ps(),
        layouts: [0x1111_1000, 0, 0, 0],
        effect: &effect,
        request_ids: &[0x1000_0001, 0x2000_0002],
    })
    .expect("seed");
    let spkg = dir.path().join("req.spkg");
    std::fs::write(
        &spkg,
        ShaderPackage {
            shader_version: effect.shader_version,
            data: PackageData::V36(pkg),
        }
        .write(Layout::Pc)
        .expect("write"),
    )
    .expect("spkg");

    let hlsl = dir.path().join("ps_edit.hlsl");
    std::fs::write(&hlsl, "float4 main() : COLOR0 { return 0; }\n").expect("hlsl");
    let compiled_ps = dir.path().join("compiled.pso");
    let ps_bytes = two_target_ps();
    std::fs::write(&compiled_ps, &ps_bytes).expect("pso");
    let fxc = write_fo_mock_fxc(dir.path(), "mock_fxc", &compiled_ps);
    let out_spkg = dir.path().join("fork_req.spkg");

    let (res, stdout) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "1",
        path_str(&hlsl),
        "--hlsl",
        "--force",
        "--fork",
        "--request-id",
        "0x20000002",
        "--effect",
        path_str(&mfx),
        "--fxc",
        path_str(&fxc),
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(res.is_ok(), "{res:?}");
    assert!(
        stdout.contains(
            "fork\tshader_index=1\tprogram_index=1\tstage=ps\tparams_rebuilt=true\ttable=updated("
        ),
        "{stdout}"
    );

    let read = ShaderPackage::read(&std::fs::read(&out_spkg).expect("read"), Layout::Pc)
        .expect("valid spkg");
    let out_pkg = read.package().expect("v36");
    assert_eq!(out_pkg.shader_index(0x1000_0001).expect("req a"), 0);
    assert_eq!(out_pkg.shader_index(0x2000_0002).expect("req b"), 1);
    assert_eq!(out_pkg.shaders[0].pps.0, 0);
    assert_eq!(out_pkg.shaders[1].pps.0, 1);
    assert_eq!(out_pkg.shaders[1].desc, 0x3);
    assert_eq!(out_pkg.pixel[1].code, ps_bytes);
}

#[test]
fn shader_replace_inplace_prints_share_note_and_validates_fork_flags() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let spkg = write_shared_spkg(dir.path(), &effect);
    let new_vs = dir.path().join("new.vso");
    std::fs::write(&new_vs, alt_vs()).expect("vso");
    let out_spkg = dir.path().join("inplace.spkg");

    let (res, stdout) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&new_vs),
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(res.is_ok(), "{res:?}");
    assert!(
        stdout.contains("note: program 0 (vs 0) is shared by 2 shaders (use --fork to isolate)"),
        "{stdout}"
    );

    let (missing_target, _) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&new_vs),
        "--fork",
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(
        matches!(&missing_target, Err(Failure::Refused(msg)) if msg.contains("--shader") && msg.contains("--request-id")),
        "{missing_target:?}"
    );

    let (ps4_refused, _) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&new_vs),
        "--fork",
        "--shader",
        "0",
        "--layout",
        "ps4",
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(
        matches!(&ps4_refused, Err(Failure::Refused(msg)) if msg.contains("pc layout")),
        "{ps4_refused:?}"
    );
}

#[test]
fn shader_replace_fork_refuses_program_target_mismatch() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let spkg = write_shared_spkg(dir.path(), &effect);
    let new_vs = dir.path().join("new.vso");
    std::fs::write(&new_vs, alt_vs()).expect("vso");

    let mut pkg = ShaderPackage::read(&std::fs::read(&spkg).expect("spkg"), Layout::Pc)
        .expect("read")
        .package()
        .expect("v36")
        .clone();
    pkg.vertex.push(Program {
        reserved: false,
        compiled: true,
        regcount: 2,
        crc: 0,
        code: alt_vs(),
    });
    pkg.shaders[1].pvs.0 = 1;
    let two_vs_spkg = dir.path().join("two_vs.spkg");
    std::fs::write(
        &two_vs_spkg,
        ShaderPackage {
            shader_version: effect.shader_version,
            data: PackageData::V36(pkg),
        }
        .write(Layout::Pc)
        .expect("write"),
    )
    .expect("two_vs");

    let out = dir.path().join("bad.spkg");
    let (stage_mismatch, _) = run_args(&[
        "shader",
        "replace",
        path_str(&two_vs_spkg),
        "1",
        path_str(&new_vs),
        "--fork",
        "--shader",
        "0",
        "-o",
        path_str(&out),
    ]);
    assert!(
        matches!(&stage_mismatch, Err(Failure::Refused(msg)) if msg.contains("shader 0 references vertex program 0, not program 1")),
        "{stage_mismatch:?}"
    );

    let (req_mismatch, _) = run_args(&[
        "shader",
        "replace",
        path_str(&two_vs_spkg),
        "1",
        path_str(&new_vs),
        "--fork",
        "--request-id",
        "0x10000001",
        "-o",
        path_str(&out),
    ]);
    assert!(
        matches!(&req_mismatch, Err(Failure::Refused(msg)) if msg.contains("resolves to shader 0") && msg.contains("not program 1")),
        "{req_mismatch:?}"
    );
}

#[rstest]
#[case::playout(true)]
#[case::layout_streams(false)]
fn shader_add_appends_shader_and_re_reads(#[case] use_playout: bool) {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let mfx = write_effect(dir.path(), "root.mfx", &effect);
    let spkg = write_shared_spkg(dir.path(), &effect);

    let vs_file = dir.path().join("add.vso");
    let ps_file = dir.path().join("add.pso");
    std::fs::write(&vs_file, alt_vs()).expect("vso");
    std::fs::write(&ps_file, two_target_ps()).expect("pso");
    let out_spkg = dir.path().join("added.spkg");

    let (res, stdout) = if use_playout {
        run_args(&[
            "shader",
            "add",
            path_str(&spkg),
            "--vs",
            path_str(&vs_file),
            "--ps",
            path_str(&ps_file),
            "--effect",
            path_str(&mfx),
            "--playout",
            "0",
            "--request-id",
            "0x30000003",
            "-o",
            path_str(&out_spkg),
        ])
    } else {
        run_args(&[
            "shader",
            "add",
            path_str(&spkg),
            "--vs",
            path_str(&vs_file),
            "--ps",
            path_str(&ps_file),
            "--effect",
            path_str(&mfx),
            "--layout-streams",
            "IA_Mesh",
            "-o",
            path_str(&out_spkg),
        ])
    };
    assert!(res.is_ok(), "{res:?}");
    assert!(stdout.contains("shader_index\t2\n"), "{stdout}");
    assert!(stdout.contains("vs_index\t1\n"), "{stdout}");
    assert!(stdout.contains("ps_index\t1\n"), "{stdout}");

    let read = ShaderPackage::read(&std::fs::read(&out_spkg).expect("read"), Layout::Pc)
        .expect("valid spkg");
    let pkg = read.package().expect("v36");
    assert_eq!(pkg.shaders.len(), 3);
    assert_eq!(pkg.shaders[2].pvs.0, 1);
    assert_eq!(pkg.shaders[2].pps.0, 1);
    assert_eq!(pkg.shaders[2].desc, 0x3);
    if use_playout {
        assert_eq!(pkg.shaders[2].playout.0, 0);
        assert_eq!(pkg.shader(0x3000_0003).expect("req"), &pkg.shaders[2]);
        assert!(
            stdout.contains("request_id\t0x0000000030000003\tinserted("),
            "{stdout}"
        );
    } else {
        assert_eq!(pkg.shaders[2].playout.0, 1);
        assert_eq!(
            pkg.inputs[1].layouts[0],
            object_id(b"IA_Mesh") << HANDLE_ID_SHIFT
        );
        assert!(stdout.contains("request_id\tnone\n"), "{stdout}");
    }
}

#[test]
fn shader_add_hlsl_and_refusals() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let mfx = write_effect(dir.path(), "root.mfx", &effect);
    let spkg = write_shared_spkg(dir.path(), &effect);

    let vs_hlsl = dir.path().join("vs.hlsl");
    let ps_hlsl = dir.path().join("ps.hlsl");
    std::fs::write(&vs_hlsl, "float4 main() : POSITION { return 0; }\n").expect("vs hlsl");
    std::fs::write(&ps_hlsl, "float4 main() : COLOR0 { return 0; }\n").expect("ps hlsl");
    let vs_bin = dir.path().join("compiled.vso");
    std::fs::write(&vs_bin, alt_vs()).expect("vso");
    let fxc = write_fo_mock_fxc(dir.path(), "mock_fxc", &vs_bin);
    let out_spkg = dir.path().join("bad.spkg");

    let (bad_stream, _) = run_args(&[
        "shader",
        "add",
        path_str(&spkg),
        "--vs",
        path_str(&vs_bin),
        "--ps",
        path_str(&vs_bin),
        "--effect",
        path_str(&mfx),
        "--layout-streams",
        "IA_DoesNotExist",
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(
        matches!(&bad_stream, Err(Failure::Refused(msg)) if msg.contains("IA_DoesNotExist")),
        "{bad_stream:?}"
    );

    let (no_layout, _) = run_args(&[
        "shader",
        "add",
        path_str(&spkg),
        "--vs",
        path_str(&vs_bin),
        "--ps",
        path_str(&vs_bin),
        "--effect",
        path_str(&mfx),
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(
        matches!(&no_layout, Err(Failure::Refused(msg)) if msg.contains("--layout-streams")),
        "{no_layout:?}"
    );

    let (hlsl_stage_err, _) = run_args(&[
        "shader",
        "add",
        path_str(&spkg),
        "--vs",
        path_str(&vs_hlsl),
        "--ps",
        path_str(&ps_hlsl),
        "--effect",
        path_str(&mfx),
        "--playout",
        "0",
        "--hlsl",
        "--fxc",
        path_str(&fxc),
        "-o",
        path_str(&out_spkg),
    ]);
    assert!(
        matches!(&hlsl_stage_err, Err(Failure::Refused(msg)) if msg.contains("stage mismatch")),
        "{hlsl_stage_err:?}"
    );
}
