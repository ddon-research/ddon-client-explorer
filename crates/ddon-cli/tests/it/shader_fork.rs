//! Integration tests for binary `shader replace --fork` L1 ABI verification and refusals.

use super::shader_author::{minimal_ps, path_str, run_args, test_effect, write_shared_spkg};
use ddon_cli::Failure;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader_package::ShaderPackage;
use tempfile::TempDir;

fn vs_abi_mismatch() -> Vec<u8> {
    let words = [
        0xfffe_0300_u32,
        0x0200_001f, // dcl v0 (missing dcl o0 -> L1 ABI diff vs minimal_vs)
        0x8000_0000,
        0x900f_0000,
        0x0200_0001, // mov o0, c0
        0xe00f_0000,
        0xa0e4_0000,
        0x0000_ffff,
    ];
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn shader_replace_binary_fork_verifies_l1_abi_and_allows_force() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let spkg = write_shared_spkg(dir.path(), &effect);

    let bad_vs = dir.path().join("abi_mismatch.vso");
    let bad_vs_bytes = vs_abi_mismatch();
    std::fs::write(&bad_vs, &bad_vs_bytes).expect("vso");
    let refused_out = dir.path().join("refused.spkg");

    let (refused, _) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&bad_vs),
        "--fork",
        "--shader",
        "0",
        "-o",
        path_str(&refused_out),
    ]);
    assert!(
        matches!(
            &refused,
            Err(Failure::Refused(msg))
                if msg.contains("L1 ABI verification failed")
                    && msg.contains("missing dcl")
                    && msg.contains("--force")
        ),
        "{refused:?}"
    );
    assert!(!refused_out.exists());

    let forced_out = dir.path().join("forced.spkg");
    let (forced, stdout) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&bad_vs),
        "--fork",
        "--shader",
        "0",
        "--force",
        "-o",
        path_str(&forced_out),
    ]);
    assert!(forced.is_ok(), "{forced:?}");
    assert!(stdout.contains("l1\tabi\tfail"), "{stdout}");
    assert!(
        stdout.contains("fork\tshader_index=0\tprogram_index=1\tstage=vs"),
        "{stdout}"
    );

    let read = ShaderPackage::read(&std::fs::read(&forced_out).expect("read"), Layout::Pc)
        .expect("valid spkg");
    let pkg = read.package().expect("v36");
    assert_eq!(pkg.vertex.len(), 2);
    assert_eq!(pkg.vertex[1].code, bad_vs_bytes);
    assert_eq!(pkg.shaders[0].pvs.0, 1);
    assert_eq!(pkg.shaders[1].pvs.0, 0);
}

#[test]
fn shader_replace_binary_fork_refuses_wrong_stage_and_hlsl_text() {
    let dir = TempDir::new().expect("temp");
    let effect = test_effect();
    let spkg = write_shared_spkg(dir.path(), &effect);
    let refused_out = dir.path().join("refused.spkg");

    // Wrong stage must still be refused even when --force is passed.
    let ps_bin = dir.path().join("wrong_stage.pso");
    std::fs::write(&ps_bin, minimal_ps()).expect("pso");
    let (stage_err, _) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&ps_bin),
        "--fork",
        "--shader",
        "0",
        "--force",
        "-o",
        path_str(&refused_out),
    ]);
    assert!(
        matches!(
            &stage_err,
            Err(Failure::Refused(msg)) if msg.contains("stage mismatch")
        ),
        "{stage_err:?}"
    );

    // Probable HLSL text without .hlsl extension must still suggest --hlsl.
    let hlsl_txt = dir.path().join("source.bin");
    std::fs::write(&hlsl_txt, "float4 main() : POSITION { return 0; }\n").expect("txt");
    let (text_err, _) = run_args(&[
        "shader",
        "replace",
        path_str(&spkg),
        "0",
        path_str(&hlsl_txt),
        "--fork",
        "--shader",
        "0",
        "-o",
        path_str(&refused_out),
    ]);
    assert!(
        matches!(
            &text_err,
            Err(Failure::Refused(msg)) if msg.contains("input looks like HLSL text") && msg.contains("--hlsl")
        ),
        "{text_err:?}"
    );
}
