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

mod add;
mod disasm;
mod hlsl;
mod mfx;
mod naga;
mod replace;
mod reverse;
mod source;

use crate::inputs;
use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, DeferredLight, Dissolve, DrawState, Fog, Instancing,
    Lambert, Lighting, Placement,
};
use ddon_client::shader_package::program::{self, Listed, Stage, TokenStream};
use ddon_client::shader_package::{Package, ShaderPackage};
use ddon_client::shader_reach::{
    MaterialHit, ShaderRecordRef, package_shader_refs, reach_package, read_effect,
};
use ddon_client_fs::{ClientFolder, FsSource};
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
    /// Write a shader package with one program's bytes replaced by a file's (or compiled from
    /// HLSL with `--hlsl`), or fork a shared program onto a target shader or request (`--fork`).
    Replace(replace::ReplaceArgs),
    /// Synthesize and append a brand-new vertex/pixel shader entry to a PC `.spkg` package.
    Add(add::AddArgs),
    /// Inspect or round-trip `.mfx` effect files through JSON.
    Mfx(mfx::MfxArgs),
    /// Compile an HLSL source file against a shader package program's target and `CTAB` flags,
    /// verify L1 ABI / L2 semantic / L3 canonical equivalence, and optionally write the bytecode.
    Compile(replace::CompileArgs),
    /// Decompile each program of a shader package to HLSL, and with an `fxc` compile it back
    /// and compare it with the program; then print the counts and the classes of difference.
    Hlsl(hlsl::HlslArgs),
    /// Translate each vertex and pixel program of a shader package into a naga module and check
    /// it with naga's validator, writing each validated one as WGSL; then print how many
    /// validate and the refusals by cause.
    Naga(naga::NagaArgs),
    /// Write each function of an effect file (`.mfx`) as HLSL from its statement tree, all in
    /// one file; then print the counts and each function refused.
    Source(source::SourceArgs),
    /// Write the program of each pass's vertex and pixel stage of an effect file (`.mfx`) as
    /// one Direct3D 9 HLSL file, every function slot at its default, and `programs.tsv`
    /// listing each pass stage's file, entry, target, technique and pass; then print the
    /// counts and each program refused.
    Programs(source::ProgramsArgs),
    /// Reverse-map a shader package's `SHADER` records and programs back to `.mfx`
    /// `(technique, pass)` candidates using `SHADER::resources`, `CTAB`, `playout`, and
    /// `SHADER::desc`.
    Reverse(reverse::ReverseArgs),
}

/// The arguments of `shader extract`.
#[derive(Args, Debug)]
struct ExtractArgs {
    /// The `.spkg` file.
    package: PathBuf,
    /// The folder the programs and `programs.json` go to.
    #[arg(short = 'o', long)]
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
    /// Client folder (`nativePC` or `rom`), or `DDON_CLIENT_DIR` with no value, to resolve
    /// material requests against the package table in `programs.json`.
    #[arg(long, num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
}

/// The arguments of `shader pack`.
#[derive(Args, Debug)]
struct PackArgs {
    /// The `.spkg` file the programs were extracted from.
    package: PathBuf,
    /// The folder `extract` wrote.
    folder: PathBuf,
    /// The package to write.
    #[arg(short = 'o', long)]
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
    /// `SHADER` records referencing this program via the package's table (`Package::shader`).
    shaders: Vec<ShaderEntry>,
}

/// One `SHADER` record referencing a program in `programs.json`.
#[derive(Debug, Serialize)]
struct ShaderEntry {
    /// Index of the `SHADER` record in `Package::shaders`.
    index: usize,
    /// `SHADER::desc`.
    desc: u32,
    /// `SHADER::pvs`.
    pvs: u64,
    /// `SHADER::pps`.
    pps: u64,
    /// `SHADER::playout`.
    playout: u64,
    /// Request IDs in `Package::tables` resolving to this shader via `Package::shader`.
    request_ids: Vec<String>,
    /// Material requests that hit this shader's request IDs in the package table.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hits: Vec<MaterialHitEntry>,
}

/// A material request that hit a package table entry in `programs.json`.
#[derive(Clone, Debug, Serialize)]
struct MaterialHitEntry {
    request_id: String,
    technique: String,
    pass: usize,
    switches: SwitchValuesEntry,
}

/// Draw-state and material switch values for a material request hit.
#[derive(Clone, Debug, Serialize)]
struct SwitchValuesEntry {
    weights: u8,
    placement: &'static str,
    scene_pass: u32,
    lambert: &'static str,
    color: &'static str,
    lighting: &'static str,
    alpha_test: String,
    fog: &'static str,
    ambient_mask: &'static str,
    instancing: &'static str,
    dissolve: &'static str,
    layouts: [u32; 4],
    encode_targets: u32,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    function_slots: BTreeMap<String, String>,
}

impl MaterialHitEntry {
    fn from_hit(hit: &MaterialHit) -> Self {
        Self {
            request_id: format!("{:016x}", hit.request_id),
            technique: hit.technique.clone(),
            pass: hit.pass,
            switches: SwitchValuesEntry::from_hit(hit),
        }
    }
}

impl SwitchValuesEntry {
    fn from_hit(hit: &MaterialHit) -> Self {
        let draw: DrawState = hit.draw;
        let placement = match draw.placement {
            Placement::World => "world",
            Placement::Fixed => "fixed",
        };
        let lambert = match draw.lambert {
            Lambert::Full => "full",
            Lambert::Half => "half",
        };
        let color = match draw.color {
            ColorSpace::Linear => "linear",
            ColorSpace::Srgb => "srgb",
        };
        let lighting = match draw.lighting {
            Lighting::Forward => "forward",
            Lighting::Deferred(DeferredLight::SeparateSpecular) => "deferred_separate_specular",
            Lighting::Deferred(DeferredLight::ApproximateSpecular) => {
                "deferred_approximate_specular"
            }
            Lighting::Deferred(DeferredLight::Monochrome) => "deferred_monochrome",
            Lighting::Tangent => "tangent",
        };
        let alpha_test = match draw.alpha_test {
            AlphaTest::Off => "off".to_owned(),
            AlphaTest::Compare(func) => format!("compare({func})"),
            AlphaTest::Coverage => "coverage".to_owned(),
        };
        let fog = match draw.fog {
            Fog::Default => "default",
            Fog::Uber => "uber",
        };
        let ambient_mask = match draw.ambient_mask {
            AmbientMask::Off => "off",
            AmbientMask::On => "on",
        };
        let instancing = match draw.instancing {
            Instancing::Off => "off",
            Instancing::On => "on",
        };
        let dissolve = match draw.dissolve {
            Dissolve::Own => "own",
            Dissolve::Texture => "texture",
        };
        Self {
            weights: draw.weights,
            placement,
            scene_pass: draw.scene_pass,
            lambert,
            color,
            lighting,
            alpha_test,
            fog,
            ambient_mask,
            instancing,
            dissolve,
            layouts: hit.layouts,
            encode_targets: hit.encode_targets,
            function_slots: hit.function_slots.clone(),
        }
    }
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

pub(crate) fn run(
    args: &ShaderArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match &args.command {
        ShaderCommand::Extract(args) => extract(args, context, out),
        ShaderCommand::Pack(args) => pack(args, out),
        ShaderCommand::Replace(args) => replace::run_replace(args, out),
        ShaderCommand::Add(args) => add::run(args, out),
        ShaderCommand::Mfx(args) => mfx::run(args, out),
        ShaderCommand::Compile(args) => replace::run_compile(args, out),
        ShaderCommand::Hlsl(args) => hlsl::run(args, out),
        ShaderCommand::Naga(args) => naga::run(args, out),
        ShaderCommand::Source(args) => source::run(args, out),
        ShaderCommand::Programs(args) => source::run_programs(args, context, out),
        ShaderCommand::Reverse(args) => reverse::run(args, context, out),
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

/// Resolves a client folder from `--client` / `DDON_CLIENT_DIR` and opens its archive index.
pub(super) fn open_client_index(
    client_arg: Option<&PathBuf>,
    context: &Context,
) -> Result<(ClientFolder, Cipher, FsSource, ddon_client_fs::ArchiveIndex), Failure> {
    let folder = match client_arg {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let dirs = match folder {
        ClientFolder::Available(ref dirs) => dirs.clone(),
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let source = FsSource::client(&dirs);
    let build = crate::client_build(&dirs)?;
    let mode = if crate::index::is_real_fs(context) {
        crate::index::CacheMode::Use
    } else {
        crate::index::CacheMode::Uncached
    };
    let index = crate::index::cached_index(
        &source,
        &dirs.rom,
        crate::index::CacheKind::Client,
        mode,
        &cipher,
        build,
    )?;
    Ok((folder, cipher, source, index))
}

fn material_hits_by_shader(
    client: Option<&Option<PathBuf>>,
    package: &Package,
    context: &Context,
) -> Result<BTreeMap<usize, Vec<MaterialHitEntry>>, Failure> {
    let Some(client_arg) = client else {
        return Ok(BTreeMap::new());
    };
    let (_, cipher, source, index) = open_client_index(client_arg.as_ref(), context)?;
    let effect = read_effect(&source).map_err(|error| Failure::Refused(error.to_string()))?;
    let report = reach_package(&effect, package, &index, &source, &cipher)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    let mut by_shader: BTreeMap<usize, Vec<MaterialHitEntry>> = BTreeMap::new();
    for hit in &report.hits {
        by_shader
            .entry(hit.shader_index)
            .or_default()
            .push(MaterialHitEntry::from_hit(hit));
    }
    Ok(by_shader)
}

fn shader_entries(
    refs: &[ShaderRecordRef],
    hits_by_shader: &BTreeMap<usize, Vec<MaterialHitEntry>>,
) -> Vec<ShaderEntry> {
    refs.iter()
        .map(|record| ShaderEntry {
            index: record.shader_index,
            desc: record.desc,
            pvs: record.pvs,
            pps: record.pps,
            playout: record.playout,
            request_ids: record
                .request_ids
                .iter()
                .map(|id| format!("{id:016x}"))
                .collect(),
            hits: hits_by_shader
                .get(&record.shader_index)
                .cloned()
                .unwrap_or_default(),
        })
        .collect()
}

fn extract(args: &ExtractArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let shader_package = read_package(&args.package, args.layout)?;
    let package = programs_of(&shader_package)?;
    let listed = package.listed();
    let refs_by_program = package_shader_refs(package);
    let hits_by_shader = material_hits_by_shader(args.client.as_ref(), package, context)?;
    let disassembler = if args.disasm {
        Disassembler::find(args.fxc.as_deref())
    } else {
        Disassembler::NotAsked
    };
    std::fs::create_dir_all(&args.out).map_err(Failure::Output)?;
    let programs = listed
        .par_iter()
        .map(|listed| {
            let file = file_name(listed);
            let path = args.out.join(&file);
            std::fs::write(&path, &listed.program.code)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let shaders = refs_by_program
                .get(&listed.index)
                .map_or_default(|refs| shader_entries(refs, &hits_by_shader));
            Ok(ProgramEntry {
                index: listed.index,
                stage: listed.stage.short(),
                offset: listed.offset,
                size: listed.program.code.len(),
                file,
                stream: StreamEntry::of(&listed.program.code),
                disassembly: disassembler.disassemble(&path),
                shaders,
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
    let bytes = std::fs::read(&args.package).map_err(Failure::Input)?;
    let (packed, count) = pack_folder(&bytes, &args.folder, args.layout)
        .map_err(|what| Failure::Refused(format!("{}: {what}", args.package.display())))?;
    inputs::write(&args.out, &packed).map_err(Failure::Output)?;
    writeln!(out, "wrote {} ({count} programs)", args.out.display())?;
    Ok(())
}

/// Packs `base` (an `.spkg` shader package) with the programs listed in `<folder>/programs.json`.
pub(crate) fn pack_folder(
    base: &[u8],
    folder: &Path,
    layout: Layout,
) -> Result<(Vec<u8>, usize), String> {
    let mut package = ShaderPackage::read(base, layout).map_err(|error| error.to_string())?;
    let listing_path = folder.join("programs.json");
    let text = std::fs::read(&listing_path)
        .map_err(|error| format!("{}: {error}", listing_path.display()))?;
    let listing: PackListing = serde_json::from_slice(&text)
        .map_err(|error| format!("{}: {error}", listing_path.display()))?;
    let core = package
        .package_mut()
        .ok_or_else(|| "the package's version is kept as bytes".to_owned())?;
    let count = core.listed().len();
    let indexes: Vec<usize> = listing.programs.iter().map(|entry| entry.index).collect();
    if indexes != (0..count).collect::<Vec<_>>() {
        return Err(format!(
            "{}: lists programs {}; the package has {count}, each once in order",
            listing_path.display(),
            indexes.len()
        ));
    }
    for entry in &listing.programs {
        let path = folder.join(&entry.file);
        let code = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        core.replace(entry.index, code)
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    let bytes = package.write(layout).map_err(|error| error.to_string())?;
    Ok((bytes, count))
}

/// Verifies every program in `built` matches the file listed in `<folder>/programs.json`.
pub(crate) fn verify_packed_folder(
    built: &[u8],
    folder: &Path,
    layout: Layout,
) -> Result<(bool, usize), String> {
    let package = ShaderPackage::read(built, layout).map_err(|error| error.to_string())?;
    let core = package
        .package()
        .ok_or_else(|| "the package's version is kept as bytes".to_owned())?;
    let listed = core.listed();
    let listing_path = folder.join("programs.json");
    let text = std::fs::read(&listing_path)
        .map_err(|error| format!("{}: {error}", listing_path.display()))?;
    let listing: PackListing = serde_json::from_slice(&text)
        .map_err(|error| format!("{}: {error}", listing_path.display()))?;
    let count = listed.len();
    let indexes: Vec<usize> = listing.programs.iter().map(|entry| entry.index).collect();
    if indexes != (0..count).collect::<Vec<_>>() {
        return Ok((false, count));
    }
    for (item, entry) in listed.iter().zip(&listing.programs) {
        let path = folder.join(&entry.file);
        let code = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        if item.program.code != code {
            return Ok((false, count));
        }
    }
    Ok((true, count))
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

/// Parses a 64-bit id in decimal or `0x`-prefixed hexadecimal.
pub(super) fn parse_u64_id(text: &str) -> Result<u64, String> {
    let trimmed = text.trim();
    let parsed = match trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => trimmed.parse::<u64>(),
    };
    parsed.map_err(|error| format!("{text}: invalid 64-bit id ({error})"))
}

/// Reads an `.mfx` effect file and ensures its version is parsed rather than kept as bytes.
pub(super) fn read_effect_file(
    path: &Path,
    layout: Layout,
) -> Result<ddon_client::shader::Shader, Failure> {
    let bytes = std::fs::read(path).map_err(Failure::Input)?;
    let shader = ddon_client::shader::Shader::read(&bytes, layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    if shader.effect().is_none() {
        return Err(Failure::Refused(format!(
            "{}: an effect file of this version is kept as bytes",
            path.display()
        )));
    }
    Ok(shader)
}
