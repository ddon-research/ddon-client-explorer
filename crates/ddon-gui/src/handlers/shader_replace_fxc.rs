//! External `fxc.exe` discovery, subprocess execution, and SM3 L1–L3 verification helper
//! for the GUI HLSL replacement workflow (`handlers::shader_replace`).

use super::shader_replace::{CompileTargetTag, VerificationPreview};
use ddon_client::shader_package::sm3::replace::{compile_target_of, verify_replacement};
use ddon_client_fs::fxc::{FxcError, FxcRunner};
use std::path::{Path, PathBuf};

/// Discovers `fxc.exe` via `DDON_FXC`, `PATH`, Windows SDK `10.0.*/x64/fxc.exe`, or DirectX SDK
/// (June 2010).
///
/// Returns `Ok(None)` when no `fxc.exe` installation is found, and `Err` when `DDON_FXC` is set
/// to a path that does not name an existing file.
///
/// # Errors
///
/// Returns an explanatory error if `DDON_FXC` points to a missing or non-file path.
pub fn discover_fxc_path() -> Result<Option<PathBuf>, String> {
    match FxcRunner::discover() {
        Ok(runner) => Ok(Some(runner.into_path())),
        Err(FxcError::NotFound) => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

/// Compiles `hlsl_source` against `original` program bytes using `fxc_path` (or
/// auto-discovery when `None`) and returns an L1–L3 [`VerificationPreview`].
///
/// # Errors
///
/// Returns an explanatory error if `fxc` is missing, compilation fails, or SM3 verification
/// cannot run.
pub fn compile_and_verify_hlsl(
    program_index: usize,
    original: &[u8],
    hlsl_source: &str,
    entry: &str,
    fxc_path: Option<&Path>,
) -> Result<VerificationPreview, String> {
    let target_info = compile_target_of(original)
        .map_err(|err| format!("program #{program_index} is not an SM3 token stream: {err}"))?;
    let runner = match fxc_path {
        Some(path) => FxcRunner::from_path(path).map_err(|err| err.to_string())?,
        None => FxcRunner::discover().map_err(|err| err.to_string())?,
    };
    let compiled_bytes = runner
        .compile_source(
            hlsl_source,
            &target_info.target,
            entry,
            &target_info.fxc_flags,
        )
        .map_err(|err| match err {
            FxcError::Failed { log, summary } => {
                if log.is_empty() {
                    summary
                } else {
                    log
                }
            }
            other => other.to_string(),
        })?;
    let report = verify_replacement(original, &compiled_bytes)
        .map_err(|err| format!("SM3 verification failed: {err}"))?;
    Ok(VerificationPreview {
        program_index,
        tag: CompileTargetTag {
            compile_gen: 0,
            selection: None,
            program_index,
            original_crc: 0,
            original_len: original.len(),
        },
        target: target_info.target,
        flags_used: target_info.fxc_flags,
        compiled_bytes,
        report,
    })
}
