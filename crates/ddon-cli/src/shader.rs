//! `shader extract`, `shader pack` and `shader replace`: a shader package's programs as files
//! and back; `shader hlsl` and `shader naga` translate them.
//!
//! `extract` writes each program of an rShaderPackage (`.spkg`) as
//! `<index>_<vs|ps|gs>_<offset>.<vso|pso|gso>`, its bytes as the package stores them (on the PC
//! a Direct3D 9 token stream, which `fxc /dumpbin` reads), and `programs.json` listing each
//! program's index, stage, offset in the body, size, file, its token stream's target and
//! constant table, and its disassembly. `pack` writes the package again with each program read
//! from the file `programs.json` names; `replace` gives one program new bytes. Both lay the
//! package's offsets and sizes out again.

mod disasm;
mod hlsl;
mod naga;
mod reach;
mod source;

use crate::Failure;
use crate::inputs;
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader_package::program::{self, Listed, Stage, TokenStream};
use ddon_client::shader_package::{Package, ShaderPackage};
use disasm::{Disassembler, Disassembly};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `shader`.
#[derive(Args, Debug)]
pub(crate) struct ShaderArgs {
    #[command(subcommand)]
    command: ShaderCommand,
}

#[derive(Subcommand, Debug)]
enum ShaderCommand {
    /// Write each program of a shader package as a file, and `programs.json` listing them with
    /// their constants; then print the programs per stage.
    Extract(ExtractArgs),
    /// Write a shader package again with each program read from the file the folder's
    /// `programs.json` names.
    Pack(PackArgs),
    /// Write a shader package with one program's bytes replaced by a file's. A file that is
    /// not a Direct3D 9 token stream of the program's stage is refused.
    Replace(ReplaceArgs),
    /// Decompile each program of a shader package to HLSL, and with an `fxc` compile it back
    /// and compare it with the program; then print the counts and the classes of difference.
    Hlsl(hlsl::HlslArgs),
    /// Translate each vertex and pixel program of a shader package into a naga module and check
    /// it with naga's validator, writing each validated one as WGSL; then print how many
    /// validate and the refusals by cause.
    Naga(naga::NagaArgs),
    /// Count the entries of the root shader package's request table whose ids follow from a
    /// client material and the draw states the game sets, reading the archives in place; then
    /// print them per technique and `reached N of M`, and with `--out` write `reached.tsv`.
    Reach(reach::ReachArgs),
    /// Write each function of an effect file (`.mfx`) as HLSL from its statement tree, all in
    /// one file; then print the counts and each function refused.
    Source(source::SourceArgs),
    /// Write the program of each pass's vertex and pixel stage of an effect file (`.mfx`) as
    /// one Direct3D 9 HLSL file, every function slot at its default, and `programs.tsv`
    /// listing each pass stage's file, entry, target, technique and pass; then print the
    /// counts and each program refused.
    Programs(source::ProgramsArgs),
}

/// The arguments of `shader extract`.
#[derive(Args, Debug)]
struct ExtractArgs {
    /// The `.spkg` file.
    package: PathBuf,
    /// The folder the programs and `programs.json` go to.
    #[arg(long)]
    out: PathBuf,
    /// Also write each program's disassembly beside it (`.asm`), through `fxc /dumpbin`.
    #[arg(long)]
    disasm: bool,
    /// The `fxc` to run; without it, the one on PATH.
    #[arg(long)]
    fxc: Option<PathBuf>,
    /// The layout the package is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// The arguments of `shader pack`.
#[derive(Args, Debug)]
struct PackArgs {
    /// The `.spkg` file the programs were extracted from.
    package: PathBuf,
    /// The folder `extract` wrote.
    folder: PathBuf,
    /// The package to write.
    #[arg(long)]
    out: PathBuf,
    /// The layout the package is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// The arguments of `shader replace`.
#[derive(Args, Debug)]
struct ReplaceArgs {
    /// The `.spkg` file.
    package: PathBuf,
    /// The program's index, as `programs.json` lists it.
    index: usize,
    /// The program's new bytes.
    file: PathBuf,
    /// The package to write.
    #[arg(long)]
    out: PathBuf,
    /// The layout the package is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// `programs.json`: every program of the package.
#[derive(Debug, Serialize)]
struct Listing {
    programs: Vec<ProgramEntry>,
}

/// One program in `programs.json`.
#[derive(Debug, Serialize)]
struct ProgramEntry {
    /// The index over every list: vertex, then pixel, then geometry.
    index: usize,
    /// `vs`, `ps` or `gs`.
    stage: &'static str,
    /// The program's offset in the package's body.
    offset: u64,
    size: usize,
    /// The program's file in the folder.
    file: String,
    /// The token stream's version and constant table, or why the bytes are not one.
    stream: StreamEntry,
    disassembly: Disassembly,
}

/// What `pack` reads of each program in `programs.json`.
#[derive(Debug, Deserialize)]
struct PackEntry {
    index: usize,
    file: String,
}

/// What `pack` reads of `programs.json`.
#[derive(Debug, Deserialize)]
struct PackListing {
    programs: Vec<PackEntry>,
}

/// A program's token stream, or why its bytes are not one.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum StreamEntry {
    TokenStream {
        /// The version token's target, such as `vs_3_0`.
        target: String,
        /// The constant table, when the program has one.
        #[serde(skip_serializing_if = "Option::is_none")]
        constant_table: Option<TableEntry>,
    },
    /// Why the bytes are not a Direct3D 9 token stream.
    Other(String),
}

/// `D3DXSHADER_CONSTANTTABLE` in `programs.json`.
#[derive(Debug, Serialize)]
struct TableEntry {
    creator: String,
    target: String,
    flags: u32,
    constants: Vec<ConstantEntry>,
}

/// One constant in `programs.json`.
#[derive(Debug, Serialize)]
struct ConstantEntry {
    name: String,
    /// `bool`, `int4`, `float4`, `sampler`, or the register set's number.
    register_set: String,
    index: u16,
    count: u16,
}

impl StreamEntry {
    fn of(code: &[u8]) -> Self {
        match program::read_token_stream(code) {
            Ok(TokenStream { version, constants }) => Self::TokenStream {
                target: version.to_string(),
                constant_table: constants.map(|table| TableEntry {
                    creator: table.creator,
                    target: table.target,
                    flags: table.flags,
                    constants: table
                        .constants
                        .into_iter()
                        .map(|constant| ConstantEntry {
                            name: constant.name,
                            register_set: constant.register_set.to_string(),
                            index: constant.index,
                            count: constant.count,
                        })
                        .collect(),
                }),
            },
            Err(why) => Self::Other(why.to_string()),
        }
    }
}

pub(crate) fn run(args: &ShaderArgs, out: &mut impl Write) -> Result<(), Failure> {
    match &args.command {
        ShaderCommand::Extract(args) => extract(args, out),
        ShaderCommand::Pack(args) => pack(args, out),
        ShaderCommand::Replace(args) => replace(args, out),
        ShaderCommand::Hlsl(args) => hlsl::run(args, out),
        ShaderCommand::Naga(args) => naga::run(args, out),
        ShaderCommand::Reach(args) => reach::run(args, out),
        ShaderCommand::Source(args) => source::run(args, out),
        ShaderCommand::Programs(args) => source::run_programs(args, out),
    }
}

/// The package at `path` in `layout`, with its programs.
fn read_package(path: &Path, layout: Layout) -> Result<ShaderPackage, Failure> {
    let bytes = std::fs::read(path).map_err(Failure::Input)?;
    let package = ShaderPackage::read(&bytes, layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    if package.package().is_none() {
        return Err(Failure::Refused(format!(
            "{}: a package of this version is kept as bytes; its programs are not listed",
            path.display()
        )));
    }
    Ok(package)
}

/// The programs of `package`, which [`read_package`] has checked.
fn programs_of(package: &ShaderPackage) -> Result<&Package, Failure> {
    package
        .package()
        .ok_or_else(|| Failure::Refused("the package's version is kept as bytes".into()))
}

/// The file `extract` writes a program to.
fn file_name(listed: &Listed<'_>) -> String {
    let extension = match listed.stage {
        Stage::Vertex => "vso",
        Stage::Pixel => "pso",
        Stage::Geometry => "gso",
    };
    format!(
        "{:04}_{}_{:08x}.{extension}",
        listed.index,
        listed.stage.short(),
        listed.offset
    )
}

fn extract(args: &ExtractArgs, out: &mut impl Write) -> Result<(), Failure> {
    let package = read_package(&args.package, args.layout)?;
    let listed = programs_of(&package)?.listed();
    let disassembler = if args.disasm {
        Disassembler::find(args.fxc.as_deref())
    } else {
        Disassembler::NotAsked
    };
    let programs = listed
        .par_iter()
        .map(|listed| {
            let file = file_name(listed);
            let path = args.out.join(&file);
            inputs::write(&path, &listed.program.code)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            Ok(ProgramEntry {
                index: listed.index,
                stage: listed.stage.short(),
                offset: listed.offset,
                size: listed.program.code.len(),
                file,
                stream: StreamEntry::of(&listed.program.code),
                disassembly: disassembler.disassemble(&path),
            })
        })
        .collect::<Result<Vec<_>, String>>()
        .map_err(Failure::Refused)?;
    let listing = Listing { programs };
    let json =
        serde_json::to_vec_pretty(&listing).map_err(|error| Failure::Output(error.into()))?;
    let path = args.out.join("programs.json");
    inputs::write(&path, &json).map_err(Failure::Output)?;
    let mut stages: BTreeMap<Stage, usize> = BTreeMap::new();
    let mut disassembled = 0;
    for entry in &listing.programs {
        if matches!(entry.disassembly, Disassembly::File(_)) {
            disassembled += 1;
        }
    }
    for listed in &listed {
        *stages.entry(listed.stage).or_default() += 1;
    }
    for (stage, count) in stages {
        writeln!(out, "{}\t{count}", stage.short())?;
    }
    match disassembler {
        Disassembler::NotAsked => {}
        Disassembler::Unavailable(why) => writeln!(out, "disassembly unavailable: {why}")?,
        Disassembler::Fxc(_) => writeln!(
            out,
            "disassembled\t{disassembled} of {}",
            listing.programs.len()
        )?,
    }
    writeln!(out, "wrote {}", path.display())?;
    Ok(())
}

fn pack(args: &PackArgs, out: &mut impl Write) -> Result<(), Failure> {
    let mut package = read_package(&args.package, args.layout)?;
    let listing_path = args.folder.join("programs.json");
    let text = std::fs::read(&listing_path).map_err(Failure::Input)?;
    let listing: PackListing = serde_json::from_slice(&text)
        .map_err(|error| Failure::Refused(format!("{}: {error}", listing_path.display())))?;
    let count = programs_of(&package)?.listed().len();
    let indexes: Vec<usize> = listing.programs.iter().map(|entry| entry.index).collect();
    if indexes != (0..count).collect::<Vec<_>>() {
        return Err(Failure::Refused(format!(
            "{}: lists programs {}; the package has {count}, each once in order",
            listing_path.display(),
            indexes.len()
        )));
    }
    let core = package
        .package_mut()
        .ok_or_else(|| Failure::Refused("the package's version is kept as bytes".into()))?;
    for entry in &listing.programs {
        let path = args.folder.join(&entry.file);
        let code = std::fs::read(&path).map_err(Failure::Input)?;
        core.replace(entry.index, code)
            .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    }
    write_package(&package, args.layout, &args.out, out)
}

fn replace(args: &ReplaceArgs, out: &mut impl Write) -> Result<(), Failure> {
    let mut package = read_package(&args.package, args.layout)?;
    let code = std::fs::read(&args.file).map_err(Failure::Input)?;
    package
        .package_mut()
        .ok_or_else(|| Failure::Refused("the package's version is kept as bytes".into()))?
        .replace(args.index, code)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.file.display())))?;
    write_package(&package, args.layout, &args.out, out)
}

/// Writes `package` to `path` and prints its programs' count.
fn write_package(
    package: &ShaderPackage,
    layout: Layout,
    path: &Path,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let bytes = package
        .write(layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    inputs::write(path, &bytes).map_err(Failure::Output)?;
    let count = programs_of(package)?.listed().len();
    writeln!(out, "wrote {} ({count} programs)", path.display())?;
    Ok(())
}

/// `count` with a comma between each three digits, such as `3,104`.
fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
