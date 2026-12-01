//! A program's disassembly through `fxc /dumpbin`, when an `fxc` is at hand.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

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
}
