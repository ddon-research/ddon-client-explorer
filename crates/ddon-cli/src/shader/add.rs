//! `shader add`: synthesize and append a new VS/PS shader entry to a PC `.spkg` package.

use super::disasm::{Compiled, Disassembler};
use super::replace::{is_hlsl_extension, is_probable_text};
use super::{parse_u64_id, programs_of, read_effect_file, read_package, write_package};
use crate::Failure;
use clap::Args;
use ddon_client::Layout;
use ddon_client::shader::{Effect, HANDLE_ID_SHIFT, INPUTLAYOUT, object_id};
use ddon_client::shader_package::Package;
use ddon_client::shader_package::synth::{AddedShader, NewShaderEntry, SynthError, UpsertOutcome};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `shader add`.
#[derive(Args, Debug)]
pub(super) struct AddArgs {
    /// The `.spkg` file to append to.
    package: PathBuf,
    /// Compiled vertex shader (`.vso`) or HLSL source (with `--hlsl`).
    #[arg(long)]
    vs: PathBuf,
    /// Compiled pixel shader (`.pso`) or HLSL source (with `--hlsl`).
    #[arg(long)]
    ps: PathBuf,
    /// Effect file (`.mfx`) supplying constant buffers, samplers, textures, and input layouts.
    #[arg(long)]
    effect: PathBuf,
    /// Optional 64-bit request id (decimal or `0x...`) to bind to the new shader entry.
    #[arg(long, value_parser = parse_u64_id)]
    request_id: Option<u64>,
    /// Comma-separated `.mfx` `INPUTLAYOUT` object names for streams 0..4.
    #[arg(long, value_delimiter = ',', conflicts_with = "playout")]
    layout_streams: Vec<String>,
    /// Existing `Package::inputs` (`ia_list`) index to reuse instead of `--layout-streams`.
    #[arg(long, conflicts_with = "layout_streams")]
    playout: Option<usize>,
    /// Compile `--vs` and `--ps` as Direct3D 9 HLSL (`vs_3_0` / `ps_3_0`) via `fxc`.
    #[arg(long)]
    hlsl: bool,
    /// Vertex shader entry point name when `--hlsl` is set.
    #[arg(long, default_value = "main")]
    vs_entry: String,
    /// Pixel shader entry point name when `--hlsl` is set.
    #[arg(long, default_value = "main")]
    ps_entry: String,
    /// The `fxc` to run when `--hlsl` is set; without it, PATH, `DDON_FXC`, or Windows SDK is searched.
    #[arg(long)]
    fxc: Option<PathBuf>,
    /// The `.spkg` file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout the package and effect file are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

pub(super) fn run(args: &AddArgs, out: &mut impl Write) -> Result<(), Failure> {
    if args.layout != Layout::Pc {
        return Err(Failure::Refused(format!(
            "shader add only supports pc layout (got {})",
            args.layout
        )));
    }
    if args.playout.is_none() && args.layout_streams.is_empty() {
        return Err(Failure::Refused(
            "either --layout-streams or --playout is required".into(),
        ));
    }
    if args.layout_streams.len() > 4 {
        return Err(Failure::Refused(format!(
            "--layout-streams accepts at most 4 stream names, got {}",
            args.layout_streams.len()
        )));
    }

    let mut package = read_package(&args.package, args.layout)?;
    let effect_shader = read_effect_file(&args.effect, args.layout)?;
    let effect = effect_shader
        .effect()
        .ok_or_else(|| Failure::Refused(format!("{}: no parsed effect", args.effect.display())))?;

    let layouts = {
        let pkg = programs_of(&package)?;
        resolve_layouts(
            pkg,
            effect,
            &args.effect,
            args.playout,
            &args.layout_streams,
        )?
    };
    let (vs_code, ps_code) = load_stage_programs(args)?;
    let request_ids: Vec<u64> = args.request_id.into_iter().collect();

    let added = {
        let pkg = package
            .package_mut()
            .ok_or_else(|| Failure::Refused("the package's version is kept as bytes".into()))?;
        pkg.add_shader_entry(NewShaderEntry {
            vs_code: &vs_code,
            ps_code: &ps_code,
            layouts,
            effect,
            request_ids: &request_ids,
        })
        .map_err(|error| map_add_error(args, &vs_code, &ps_code, &error))?
    };

    write_add_summary(out, programs_of(&package)?, &added, args.request_id)?;
    write_package(&package, args.layout, &args.out, out)
}

fn resolve_layouts(
    pkg: &Package,
    effect: &Effect,
    effect_path: &Path,
    playout: Option<usize>,
    streams: &[String],
) -> Result<[u32; 4], Failure> {
    if let Some(playout_idx) = playout {
        let input = pkg.inputs.get(playout_idx).ok_or_else(|| {
            Failure::Refused(format!(
                "playout index {playout_idx} is out of bounds for {} input layouts",
                pkg.inputs.len()
            ))
        })?;
        return Ok(input.layouts);
    }
    let mut layouts = [0_u32; 4];
    for (slot, name) in streams.iter().enumerate() {
        let found = effect.objects.iter().flatten().any(|obj| {
            obj.kind == INPUTLAYOUT
                && obj
                    .name
                    .as_ref()
                    .is_some_and(|obj_name| obj_name.as_bytes() == name.as_bytes())
        });
        if !found {
            return Err(Failure::Refused(format!(
                "{}: no INPUTLAYOUT object named `{name}`",
                effect_path.display()
            )));
        }
        layouts[slot] = object_id(name.as_bytes()) << HANDLE_ID_SHIFT;
    }
    Ok(layouts)
}

fn load_stage_programs(args: &AddArgs) -> Result<(Vec<u8>, Vec<u8>), Failure> {
    if !args.hlsl {
        for path in [&args.vs, &args.ps] {
            if is_hlsl_extension(path) {
                return Err(Failure::Refused(format!(
                    "{}: looks like an HLSL source file; pass --hlsl to compile it",
                    path.display()
                )));
            }
        }
        let vs_code = std::fs::read(&args.vs).map_err(Failure::Input)?;
        let ps_code = std::fs::read(&args.ps).map_err(Failure::Input)?;
        return Ok((vs_code, ps_code));
    }

    let _ = std::fs::read(&args.vs).map_err(Failure::Input)?;
    let _ = std::fs::read(&args.ps).map_err(Failure::Input)?;
    let fxc = Disassembler::find_for_compile(args.fxc.as_deref());
    if let Disassembler::Unavailable(why) = &fxc {
        return Err(Failure::Refused(why.clone()));
    }
    let vs_code = compile_stage(&fxc, &args.vs, "vs_3_0", &args.vs_entry)?;
    let ps_code = compile_stage(&fxc, &args.ps, "ps_3_0", &args.ps_entry)?;
    Ok((vs_code, ps_code))
}

fn compile_stage(
    fxc: &Disassembler,
    source: &Path,
    target: &str,
    entry: &str,
) -> Result<Vec<u8>, Failure> {
    match fxc.compile_entry(source, target, entry, None) {
        Compiled::Bytes(bytes) => Ok(bytes),
        Compiled::Failed(err) | Compiled::Unavailable(err) => {
            Err(Failure::Refused(format!("{}: {err}", source.display())))
        }
    }
}

fn map_add_error(args: &AddArgs, vs_code: &[u8], ps_code: &[u8], error: &SynthError) -> Failure {
    if !args.hlsl
        && matches!(error, SynthError::Stream(_))
        && (is_probable_text(vs_code) || is_probable_text(ps_code))
    {
        return Failure::Refused(format!(
            "input looks like HLSL text rather than compiled bytecode; pass --hlsl to compile it ({error})"
        ));
    }
    Failure::Refused(error.to_string())
}

fn write_add_summary(
    out: &mut impl Write,
    pkg: &Package,
    added: &AddedShader,
    request_id: Option<u64>,
) -> Result<(), Failure> {
    let shader = &pkg.shaders[added.shader_index];
    let params_offset = usize::try_from(shader.params.0).unwrap_or(pkg.params.len());
    let params_count = pkg.params.len().saturating_sub(params_offset);
    writeln!(out, "shader_index\t{}", added.shader_index)?;
    writeln!(out, "vs_index\t{}", added.vs_index)?;
    writeln!(out, "ps_index\t{}", added.ps_index)?;
    writeln!(out, "playout_index\t{}", added.playout_index)?;
    writeln!(
        out,
        "params\toffset={}\tcount={params_count}",
        shader.params.0
    )?;
    writeln!(
        out,
        "resources\toffset={}\tcount={}",
        shader.resources.0, shader.resource_num
    )?;
    match (request_id, added.table_outcomes.first()) {
        (Some(id), Some(UpsertOutcome::Inserted { table_index })) => {
            writeln!(out, "request_id\t{id:#018x}\tinserted({table_index})")?;
        }
        (Some(id), Some(UpsertOutcome::Updated { table_index })) => {
            writeln!(out, "request_id\t{id:#018x}\tupdated({table_index})")?;
        }
        _ => writeln!(out, "request_id\tnone")?,
    }
    Ok(())
}
