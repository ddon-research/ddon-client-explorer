//! A program's disassembly through `fxc /dumpbin`, when an `fxc` is at hand.

use ddon_client_fs::fxc::{FxcError, FxcRunner};
use serde::Serialize;
use std::path::Path;

/// The `fxc` a run disassembles or compiles with, or why it has none.
#[derive(Debug)]
pub(super) enum Disassembler {
    /// `--disasm` was not given.
    NotAsked,
    /// No `fxc` to run, and why.
    Unavailable(String),
    /// The `fxc` runner.
    Fxc(FxcRunner),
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
    /// The `fxc` at `named`, or else the one on `PATH`.
    pub(super) fn find(named: Option<&Path>) -> Self {
        match named {
            Some(path) => match FxcRunner::from_path(path) {
                Ok(runner) => Self::Fxc(runner),
                Err(err) => Self::Unavailable(err.to_string()),
            },
            None => match FxcRunner::discover_on_path() {
                Ok(runner) => Self::Fxc(runner),
                Err(_) => Self::Unavailable("no fxc on PATH; name one with --fxc".into()),
            },
        }
    }

    /// The `fxc` at `named`, else `DDON_FXC`, `PATH`, or standard Windows SDK / DXSDK paths.
    pub(super) fn find_for_compile(named: Option<&Path>) -> Self {
        match named {
            Some(path) => match FxcRunner::from_path(path) {
                Ok(runner) => Self::Fxc(runner),
                Err(err) => Self::Unavailable(err.to_string()),
            },
            None => match FxcRunner::discover() {
                Ok(runner) => Self::Fxc(runner),
                Err(err) => Self::Unavailable(err.to_string()),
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
        match fxc.disassemble_file(program) {
            Ok(asm) => Disassembly::File(
                asm.file_name()
                    .map_or_default(|name| name.to_string_lossy().into_owned()),
            ),
            Err(err) => Disassembly::Failed(err.to_string()),
        }
    }

    /// Compiles the HLSL at `source` for `target` (`vs_3_0`, `ps_3_0`) with its entry point
    /// `main` and row-major packing, writing any failure log under `log_dir` when given.
    pub(super) fn compile(&self, source: &Path, target: &str, log_dir: Option<&Path>) -> Compiled {
        self.compile_entry(source, target, "main", log_dir)
    }

    /// Compiles HLSL `text` in memory (via a scratch directory) for `target` with `entry`.
    pub(super) fn compile_text(&self, text: &str, target: &str, entry: &str) -> Compiled {
        let fxc = match self {
            Self::NotAsked => return Compiled::Unavailable("not asked for".into()),
            Self::Unavailable(why) => return Compiled::Unavailable(why.clone()),
            Self::Fxc(fxc) => fxc,
        };
        map_compiled(fxc.compile_source(text, target, entry, &["/Zpr"]))
    }

    /// Compiles HLSL `text` using caller-provided `scratch` directory for `target` with `entry`.
    pub(super) fn compile_text_in(
        &self,
        scratch: &Path,
        text: &str,
        target: &str,
        entry: &str,
    ) -> Compiled {
        let fxc = match self {
            Self::NotAsked => return Compiled::Unavailable("not asked for".into()),
            Self::Unavailable(why) => return Compiled::Unavailable(why.clone()),
            Self::Fxc(fxc) => fxc,
        };
        map_compiled(fxc.compile_source_in(scratch, text, target, entry, &["/Zpr"]))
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
        self.compile_with_flags(source, target, entry, &["/Zpr"], log_dir)
    }

    /// Compiles the HLSL at `source` for `target`, `entry`, and explicit `flags`, writing any
    /// failure log under `log_dir` when given.
    pub(super) fn compile_with_flags(
        &self,
        source: &Path,
        target: &str,
        entry: &str,
        flags: &[&str],
        log_dir: Option<&Path>,
    ) -> Compiled {
        let fxc = match self {
            Self::NotAsked => return Compiled::Unavailable("not asked for".into()),
            Self::Unavailable(why) => return Compiled::Unavailable(why.clone()),
            Self::Fxc(fxc) => fxc,
        };
        map_compiled(fxc.compile_file(source, target, entry, flags, log_dir))
    }
}

fn map_compiled(result: Result<Vec<u8>, FxcError>) -> Compiled {
    match result {
        Ok(bytes) => Compiled::Bytes(bytes),
        Err(err) => Compiled::Failed(err.to_string()),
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
