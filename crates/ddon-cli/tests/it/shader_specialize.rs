//! Specialization matching tests for `shader programs --package`.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::Resource;
use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, Sequence, Shader as EffectFile, Statement, TECHNIQUE, Technique, TechniquePass,
    ValueType, Variable, object_id,
};
use ddon_client::shader_package::{self, Package, PackageData, Program, Shader, ShaderPackage};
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

fn tokens(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn scalar_ret() -> Variable {
    Variable {
        name: Some(Text::from("ret")),
        attr: 0,
        ctype: 3,
        size: 1,
        type_info: 1 | (4 << 4) | (1 << 8) | (1 << 20),
        sname: Some(Text::from("SV_Target")),
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn fn_obj(name: &str, hash: u32, body: FunctionBody, depends: Vec<u16>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: FUNCTION,
        attr: 0,
        sindex: 0,
        index: 0,
        hash,
        body: ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute::default(),
            tessellation: 0,
            body,
            objects: Vec::new(),
            depends,
            annotations: Vec::new(),
        })),
    }
}

fn specialized_effect_file(folder: &Path) -> PathBuf {
    let handle = |name: &str, idx: u32| (object_id(name.as_bytes()) << HANDLE_ID_SHIFT) | idx;
    let block = |stmts| Statement::Block {
        attribute: Attribute::default(),
        statements: stmts,
    };
    let slot_body = FunctionBody {
        arguments: 0,
        ret: scalar_ret(),
        locals: Vec::new(),
        immediates: vec![0; 4],
        statement: Some(block(vec![Statement::Return(Some(Expression_zero()))])),
    };
    let alt_body = FunctionBody {
        arguments: 0,
        ret: scalar_ret(),
        locals: Vec::new(),
        immediates: vec![0x3f80_0000; 4],
        statement: Some(block(vec![Statement::Return(Some(Expression_one()))])),
    };
    let ps_body = FunctionBody {
        arguments: 0,
        ret: scalar_ret(),
        locals: Vec::new(),
        immediates: Vec::new(),
        statement: Some(block(vec![Statement::Return(Some(
            ddon_client::shader::Expression {
                sequences: vec![Sequence::Function {
                    arguments: 0,
                    function: 1,
                }],
            },
        ))])),
    };
    let ps_handle = handle("PS_Entry", 3);
    let tech = Object {
        name: Some(Text::from("TTest")),
        sname: None,
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 4,
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes: vec![TechniquePass {
                name: Some(Text::from("P0")),
                pass: Pass {
                    ps_handle,
                    ..Pass::default()
                },
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    };
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(fn_obj("FSlot", handle("FSlot", 1), slot_body, Vec::new())),
            Some(fn_obj(
                "FSlotAlt",
                handle("FSlotAlt", 2),
                alt_body,
                Vec::new(),
            )),
            Some(fn_obj("PS_Entry", ps_handle, ps_body, vec![1])),
            Some(tech),
        ],
        string_pool: vec![Text::from("__head")],
        fill: 0,
    };
    let path = folder.join("spec.mfx");
    let bytes = EffectFile::V33(effect).write(Layout::Pc).expect("writes");
    std::fs::write(&path, bytes).expect("writes mfx");
    path
}

#[expect(non_snake_case, reason = "local helper matching zero immediate")]
fn Expression_zero() -> ddon_client::shader::Expression {
    ddon_client::shader::Expression {
        sequences: vec![Sequence::Immediate {
            value: ValueType {
                class: 3,
                data: 1,
                cols: 4,
                rows: 1,
            },
            offset: 0,
        }],
    }
}

#[expect(non_snake_case, reason = "local helper matching one immediate")]
fn Expression_one() -> ddon_client::shader::Expression {
    ddon_client::shader::Expression {
        sequences: vec![Sequence::Immediate {
            value: ValueType {
                class: 3,
                data: 1,
                cols: 4,
                rows: 1,
            },
            offset: 0,
        }],
    }
}

fn write_specializing_mock_fxc(
    folder: &Path,
    default_pso: &Path,
    specialized_pso: &Path,
) -> PathBuf {
    #[cfg(windows)]
    {
        let path = folder.join("spec_fxc.cmd");
        let body = format!(
            "@echo off\r\n\
             findstr /C:\"FSlotAlt()\" \"%~9\" >nul 2>&1\r\n\
             if errorlevel 1 (\r\n\
               copy /y \"{}\" \"%~8\" >nul\r\n\
             ) else (\r\n\
               copy /y \"{}\" \"%~8\" >nul\r\n\
             )\r\n",
            default_pso.display(),
            specialized_pso.display()
        );
        std::fs::write(&path, body).expect("mock fxc writes");
        path
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join("spec_fxc.sh");
        let body = format!(
            "#!/bin/sh\n\
             if grep -q 'FSlotAlt()' \"$9\"; then\n\
               cp \"{}\" \"$8\"\n\
             else\n\
               cp \"{}\" \"$8\"\n\
             fi\n",
            specialized_pso.display(),
            default_pso.display()
        );
        std::fs::write(&path, body).expect("mock fxc writes");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

#[test]
fn programs_specialize_function_slot_to_match_package() {
    let folder = TempDir::new().expect("tempdir");
    let effect_path = specialized_effect_file(folder.path());
    // Default compiles to `mov oC0, v0`; specialized compiles to `mov oC0, c0` (in package).
    let default_bytes = tokens(&[
        0xffff_0300,
        0x0200_0001,
        0x800f_0800,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    let spec_bytes = tokens(&[
        0xffff_0300,
        0x0200_0001,
        0x800f_0800,
        0xa0e4_0000,
        0x0000_ffff,
    ]);
    let default_pso = folder.path().join("default.pso");
    let spec_pso = folder.path().join("spec.pso");
    std::fs::write(&default_pso, &default_bytes).expect("default pso");
    std::fs::write(&spec_pso, &spec_bytes).expect("spec pso");

    let pkg = ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets: vec![0; shader_package::TABLE_SIZE],
            shaders: vec![Shader::default()],
            params: vec![0x0606_0606],
            resources: vec![0x170],
            inputs: Vec::new(),
            vertex: Vec::new(),
            pixel: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: spec_bytes,
            }],
            geometry: Vec::new(),
            tables: Vec::new(),
        }),
    };
    let pkg_path = folder.path().join("in.spkg");
    std::fs::write(&pkg_path, pkg.write(Layout::Pc).expect("pkg writes")).expect("writes");
    let fxc = write_specializing_mock_fxc(folder.path(), &default_pso, &spec_pso);
    let out = folder.path().join("programs");
    let (result, printed) = run_args(&[
        "shader",
        "programs",
        effect_path.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
        "--fxc",
        fxc.to_str().expect("utf8"),
        "--package",
        pkg_path.to_str().expect("utf8"),
    ]);
    assert!(result.is_ok(), "{result:?}: {printed}");
    assert!(printed.contains("compiled\t1 of 1"), "{printed}");
    assert!(
        printed.contains("byte-identical\t1 programs, 1 of 1 package programs"),
        "{printed}"
    );
    let written_hlsl =
        std::fs::read_to_string(out.join("0003_ps.hlsl")).expect("written specialized hlsl");
    assert!(written_hlsl.contains("FSlotAlt()"), "{written_hlsl}");
}
