//! `enemy export <id> [--montage <n>] [--erosion <idle|active>] [--client <dir>]
//! [--strict | --strict-applied] --out <dir>`: an enemy as the game draws it when it appears,
//! with its motions, from the client's archives alone.

use crate::model::client;
use crate::model::lookup::{self, StrictArgs};
use crate::model::write_files;
use crate::{Context, Failure, inputs};
use clap::{Args, Subcommand, ValueEnum};
use ddon_export::enemy;
use std::io::Write;
use std::path::PathBuf;

/// The enemy commands.
#[derive(Subcommand, Debug)]
pub(crate) enum EnemyCommand {
    /// Write an enemy as the game draws it when it appears: its model in a folder of its own
    /// with its sidecar, and one glTF scene of the model with the parts its montages draw and
    /// its motion lists as animations; then list the parts, each resource missing or not
    /// applied, and the completeness line.
    Export(ExportArgs),
}

/// `--erosion`: whether the enemy is exported in its idle or active erosion state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum ErosionArg {
    /// Normal idle state (no erosion root scaling).
    Idle,
    /// Active erosion state (applies `mScaleActiveRate` or `1.14` fallback as root node scale).
    Active,
}

impl From<ErosionArg> for enemy::ErosionState {
    fn from(arg: ErosionArg) -> Self {
        match arg {
            ErosionArg::Idle => Self::Idle,
            ErosionArg::Active => Self::Active,
        }
    }
}

/// `enemy export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The enemy id: `0x010100`, `em010100`, or a decimal number.
    #[arg(value_parser = parse_id)]
    id: u32,
    /// The spawn montage, which the server or the layout gives at run time: a number below 5
    /// and below the montage table's length.
    #[arg(long, default_value_t = 0)]
    montage: u32,
    /// Erosion state (`idle` or `active`): `active` scales the root node by the enemy's
    /// `mScaleActiveRate` (or `1.14` when no table overrides it).
    #[arg(long, value_enum, default_value = "idle")]
    erosion: ErosionArg,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// The folder to write the model and the scene in.
    #[arg(short = 'o', long)]
    out: PathBuf,
    #[command(flatten)]
    strict: StrictArgs,
}

fn parse_id(text: &str) -> Result<u32, String> {
    let lower = text.to_ascii_lowercase();
    let parsed = match lower
        .strip_prefix("0x")
        .or_else(|| lower.strip_prefix("em"))
    {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => lower.parse(),
    };
    parsed.map_err(|error| format!("{text}: not an enemy id ({error})"))
}

/// Runs an enemy command.
pub(crate) fn run(
    command: &EnemyCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        EnemyCommand::Export(args) => export(args, context, out),
    }
}

fn export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let opened = client::open(args.client.as_ref(), context)?;
    let files = opened.files()?;
    let source = enemy::Source {
        index: &files.client.index,
        source: &files.client.source,
        cipher: files.cipher,
        effect: files.effect,
        layout: files.layout,
    };
    let exported = enemy::export_with_erosion(&source, args.id, args.montage, args.erosion.into())
        .map_err(|error| Failure::Refused(error.0))?;
    for line in &exported.report {
        writeln!(out, "{line}")?;
    }
    let part_path = args
        .out
        .join(&exported.label)
        .join(format!("{}.gltf", exported.label));
    let mut lines = Vec::new();
    write_files(&part_path, &exported.label, &exported.model, &mut lines)?;
    let shown = match &exported.drawn {
        Some(drawn) => format!("{drawn:?}"),
        None => "every part".to_owned(),
    };
    writeln!(
        out,
        "part\t{}\t{}\tdraws {shown}",
        exported.label, exported.model_shown
    )?;
    if let Some((applied, slots)) = &exported.colours_applied {
        writeln!(
            out,
            "colours\t{}\t{applied}\tmaterials {slots:?}",
            exported.label
        )?;
    }
    out.write_all(&lines)?;
    write_scene(args, &exported, out)?;
    let findings = lookup::report(
        &exported.tree,
        &exported.name,
        args.strict.strictness(),
        out,
    )?;
    match findings {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

fn write_scene(
    args: &ExportArgs,
    exported: &enemy::Exported,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let path = args.out.join(format!("{}.gltf", exported.scene_name));
    inputs::write(&path, &exported.scene).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", path.display())?;
    if let Some(buffer) = &exported.scene_buffer {
        let bin_path = args.out.join(format!("{}.bin", exported.scene_name));
        inputs::write(&bin_path, buffer).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", bin_path.display())?;
    }
    if let Some(sidecar) = &exported.motion_sidecar {
        let json = serde_json::to_vec(sidecar)
            .map_err(|error| Failure::Refused(format!("the sidecar does not write: {error}")))?;
        let sidecar_path = inputs::with_suffix(&path, "ddon-motion.json");
        inputs::write(&sidecar_path, &json).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", sidecar_path.display())?;
    }
    for list in &exported.lists {
        writeln!(
            out,
            "list\t{}\tmotions {}\ttracks {}\td_motion {}",
            list.name, list.motions, list.tracks, list.d_motion
        )?;
        for (index, why) in &list.refused {
            writeln!(out, "not-exported\t{}_{index:03}\t{why}", list.name)?;
        }
    }
    Ok(())
}
