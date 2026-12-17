//! External `fxc.exe` discovery, subprocess execution, and SM3 L1–L3 verification helper
//! for the GUI HLSL replacement workflow (`handlers::shader_replace`).

use super::shader_replace::{CompileTargetTag, VerificationPreview};
use ddon_client::shader_package::sm3::replace::{compile_target_of, verify_replacement};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const COMPILE_TIMEOUT: Duration = Duration::from_secs(30);

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn create() -> std::io::Result<Self> {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ddon-gui-fxc-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Discovers `fxc.exe` via `PATH`, `DDON_FXC`, Windows SDK `10.0.*/x64/fxc.exe`, or DirectX SDK
/// (June 2010).
#[must_use]
pub fn discover_fxc_path() -> Option<PathBuf> {
    if let Some(path) = find_on_path("fxc.exe").or_else(|| find_on_path("fxc")) {
        return Some(path);
    }
    if let Some(path) = std::env::var_os("DDON_FXC")
        .filter(|val| !val.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_file())
    {
        return Some(path);
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("10.0."))
            })
            .collect();
        versions.sort();
        versions.reverse();
        for dir in versions {
            for arch in ["x64", "x86"] {
                let candidate = dir.join(arch).join("fxc.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    for arch in ["x64", "x86"] {
        let dxsdk =
            Path::new(r"C:\Program Files (x86)\Microsoft DirectX SDK (June 2010)\Utilities\bin")
                .join(arch)
                .join("fxc.exe");
        if dxsdk.is_file() {
            return Some(dxsdk);
        }
    }
    None
}

fn find_on_path(binary: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(binary))
        .find(|candidate| candidate.is_file())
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
    let fxc = match fxc_path {
        Some(path) if path.is_file() => path.to_path_buf(),
        Some(path) => return Err(format!("{} is not a file", path.display())),
        None => discover_fxc_path().ok_or_else(|| {
            "fxc.exe not found on PATH, DDON_FXC, Windows SDK, or DirectX SDK".to_owned()
        })?,
    };
    let compiled_bytes = run_fxc(
        &fxc,
        &target_info.target,
        entry,
        &target_info.fxc_flags,
        hlsl_source,
    )?;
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

fn run_fxc(
    fxc: &Path,
    target: &str,
    entry: &str,
    flags: &[&str],
    hlsl_source: &str,
) -> Result<Vec<u8>, String> {
    let scratch = TempDirGuard::create().map_err(|err| format!("temp directory: {err}"))?;
    let src_path = scratch.path().join("shader.hlsl");
    let obj_path = scratch.path().join("out.o");
    let err_path = scratch.path().join("stderr.err");
    let out_path = scratch.path().join("stdout.out");
    std::fs::write(&src_path, hlsl_source.as_bytes())
        .map_err(|err| format!("{}: {err}", src_path.display()))?;
    let err_file =
        std::fs::File::create(&err_path).map_err(|err| format!("{}: {err}", err_path.display()))?;
    let out_file =
        std::fs::File::create(&out_path).map_err(|err| format!("{}: {err}", out_path.display()))?;
    let mut child = Command::new(fxc)
        .current_dir(scratch.path())
        .args(["/nologo", "/T", target, "/E", entry])
        .args(flags)
        .arg("/Fo")
        .arg(&obj_path)
        .arg("shader.hlsl")
        .stdout(out_file)
        .stderr(err_file)
        .spawn()
        .map_err(|err| format!("{} failed to start: {err}", fxc.display()))?;

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > COMPILE_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "fxc timed out after {} s",
                    COMPILE_TIMEOUT.as_secs()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(err) => return Err(format!("fxc wait failed: {err}")),
        }
    };
    if status.success() {
        std::fs::read(&obj_path).map_err(|err| format!("{}: {err}", obj_path.display()))
    } else {
        let stderr = std::fs::read_to_string(&err_path).unwrap_or_default();
        let detail = stderr.trim();
        if !detail.is_empty() {
            return Err(detail.to_owned());
        }
        let stdout = std::fs::read_to_string(&out_path).unwrap_or_default();
        let out_detail = stdout.trim();
        if out_detail.is_empty() {
            Err(format!("fxc failed with exit status {status}"))
        } else {
            Err(out_detail.to_owned())
        }
    }
}
