//! Integration tests for `shader mfx {inspect, export-json, import-json}`.
#![expect(
    clippy::expect_used,
    reason = "test fixtures and helpers fail through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::shader::{
    CBUFFER, ConstantBuffer, Effect, Kept, Object, ObjectBody, Shader as MfxShader, TEXTURE,
    Texture, Variable,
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

fn path_str(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

fn mfx_text(s: &str) -> Text {
    Text::from(s.as_bytes())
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

fn test_effect() -> Effect {
    Effect {
        shader_version: 0x4363_cdf4,
        objects: vec![
            Some(obj(
                "$Globals",
                CBUFFER,
                0,
                ObjectBody::ConstantBuffer(ConstantBuffer {
                    id: 0,
                    variables: vec![Variable {
                        name: Some(mfx_text("gWorld")),
                        attr: 0,
                        ctype: 3,
                        size: 4,
                        type_info: 0,
                        sname: None,
                        sindex: 0,
                        offset: 0,
                        svalue: 0,
                        annotations: Vec::new(),
                        initial_values: None,
                    }],
                    initial_values: Vec::new(),
                }),
            )),
            Some(obj(
                "tAlbedo",
                TEXTURE,
                1,
                ObjectBody::Texture(Texture {
                    ttype: 2,
                    bits: 2,
                    values: [0.0; 4],
                    annotations: Vec::new(),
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

#[test]
fn shader_mfx_inspect_and_full_json_round_trip() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let mfx = write_effect(dir.path(), "root.mfx", &effect);

    let (res_inspect, out_inspect) = run_args(&[
        "shader",
        "mfx",
        "inspect",
        path_str(&mfx),
        "--kind",
        "cbuffer",
        "--name",
        "glob",
    ]);
    assert!(res_inspect.is_ok(), "{res_inspect:?}");
    assert!(out_inspect.contains("matched=1\n"), "{out_inspect}");
    assert!(out_inspect.contains("CBUFFER\t"), "{out_inspect}");
    assert!(
        out_inspect.contains("$Globals\tvars=1 words=0"),
        "{out_inspect}"
    );

    let full_json = dir.path().join("full.json");
    let (res_exp, _) = run_args(&[
        "shader",
        "mfx",
        "export-json",
        path_str(&mfx),
        "-o",
        path_str(&full_json),
    ]);
    assert!(res_exp.is_ok(), "{res_exp:?}");
    let round_mfx = dir.path().join("round.mfx");
    let (res_imp, _) = run_args(&[
        "shader",
        "mfx",
        "import-json",
        path_str(&mfx),
        path_str(&full_json),
        "-o",
        path_str(&round_mfx),
    ]);
    assert!(res_imp.is_ok(), "{res_imp:?}");
    let read_orig = MfxShader::read(&std::fs::read(&mfx).expect("read orig"), Layout::Pc)
        .expect("valid orig mfx");
    let read_round = MfxShader::read(&std::fs::read(&round_mfx).expect("read"), Layout::Pc)
        .expect("valid round-trip mfx");
    assert_eq!(read_round, read_orig);
}

#[test]
fn shader_mfx_single_object_patch() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let mfx = write_effect(dir.path(), "root.mfx", &effect);

    let obj_json = dir.path().join("tex.json");
    let (res_obj_exp, _) = run_args(&[
        "shader",
        "mfx",
        "export-json",
        path_str(&mfx),
        "--object",
        "tAlbedo",
        "-o",
        path_str(&obj_json),
    ]);
    assert!(res_obj_exp.is_ok(), "{res_obj_exp:?}");
    let mut val: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&obj_json).expect("json")).expect("parse");
    val["body"]["texture"]["ttype"] = serde_json::json!(6);
    std::fs::write(&obj_json, serde_json::to_vec_pretty(&val).expect("ser")).expect("write");

    let patched_mfx = dir.path().join("patched.mfx");
    let (res_obj_imp, out_patch) = run_args(&[
        "shader",
        "mfx",
        "import-json",
        path_str(&mfx),
        path_str(&obj_json),
        "-o",
        path_str(&patched_mfx),
    ]);
    assert!(res_obj_imp.is_ok(), "{res_obj_imp:?}");
    assert!(out_patch.contains("patched object 1"), "{out_patch}");
    let patched = MfxShader::read(&std::fs::read(&patched_mfx).expect("read"), Layout::Pc)
        .expect("valid patched mfx");
    let patched_tex = &patched
        .effect()
        .expect("v33")
        .object(1)
        .expect("obj 1")
        .body;
    assert!(
        matches!(patched_tex, ObjectBody::Texture(t) if t.ttype == 6),
        "{patched_tex:?}"
    );
}

#[test]
fn shader_mfx_kept_refusal() {
    let dir = TempDir::new().expect("temp");
    let mut effect = test_effect();
    let mfx = write_effect(dir.path(), "root.mfx", &effect);
    let full_json = dir.path().join("full.json");
    let (res_full, _) = run_args(&[
        "shader",
        "mfx",
        "export-json",
        path_str(&mfx),
        "-o",
        path_str(&full_json),
    ]);
    assert!(res_full.is_ok(), "{res_full:?}");

    effect.objects.push(Some(obj(
        "StreamObj",
        11,
        2,
        ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes: vec![1, 2, 3, 4],
        }),
    )));
    let kept_mfx = dir.path().join("kept.mfx");
    let base_len = std::fs::metadata(&mfx).expect("meta").len();
    let last_idx = effect.objects.len() - 1;
    let mut written = None;
    for candidate in 0..=(base_len + 128) {
        if let Some(Some(slot)) = effect.objects.get_mut(last_idx)
            && let ObjectBody::Kept(ref mut kept) = slot.body
        {
            kept.at = candidate;
        }
        if let Ok(bytes) = MfxShader::V33(effect.clone()).write(Layout::Pc) {
            written = Some(bytes);
            break;
        }
    }
    std::fs::write(&kept_mfx, written.expect("kept offset")).expect("kept mfx writes");

    let (refuse_exp, _) = run_args(&[
        "shader",
        "mfx",
        "export-json",
        path_str(&kept_mfx),
        "-o",
        path_str(&dir.path().join("kept.json")),
    ]);
    assert!(
        matches!(&refuse_exp, Err(Failure::Refused(msg)) if msg.contains("kept as opaque bytes")),
        "{refuse_exp:?}"
    );
    let (refuse_imp, _) = run_args(&[
        "shader",
        "mfx",
        "import-json",
        path_str(&kept_mfx),
        path_str(&full_json),
        "-o",
        path_str(&dir.path().join("kept_out.mfx")),
    ]);
    assert!(
        matches!(&refuse_imp, Err(Failure::Refused(msg)) if msg.contains("kept as opaque bytes")),
        "{refuse_imp:?}"
    );
}

#[test]
fn shader_mfx_rejects_ambiguous_export_and_uses_index_on_import() {
    let dir = TempDir::new().expect("temp");
    let mut effect = test_effect();
    // Slot 1 is tAlbedo (TEXTURE, index 1). Add slot 2 with same name & kind, distinct index 2.
    effect.objects.push(Some(obj(
        "tAlbedo",
        TEXTURE,
        2,
        ObjectBody::Texture(Texture {
            ttype: 3,
            bits: 2,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    )));
    let distinct_mfx = write_effect(dir.path(), "distinct.mfx", &effect);

    // Case-insensitive duplicate name export must refuse with ambiguity details.
    let (amb_exp, _) = run_args(&[
        "shader",
        "mfx",
        "export-json",
        path_str(&distinct_mfx),
        "--object",
        "talbedo",
        "-o",
        path_str(&dir.path().join("amb.json")),
    ]);
    assert!(
        matches!(
            &amb_exp,
            Err(Failure::Refused(msg))
                if msg.contains("ambiguous")
                    && msg.contains("2 matches")
                    && msg.contains("1 (TEXTURE")
                    && msg.contains("2 (TEXTURE")
                    && msg.contains("numeric object index")
        ),
        "{amb_exp:?}"
    );

    // Selecting slot 2 numerically succeeds and imports back onto slot 2 (not slot 1).
    let slot2_json = dir.path().join("slot2.json");
    let (exp_slot2, _) = run_args(&[
        "shader",
        "mfx",
        "export-json",
        path_str(&distinct_mfx),
        "--object",
        "2",
        "-o",
        path_str(&slot2_json),
    ]);
    assert!(exp_slot2.is_ok(), "{exp_slot2:?}");
    let mut val: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&slot2_json).expect("json")).expect("parse");
    val["body"]["texture"]["ttype"] = serde_json::json!(7);
    std::fs::write(&slot2_json, serde_json::to_vec_pretty(&val).expect("ser")).expect("write");

    let patched_mfx = dir.path().join("patched_slot2.mfx");
    let (imp_slot2, out_slot2) = run_args(&[
        "shader",
        "mfx",
        "import-json",
        path_str(&distinct_mfx),
        path_str(&slot2_json),
        "-o",
        path_str(&patched_mfx),
    ]);
    assert!(imp_slot2.is_ok(), "{imp_slot2:?}");
    assert!(out_slot2.contains("patched object 2"), "{out_slot2}");
    let patched = MfxShader::read(&std::fs::read(&patched_mfx).expect("read"), Layout::Pc)
        .expect("valid patched mfx");
    let patched_eff = patched.effect().expect("v33");
    assert!(
        matches!(
            patched_eff.object(1).expect("slot 1").body,
            ObjectBody::Texture(ref t) if t.ttype == 2
        ),
        "slot 1 should stay untouched"
    );
    assert!(
        matches!(
            patched_eff.object(2).expect("slot 2").body,
            ObjectBody::Texture(ref t) if t.ttype == 7
        ),
        "slot 2 should be patched"
    );
}

#[test]
fn shader_mfx_refuses_ambiguous_import_when_index_collides() {
    let dir = TempDir::new().expect("temp");
    let mut effect = test_effect();
    // Both slot 1 and slot 2 share (name="tAlbedo", kind=TEXTURE, index=1).
    effect.objects.push(Some(obj(
        "tAlbedo",
        TEXTURE,
        1,
        ObjectBody::Texture(Texture {
            ttype: 3,
            bits: 2,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    )));
    let same_idx_mfx = write_effect(dir.path(), "same_idx.mfx", &effect);
    let dup_json = dir.path().join("dup.json");
    let (exp_dup, _) = run_args(&[
        "shader",
        "mfx",
        "export-json",
        path_str(&same_idx_mfx),
        "--object",
        "2",
        "-o",
        path_str(&dup_json),
    ]);
    assert!(exp_dup.is_ok(), "{exp_dup:?}");
    let out_mfx = dir.path().join("should_not_exist.mfx");
    let (imp_amb, _) = run_args(&[
        "shader",
        "mfx",
        "import-json",
        path_str(&same_idx_mfx),
        path_str(&dup_json),
        "-o",
        path_str(&out_mfx),
    ]);
    assert!(
        matches!(
            &imp_amb,
            Err(Failure::Refused(msg))
                if msg.contains("ambiguous") && msg.contains("1, 2")
        ),
        "{imp_amb:?}"
    );
    assert!(!out_mfx.exists());
}
