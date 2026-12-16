//! `shader hlsl --effect`: optional `.mfx` comment enrichment and bytecode invariance.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::shader::{
    CBUFFER, ConstantBuffer, Effect, HANDLE_ID_SHIFT, INPUTLAYOUT, InputElement, InputLayout,
    Object, ObjectBody, Shader as EffectFile, Variable, object_id,
};
use ddon_client::shader_package::{
    self, Package, PackageData, Program, Shader, ShaderInput, ShaderPackage,
};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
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

fn ctab_one_float4(name: &str, index: u16) -> Vec<u32> {
    let mut table = Vec::new();
    let header_size = 28u32;
    let info_size = 20u32;
    let type_info_size = 12u32;
    let infos_at = header_size;
    let types_at = infos_at + info_size;
    let name_offset = types_at + type_info_size;
    let mut strings = Vec::new();
    strings.extend_from_slice(name.as_bytes());
    strings.push(0);
    let target_offset = name_offset + u32::try_from(strings.len()).expect("small");
    strings.extend_from_slice(b"vs_3_0\0");
    let creator_offset = name_offset + u32::try_from(strings.len()).expect("small");
    strings.extend_from_slice(b"test\0");
    while (strings.len() % 4) != 0 {
        strings.push(0);
    }

    for word in [
        header_size,
        creator_offset,
        0xfffe_0300,
        1,
        infos_at,
        0,
        target_offset,
    ] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    table.extend_from_slice(&name_offset.to_le_bytes());
    for half in [2u16, index, 1, 0] {
        table.extend_from_slice(&half.to_le_bytes());
    }
    table.extend_from_slice(&types_at.to_le_bytes());
    table.extend_from_slice(&0u32.to_le_bytes());
    for half in [1u16, 3, 1, 4, 1, 0] {
        table.extend_from_slice(&half.to_le_bytes());
    }
    table.extend_from_slice(&strings);

    let payload_words = u32::try_from(table.len() / 4 + 1).expect("small");
    let mut words = vec![0xfffe | (payload_words << 16), u32::from_le_bytes(*b"CTAB")];
    for chunk in table.as_chunks::<4>().0 {
        words.push(u32::from_le_bytes(*chunk));
    }
    words
}

/// A `vs_3_0` program reading `CBViewProjection__packed4` (`c0`) and `v0 : POSITION0`.
fn vertex_program() -> Vec<u8> {
    let mut words = vec![0xfffe_0300];
    words.extend(ctab_one_float4("CBViewProjection__packed4", 0));
    // dcl_position v0; dcl_position o0; add o0, c0, v0; end
    words.extend([
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        0x0300_0002,
        0xe00f_0000,
        0xa0e4_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn synthetic_effect() -> (Effect, u32) {
    let layout_name = "IATestPos";
    let layout_handle = object_id(layout_name.as_bytes()) << HANDLE_ID_SHIFT;
    let effect = Effect {
        shader_version: 0x4363_cdf4,
        objects: vec![
            Some(Object {
                name: Some(Text::from(layout_name)),
                sname: Some(Text::from("__InputLayout")),
                kind: INPUTLAYOUT,
                attr: 66,
                sindex: 0,
                index: 0,
                hash: 1,
                body: ObjectBody::InputLayout(InputLayout {
                    stride: 16,
                    elements: vec![InputElement {
                        sname: Some(Text::from("Position")),
                        sindex: 0,
                        format: 1,
                        count: 3,
                        start: 0,
                        offset: 0,
                        instance: false,
                    }],
                }),
            }),
            Some(Object {
                name: Some(Text::from("CBViewProjection")),
                sname: None,
                kind: CBUFFER,
                attr: 0,
                sindex: 0,
                index: 1,
                hash: 2,
                body: ObjectBody::ConstantBuffer(ConstantBuffer {
                    id: 1,
                    variables: vec![Variable {
                        name: Some(Text::from("vCameraDir")),
                        attr: 0x8000,
                        ctype: 3,
                        size: 1,
                        type_info: 0x0010_0031,
                        sname: None,
                        sindex: 0,
                        offset: 16,
                        svalue: 0,
                        annotations: Vec::new(),
                        initial_values: None,
                    }],
                    initial_values: Vec::new(),
                }),
            }),
        ],
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    (effect, layout_handle)
}

fn build_test_package(layout_handle: u32) -> ShaderPackage {
    let shader_record = Shader {
        pvs: ddon_client::core::Word(0),
        playout: ddon_client::core::Word(0),
        ..Default::default()
    };

    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets: vec![0; shader_package::TABLE_SIZE],
            shaders: vec![shader_record],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: vec![ShaderInput {
                layouts: [layout_handle, 0, 0, 0],
                crc: 0,
            }],
            vertex: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: vertex_program(),
            }],
            pixel: Vec::new(),
            geometry: Vec::new(),
            tables: Vec::new(),
        }),
    }
}

#[test]
fn shader_hlsl_with_effect_annotates_packed_constants_and_inputs_without_changing_bytecode() {
    let folder = TempDir::new().expect("temporary folder");
    let (effect, layout_handle) = synthetic_effect();
    let package = build_test_package(layout_handle);

    let spkg_path = folder.path().join("test.spkg");
    let mfx_path = folder.path().join("test.mfx");
    std::fs::write(&spkg_path, package.write(Layout::Pc).expect("spkg writes"))
        .expect("write spkg");
    std::fs::write(
        &mfx_path,
        EffectFile::V33(effect)
            .write(Layout::Pc)
            .expect("mfx writes"),
    )
    .expect("write mfx");

    let out_plain = folder.path().join("plain");
    let out_effect = folder.path().join("effect");
    let fxc = std::env::var_os("DDON_FXC")
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    let fxc_arg = fxc
        .clone()
        .unwrap_or_else(|| folder.path().join("no-fxc.exe"));

    let (res_plain, _) = run_args(&[
        "shader",
        "hlsl",
        spkg_path.to_str().expect("UTF-8"),
        "--out",
        out_plain.to_str().expect("UTF-8"),
        "--fxc",
        fxc_arg.to_str().expect("UTF-8"),
    ]);
    assert!(res_plain.is_ok(), "{res_plain:?}");

    let (res_effect, _) = run_args(&[
        "shader",
        "hlsl",
        spkg_path.to_str().expect("UTF-8"),
        "--out",
        out_effect.to_str().expect("UTF-8"),
        "--effect",
        mfx_path.to_str().expect("UTF-8"),
        "--fxc",
        fxc_arg.to_str().expect("UTF-8"),
    ]);
    assert!(res_effect.is_ok(), "{res_effect:?}");

    let hlsl_file = "0000_vs_00000000.hlsl";
    let plain_text = std::fs::read_to_string(out_plain.join(hlsl_file)).expect("plain hlsl");
    let effect_text = std::fs::read_to_string(out_effect.join(hlsl_file)).expect("effect hlsl");
    assert_ne!(plain_text, effect_text);
    assert!(
        effect_text.contains(
            "float4 CBViewProjection__packed4 : register(c0); // .xyz=vCameraDir (float3)\n"
        ),
        "{effect_text}"
    );
    assert!(
        effect_text.contains(
            "// inputs:\n//   v0 (POSITION0): format=F32x3, offset=0, stride=16, instance=false\nvoid main("
        ),
        "{effect_text}"
    );

    let plain_listing: serde_json::Value = serde_json::from_slice(
        &std::fs::read(out_plain.join("hlsl.json")).expect("plain hlsl.json"),
    )
    .expect("JSON");
    let effect_listing: serde_json::Value = serde_json::from_slice(
        &std::fs::read(out_effect.join("hlsl.json")).expect("effect hlsl.json"),
    )
    .expect("JSON");
    assert_eq!(plain_listing, effect_listing);
    if fxc.is_some() {
        assert_eq!(effect_listing[0]["verdict"], "instruction_identical");
    }
}

#[test]
fn shader_hlsl_with_missing_effect_is_refused() {
    let folder = TempDir::new().expect("temporary folder");
    let spkg_path = folder.path().join("test.spkg");
    let package = ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets: vec![0; shader_package::TABLE_SIZE],
            shaders: Vec::new(),
            params: Vec::new(),
            resources: Vec::new(),
            inputs: Vec::new(),
            vertex: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: vertex_program(),
            }],
            pixel: Vec::new(),
            geometry: Vec::new(),
            tables: Vec::new(),
        }),
    };
    std::fs::write(&spkg_path, package.write(Layout::Pc).expect("spkg writes"))
        .expect("write spkg");

    let missing_mfx = folder.path().join("missing.mfx");
    let out_dir = folder.path().join("out");
    let (res, _) = run_args(&[
        "shader",
        "hlsl",
        spkg_path.to_str().expect("UTF-8"),
        "--out",
        out_dir.to_str().expect("UTF-8"),
        "--effect",
        missing_mfx.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_err());
}
