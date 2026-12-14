//! A program's disassembly through `fxc /dumpbin`, when an `fxc` is at hand.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long one compile may run before it is stopped and counted as failed.
const COMPILE_LIMIT: Duration = Duration::from_secs(30);

/// The `fxc` a run disassembles with, or why it has none.
#[derive(Debug)]
pub(super) enum Disassembler {
    /// `--disasm` was not given.
    NotAsked,
    /// No `fxc` to run, and why.
    Unavailable(String),
    /// The `fxc` to run.
    Fxc(PathBuf),
}

/// A program's disassembly in `programs.json`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Disassembly {
    /// The `.asm` file beside the program.
    File(String),
    /// Why there is none: no `fxc`, or it was not asked for.
    Unavailable(String),
    /// `fxc` ran and failed, with what it printed.
    Failed(String),
}

impl Disassembler {
    /// The `fxc` at `named`, or else the one on PATH.
    pub(super) fn find(named: Option<&Path>) -> Self {
        match named {
            Some(path) if path.is_file() => {
                Self::Fxc(std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
            }
            Some(path) => Self::Unavailable(format!("{} is not a file", path.display())),
            None => match which::which("fxc") {
                Ok(path) => Self::Fxc(path),
                Err(_) => Self::Unavailable("no fxc on PATH; name one with --fxc".into()),
            },
        }
    }

    /// Disassembles the program at `program` into `<program>.asm`.
    pub(super) fn disassemble(&self, program: &Path) -> Disassembly {
        let fxc = match self {
            Self::NotAsked => return Disassembly::Unavailable("not asked for (--disasm)".into()),
            Self::Unavailable(why) => return Disassembly::Unavailable(why.clone()),
            Self::Fxc(fxc) => fxc,
        };
        let asm = program.with_extension("asm");
        // In the program's folder, by file name, so the listing names no folder.
        let (Some(folder), Some(asm_name), Some(name)) =
            (program.parent(), asm.file_name(), program.file_name())
        else {
            return Disassembly::Failed(format!("{} names no file", program.display()));
        };
        let ran = Command::new(fxc)
            .current_dir(folder)
            .arg("/nologo")
            .arg("/dumpbin")
            .arg("/Fc")
            .arg(asm_name)
            .arg(name)
            .output();
        match ran {
            Ok(output) if output.status.success() && asm.is_file() => Disassembly::File(
                asm.file_name()
                    .map_or_default(|name| name.to_string_lossy().into_owned()),
            ),
            Ok(output) => Disassembly::Failed(
                String::from_utf8_lossy(&output.stderr)
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("fxc failed and printed nothing")
                    .to_owned(),
            ),
            Err(error) => Disassembly::Failed(format!("{} did not run: {error}", fxc.display())),
        }
    }

    /// Compiles the HLSL at `source` for `target` (`vs_3_0`, `ps_3_0`) with its entry point
    /// `main` and row-major packing, writing any failure log under `log_dir` when given.
    pub(super) fn compile(&self, source: &Path, target: &str, log_dir: Option<&Path>) -> Compiled {
        self.compile_entry(source, target, "main", log_dir)
    }

    /// Compiles HLSL `text` in memory (via a scratch directory) for `target` with `entry`.
    pub(super) fn compile_text(&self, text: &str, target: &str, entry: &str) -> Compiled {
        let scratch = match tempfile::tempdir() {
            Ok(dir) => dir,
            Err(error) => return Compiled::Failed(format!("scratch directory: {error}")),
        };
        self.compile_text_in(scratch.path(), text, target, entry)
    }

    /// Compiles HLSL `text` using caller-provided `scratch` directory for `target` with `entry`.
    pub(super) fn compile_text_in(
        &self,
        scratch: &Path,
        text: &str,
        target: &str,
        entry: &str,
    ) -> Compiled {
        let source = scratch.join("shader.hlsl");
        if let Err(error) = std::fs::write(&source, text.as_bytes()) {
            return Compiled::Failed(format!("{}: {error}", source.display()));
        }
        self.compile_in(
            scratch,
            Path::new("shader.hlsl"),
            scratch,
            target,
            entry,
            None,
        )
    }

    /// Compiles the HLSL at `source` for `target` with its entry point `entry` and row-major
    /// packing, writing any failure log under `log_dir` when given.
    pub(super) fn compile_entry(
        &self,
        source: &Path,
        target: &str,
        entry: &str,
        log_dir: Option<&Path>,
    ) -> Compiled {
        let (Some(folder), Some(name)) = (source.parent(), source.file_name()) else {
            return Compiled::Failed(format!("{} names no file", source.display()));
        };
        let folder = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let scratch = match tempfile::tempdir() {
            Ok(dir) => dir,
            Err(error) => return Compiled::Failed(format!("scratch directory: {error}")),
        };
        self.compile_in(
            folder,
            Path::new(name),
            scratch.path(),
            target,
            entry,
            log_dir,
        )
    }

    fn compile_in(
        &self,
        folder: &Path,
        name: &Path,
        scratch: &Path,
        target: &str,
        entry: &str,
        log_dir: Option<&Path>,
    ) -> Compiled {
        let fxc = match self {
            Self::NotAsked => return Compiled::Unavailable("not asked for".into()),
            Self::Unavailable(why) => return Compiled::Unavailable(why.clone()),
            Self::Fxc(fxc) => fxc,
        };
        let object = scratch.join("out.o");
        let errors = scratch.join("stderr.err");
        let ran = std::fs::File::create(&errors).and_then(|log| {
            Command::new(fxc)
                .current_dir(folder)
                .args(["/nologo", "/T", target, "/E", entry, "/Zpr", "/Fo"])
                .arg(&object)
                .arg(name)
                .stdout(Stdio::null())
                .stderr(log)
                .spawn()
        });
        let status = ran.and_then(|mut child| {
            let started = Instant::now();
            loop {
                if let Some(status) = child.try_wait()? {
                    return Ok(Some(status));
                }
                if started.elapsed() > COMPILE_LIMIT {
                    child.kill()?;
                    child.wait()?;
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        match status {
            Ok(None) => {
                let printed = std::fs::read(&errors).unwrap_or_default();
                if let Some(dir) = log_dir
                    && !printed.is_empty()
                {
                    let log_path = dir.join(format!("{}.err", name.to_string_lossy()));
                    if let Err(error) = std::fs::write(&log_path, &printed) {
                        return Compiled::Failed(format!("{}: {error}", log_path.display()));
                    }
                }
                Compiled::Failed(format!("fxc ran past {} s", COMPILE_LIMIT.as_secs()))
            }
            Ok(Some(status)) if status.success() => match std::fs::read(&object) {
                Ok(bytes) => Compiled::Bytes(bytes),
                Err(error) => Compiled::Failed(format!("{}: {error}", object.display())),
            },
            Ok(Some(_)) => {
                let printed = std::fs::read(&errors).unwrap_or_default();
                if let Some(dir) = log_dir {
                    let log_path = dir.join(format!("{}.err", name.to_string_lossy()));
                    if let Err(error) = std::fs::write(&log_path, &printed) {
                        return Compiled::Failed(format!("{}: {error}", log_path.display()));
                    }
                }
                let printed = String::from_utf8_lossy(&printed);
                let first = printed
                    .lines()
                    .find_map(|line| line.find("error X").map(|at| line[at..].to_owned()))
                    .unwrap_or_else(|| "fxc failed with no error line".into());
                Compiled::Failed(first)
            }
            Err(error) => Compiled::Failed(format!("{} did not run: {error}", fxc.display())),
        }
    }
}

/// Validates and creates the compiler error-log folder before compilation starts.
pub(super) fn prepare_log_dir(dir: &Path) -> std::io::Result<()> {
    if dir.exists() && !dir.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("{} is not a directory", dir.display()),
        ));
    }
    std::fs::create_dir_all(dir)
}

/// What compiling a program's HLSL gave.
#[derive(Debug)]
pub(super) enum Compiled {
    /// The compiled token stream.
    Bytes(Vec<u8>),
    /// fxc's first error line.
    Failed(String),
    /// Why nothing was compiled.
    Unavailable(String),
}
