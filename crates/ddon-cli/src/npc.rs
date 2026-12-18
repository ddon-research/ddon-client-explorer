//! `npc export <id> [--look <n>] [--client <dir>] [--strict | --strict-applied] --out <dir>`: an
//! NPC as the game draws one of its looks, from the client's archives alone.

use crate::model::client;
use crate::model::lookup::{self, StrictArgs};
use crate::model::write_files;
use crate::{Context, Failure, inputs};
use clap::{Args, Subcommand};
use ddon_export::npc;
use std::io::Write;
use std::path::PathBuf;

/// The NPC commands.
#[derive(Subcommand, Debug)]
pub(crate) enum NpcCommand {
    /// Write an NPC as the game draws one of its looks: each model in a folder of its own with
    /// its sidecar, and one glTF scene of them all on the body's skeleton; then list each part,
    /// each resource missing or not applied, and the completeness line.
    Export(ExportArgs),
}

/// `npc export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The NPC's id in the NPC ledger.
    id: u32,
    /// The look: the number of its equipment file, `n<id>_<look>.ned`.
    #[arg(long, default_value_t = 0)]
    look: u32,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// The folder to write the parts and the scene in.
    #[arg(short = 'o', long)]
    out: PathBuf,
    #[command(flatten)]
    strict: StrictArgs,
}

/// Runs an NPC command.
pub(crate) fn run(
    command: &NpcCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        NpcCommand::Export(args) => export(args, context, out),
    }
}

fn export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let opened = client::open(args.client.as_ref(), context)?;
    let files = opened.files()?;
    let source = npc::Source {
        index: &files.client.index,
        source: &files.client.source,
        cipher: files.cipher,
        effect: files.effect,
        layout: files.layout,
    };
    let exported = npc::export(&source, args.id, args.look)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    for line in &exported.report {
        writeln!(out, "{line}")?;
    }
    for part in &exported.parts {
        let path = args
            .out
            .join(&part.label)
            .join(format!("{}.gltf", part.label));
        let mut lines = Vec::new();
        write_files(&path, &part.label, &part.model, &mut lines)?;
        let shown = match &part.drawn {
            Some(drawn) => format!("{drawn:?}"),
            None => "every part".to_owned(),
        };
        writeln!(out, "part\t{}\t{}\tdraws {shown}", part.label, part.shown)?;
        out.write_all(&lines)?;
    }
    let scene_path = args.out.join(format!("{}.gltf", exported.name));
    inputs::write(&scene_path, &exported.scene).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", scene_path.display())?;
    for note in &exported.notes {
        writeln!(out, "note\t{note}")?;
    }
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
