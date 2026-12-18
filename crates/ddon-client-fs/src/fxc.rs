//! External DirectX shader compiler (`fxc.exe`) discovery, HLSL compilation, and DXBC
//! disassembly.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use thiserror::Error;

const COMPILE_LIMIT: Duration = Duration::from_secs(30);
const FXC_ENV_VAR: &str = "DDON_FXC";
const WINDOWS_KITS_BIN: &str = r"C:\Program Files (x86)\Windows Kits\10\bin";
const DXSDK_BIN: &str = r"C:\Program Files (x86)\Microsoft DirectX SDK (June 2010)\Utilities\bin";

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Unique temporary directory removed on drop.
struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn create() -> Result<Self, FxcError> {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ddon-fxc-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|source| FxcError::Io {
            path: dir.clone(),
            source,
        })?;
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

/// Errors returned while locating or running `fxc.exe`.
#[derive(Debug, Error)]
pub enum FxcError {
    /// No `fxc.exe` executable could be located.
    #[error("fxc.exe not found on DDON_FXC, PATH, Windows SDK, or DirectX SDK")]
    NotFound,
    /// An explicit `fxc` path does not name an existing file.
    #[error("{} is not a file", .0.display())]
    NotAFile(PathBuf),
    /// `DDON_FXC` is set to a path that does not name an existing file.
    #[error("DDON_FXC points to {}, which is not a file", .0.display())]
    InvalidEnvPath(PathBuf),
    /// A path passed as input does not name a file (for example, has no parent or file name).
    #[error("{} names no file", .0.display())]
    InvalidInputPath(PathBuf),
    /// A filesystem read or write failed while preparing or collecting `fxc` outputs.
    #[error("{}: {source}", path.display())]
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Spawning or polling the `fxc` child process failed.
    #[error("{} did not run: {source}", path.display())]
    Spawn {
        /// `fxc` executable path.
        path: PathBuf,
        /// Underlying process error.
        #[source]
        source: std::io::Error,
    },
    /// `fxc` exceeded its per-invocation wall-clock timeout.
    #[error("fxc ran past {seconds} s")]
    Timeout {
        /// Timeout threshold in seconds.
        seconds: u64,
        /// Any stderr text captured before termination.
        log: String,
    },
    /// `fxc` exited with a non-zero status or produced no expected output file.
    #[error("{summary}")]
    Failed {
        /// Concise first diagnostic line from `fxc`.
        summary: String,
        /// Full trimmed stderr or stdout output.
        log: String,
    },
}

/// Discovered `fxc.exe` executable capable of compiling HLSL and disassembling DXBC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxcRunner {
    path: PathBuf,
}

impl FxcRunner {
    /// Creates a runner for an explicit `fxc` executable path after validating it is a file.
    ///
    /// # Errors
    ///
    /// Returns [`FxcError::NotAFile`] if `path` does not exist or is not a regular file.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, FxcError> {
        let path = path.as_ref();
        if !path.is_file() {
            return Err(FxcError::NotAFile(path.to_path_buf()));
        }
        let resolved = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        Ok(Self { path: resolved })
    }

    /// Discovers `fxc.exe` on `DDON_FXC`, `PATH`, Windows SDK `10/bin/*/x64|x86`, or DirectX SDK.
    ///
    /// # Errors
    ///
    /// Returns [`FxcError::InvalidEnvPath`] if `DDON_FXC` is non-empty and does not name a file, or
    /// [`FxcError::NotFound`] if no installation is found.
    pub fn discover() -> Result<Self, FxcError> {
        Self::discover_with(
            std::env::var_os(FXC_ENV_VAR),
            |binary| which::which(binary).ok(),
            Path::new(WINDOWS_KITS_BIN),
            Path::new(DXSDK_BIN),
        )
    }

    /// Discovers `fxc.exe` using injected environment, `PATH` lookup, and SDK root directories.
    ///
    /// # Errors
    ///
    /// Returns [`FxcError::InvalidEnvPath`] if `env_override` is non-empty and does not name a
    /// file, or [`FxcError::NotFound`] if no installation is found.
    pub fn discover_with(
        env_override: Option<OsString>,
        find_on_path: impl Fn(&str) -> Option<PathBuf>,
        windows_kits_bin: &Path,
        dxsdk_bin: &Path,
    ) -> Result<Self, FxcError> {
        if let Some(val) = env_override.filter(|v| !v.is_empty()) {
            let path = PathBuf::from(val);
            if path.is_file() {
                let resolved = std::path::absolute(&path).unwrap_or(path);
                return Ok(Self { path: resolved });
            }
            return Err(FxcError::InvalidEnvPath(path));
        }
        if let Some(path) = find_on_path("fxc.exe").or_else(|| find_on_path("fxc")) {
            return Ok(Self { path });
        }
        if let Some(path) = discover_sdk_fxc(windows_kits_bin, dxsdk_bin) {
            return Ok(Self { path });
        }
        Err(FxcError::NotFound)
    }

    /// Discovers `fxc.exe` strictly on `PATH`.
    ///
    /// # Errors
    ///
    /// Returns [`FxcError::NotFound`] if `fxc` is absent from `PATH`.
    pub fn discover_on_path() -> Result<Self, FxcError> {
        which::which("fxc.exe")
            .or_else(|_| which::which("fxc"))
            .map(|path| Self { path })
            .map_err(|_| FxcError::NotFound)
    }

    /// Path to the underlying `fxc` executable.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Consumes the runner and returns its executable path.
    #[must_use]
    pub fn into_path(self) -> PathBuf {
        self.path
    }

    /// Compiles in-memory `hlsl_source` to DXBC bytecode for `target` (e.g. `vs_3_0`, `ps_3_0`),
    /// `entry`, and `flags`.
    ///
    /// # Errors
    ///
    /// Returns an [`FxcError`] if creating the scratch folder, writing source, running `fxc`, or
    /// reading the compiled object fails.
    pub fn compile_source(
        &self,
        hlsl_source: &str,
        target: &str,
        entry: &str,
        flags: &[&str],
    ) -> Result<Vec<u8>, FxcError> {
        let scratch = TempDirGuard::create()?;
        self.compile_source_in(scratch.path(), hlsl_source, target, entry, flags)
    }

    /// Compiles in-memory `hlsl_source` inside a caller-managed `scratch` directory.
    ///
    /// # Errors
    ///
    /// Returns an [`FxcError`] if writing source, running `fxc`, or reading the compiled object
    /// fails.
    pub fn compile_source_in(
        &self,
        scratch: &Path,
        hlsl_source: &str,
        target: &str,
        entry: &str,
        flags: &[&str],
    ) -> Result<Vec<u8>, FxcError> {
        let source = scratch.join("shader.hlsl");
        std::fs::write(&source, hlsl_source.as_bytes()).map_err(|err| FxcError::Io {
            path: source,
            source: err,
        })?;
        self.compile_file_in(
            scratch,
            Path::new("shader.hlsl"),
            scratch,
            target,
            entry,
            flags,
            None,
        )
    }

    /// Compiles the HLSL file at `source` to DXBC bytecode, optionally writing failure logs under
    /// `log_dir`.
    ///
    /// # Errors
    ///
    /// Returns an [`FxcError`] if `source` has no parent/file name, running `fxc` fails or times
    /// out, or writing a failure log fails.
    pub fn compile_file(
        &self,
        source: &Path,
        target: &str,
        entry: &str,
        flags: &[&str],
        log_dir: Option<&Path>,
    ) -> Result<Vec<u8>, FxcError> {
        let (Some(folder), Some(name)) = (source.parent(), source.file_name()) else {
            return Err(FxcError::InvalidInputPath(source.to_path_buf()));
        };
        let folder = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let scratch = TempDirGuard::create()?;
        self.compile_file_in(
            folder,
            Path::new(name),
            scratch.path(),
            target,
            entry,
            flags,
            log_dir,
        )
    }

    /// Compiles `name` in `folder` using `scratch` for intermediate files.
    ///
    /// # Errors
    ///
    /// Returns an [`FxcError`] if spawning `fxc`, compiling, timing out, or reading/writing files
    /// fails.
    #[expect(
        clippy::too_many_arguments,
        reason = "runner method taking working folder, file name, scratch dir, target, entry, flags, and optional log dir"
    )]
    pub fn compile_file_in(
        &self,
        folder: &Path,
        name: &Path,
        scratch: &Path,
        target: &str,
        entry: &str,
        flags: &[&str],
        log_dir: Option<&Path>,
    ) -> Result<Vec<u8>, FxcError> {
        let scratch_abs = std::path::absolute(scratch).map_err(|source| FxcError::Io {
            path: scratch.to_path_buf(),
            source,
        })?;
        let object = scratch_abs.join("out.o");
        let errors = scratch_abs.join("stderr.err");
        let output = scratch_abs.join("stdout.out");
        let ran = std::fs::File::create(&errors).and_then(|err_file| {
            let out_file = std::fs::File::create(&output)?;
            Command::new(&self.path)
                .current_dir(folder)
                .args(["/nologo", "/T", target, "/E", entry])
                .args(flags)
                .arg("/Fo")
                .arg(&object)
                .arg(name)
                .stdout(out_file)
                .stderr(err_file)
                .spawn()
        });
        let status = ran
            .and_then(|mut child| {
                let started = Instant::now();
                loop {
                    if let Some(status) = child.try_wait()? {
                        return Ok(Some(status));
                    }
                    if started.elapsed() > COMPILE_LIMIT {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Ok(None);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            })
            .map_err(|source| FxcError::Spawn {
                path: self.path.clone(),
                source,
            })?;

        match status {
            None => {
                let printed = std::fs::read(&errors).unwrap_or_default();
                if let Some(dir) = log_dir
                    && !printed.is_empty()
                {
                    let log_path = dir.join(format!("{}.err", name.to_string_lossy()));
                    std::fs::write(&log_path, &printed).map_err(|source| FxcError::Io {
                        path: log_path,
                        source,
                    })?;
                }
                Err(FxcError::Timeout {
                    seconds: COMPILE_LIMIT.as_secs(),
                    log: String::from_utf8_lossy(&printed).trim().to_owned(),
                })
            }
            Some(exit) if exit.success() => std::fs::read(&object).map_err(|source| FxcError::Io {
                path: object,
                source,
            }),
            Some(_) => {
                let printed = std::fs::read(&errors).unwrap_or_default();
                let out_bytes = std::fs::read(&output).unwrap_or_default();
                if let Some(dir) = log_dir {
                    let log_path = dir.join(format!("{}.err", name.to_string_lossy()));
                    let log_bytes = if printed.is_empty() {
                        &out_bytes
                    } else {
                        &printed
                    };
                    std::fs::write(&log_path, log_bytes).map_err(|source| FxcError::Io {
                        path: log_path,
                        source,
                    })?;
                }
                Err(failure_from_output(&printed, &out_bytes))
            }
        }
    }

    /// Disassembles the compiled DXBC program at `program` into `<program>.asm`, returning the
    /// `.asm` file path.
    ///
    /// # Errors
    ///
    /// Returns an [`FxcError`] if `program` has no valid file name, `fxc` fails to spawn, or
    /// `fxc /dumpbin` fails or writes no `.asm` file.
    pub fn disassemble_file(&self, program: &Path) -> Result<PathBuf, FxcError> {
        let asm = program.with_extension("asm");
        let (Some(folder), Some(asm_name), Some(name)) =
            (program.parent(), asm.file_name(), program.file_name())
        else {
            return Err(FxcError::InvalidInputPath(program.to_path_buf()));
        };
        let folder = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let output = Command::new(&self.path)
            .current_dir(folder)
            .arg("/nologo")
            .arg("/dumpbin")
            .arg("/Fc")
            .arg(asm_name)
            .arg(name)
            .output()
            .map_err(|source| FxcError::Spawn {
                path: self.path.clone(),
                source,
            })?;
        if output.status.success() && asm.is_file() {
            return Ok(asm);
        }
        Err(failure_from_output(&output.stderr, &output.stdout))
    }

    /// Disassembles raw DXBC `bytecode` to assembly text via a temporary scratch directory.
    ///
    /// # Errors
    ///
    /// Returns an [`FxcError`] if creating scratch files, running `fxc /dumpbin`, or reading the
    /// assembly text fails.
    pub fn disassemble_bytes(&self, bytecode: &[u8]) -> Result<String, FxcError> {
        let scratch = TempDirGuard::create()?;
        let program = scratch.path().join("program.dxbc");
        std::fs::write(&program, bytecode).map_err(|source| FxcError::Io {
            path: program.clone(),
            source,
        })?;
        let asm = self.disassemble_file(&program)?;
        std::fs::read_to_string(&asm).map_err(|source| FxcError::Io { path: asm, source })
    }
}

fn discover_sdk_fxc(windows_kits_bin: &Path, dxsdk_bin: &Path) -> Option<PathBuf> {
    if let Ok(entries) = std::fs::read_dir(windows_kits_bin) {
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
        let dxsdk = dxsdk_bin.join(arch).join("fxc.exe");
        if dxsdk.is_file() {
            return Some(dxsdk);
        }
    }
    None
}

fn failure_from_output(stderr: &[u8], stdout: &[u8]) -> FxcError {
    let summary = first_fxc_error(stderr, stdout);
    let err_trimmed = String::from_utf8_lossy(stderr).trim().to_owned();
    let log = if err_trimmed.is_empty() {
        String::from_utf8_lossy(stdout).trim().to_owned()
    } else {
        err_trimmed
    };
    FxcError::Failed { summary, log }
}

fn first_fxc_error(stderr: &[u8], stdout: &[u8]) -> String {
    let err_text = String::from_utf8_lossy(stderr);
    let out_text = String::from_utf8_lossy(stdout);
    err_text
        .lines()
        .chain(out_text.lines())
        .find_map(|line| line.find("error X").map(|at| line[at..].to_owned()))
        .or_else(|| {
            err_text
                .lines()
                .chain(out_text.lines())
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "fxc failed with no error line".into())
}
