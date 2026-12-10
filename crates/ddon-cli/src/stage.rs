//! `stage deps <number> [--client <dir>] [--json] [--strict | --strict-applied]`: a stage's
//! whole dependency tree, through the client's archive index.
//!
//! The stage list (`scr\stage_list`, rStageList) holds the stage by its number and the index of
//! its name in the stage names' messages (`ui\00_message\common\stage_list`, rGUIMessage). The
//! stage info is the rStageInfo entry whose `mStageNo` is the number; its archive is the
//! stage's own, looked in first. The tree walks what the stage info names, and beside it each
//! entry of the archives in the `lot` folder beside the stage's archive: its layouts.
//!
//! The output is a `stage` line (the number, the name and the stage info), then the tree: as
//! JSON with `--json`, else a line for each node missing or not applied; then the
//! `completeness` line. `--strict` counts each missing node but one drawn at run time as a
//! finding, `--strict-applied` each node not applied too; a finding exits 1.
//!
//! `stage export` places the same tree as one glTF scene ([`export`]).

mod export;
mod groups;
mod import;
mod scene_meshes;
mod sidecar;

use crate::model::lookup::{self, Client};
use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::EFFECT_FILE;
use ddon_client::index::{ByteSource, StageTree, stage_tree};
use ddon_client::shader::{Effect, Shader};
use ddon_client::stage_events::{StageEvents, stage_events};
use ddon_client_fs::{ClientArchives, ClientFolder, Strictness};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The stage commands.
#[derive(Subcommand, Debug)]
pub(crate) enum StageCommand {
    /// Print a stage's dependency tree: what its stage info names, its layouts and their
    /// objects, each node missing or not applied, and the completeness line.
    Deps(DepsArgs),
    /// Write a stage as one glTF scene: its scenery, the objects its layouts place (each
    /// model written once and drawn at each placement) and its collision, each a layer of its
    /// own; then list each model, each resource missing or not applied, and the completeness
    /// line.
    Export(export::ExportArgs),
    /// Write an edited scene of `stage export` as a mod: each object moved in the scene into
    /// its layout record, and each scenery or object model whose files changed; refuse a new or
    /// deleted object and an edited collision file by name.
    Import(import::ImportArgs),
    /// Print every event call in a stage's `rAIFSM` files, enriched with the event register
    /// and event archive presence.
    Events(EventsArgs),
}

/// `stage events`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct EventsArgs {
    /// The stage's number (`mStageNo`).
    number: u32,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// Print the stage's events as JSON.
    #[arg(long)]
    json: bool,
}

/// `stage deps`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct DepsArgs {
    /// The stage's number in the stage list (`mStageNo`).
    number: u32,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// Print the tree as JSON.
    #[arg(long)]
    json: bool,
    /// Exit 1 on each missing node but one drawn at run time.
    #[arg(long)]
    strict: bool,
    /// As `--strict`, and on each node not applied.
    #[arg(long)]
    strict_applied: bool,
}

impl DepsArgs {
    fn strictness(&self) -> Strictness {
        if self.strict_applied {
            Strictness::MissingAndNotApplied
        } else if self.strict {
            Strictness::Missing
        } else {
            Strictness::Lenient
        }
    }
}

/// Runs a stage command.
pub(crate) fn run(
    command: &StageCommand,
    context: &Context,
    given: Option<ddon_client::BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        StageCommand::Deps(args) => deps(args, context, out),
        StageCommand::Export(args) => export::export(args, context, out),
        StageCommand::Import(args) => import::import(args, given, out),
        StageCommand::Events(args) => events(args, context, out),
    }
}

/// The `stage` line of `stage`: its number, its name and its stage info.
fn line(stage: &StageTree, out: &mut impl Write) -> Result<(), Failure> {
    writeln!(
        out,
        "stage\t{}\t{}\t{}",
        stage.number,
        stage.name.as_deref().unwrap_or(""),
        stage.root
    )?;
    Ok(())
}

/// The dependency tree of stage `number` of `client`; the textures' slots named where
/// `effect` reads.
fn resolve(
    client: &Client,
    cipher: &Cipher,
    effect: Option<&Effect>,
    number: u32,
) -> Result<StageTree, Failure> {
    let archives = ClientArchives {
        index: &client.index,
        source: &client.source,
        cipher,
        own: None,
    };
    stage_tree(
        archives,
        Some(&client.source as &dyn ByteSource),
        effect,
        number,
    )
    .map_err(Failure::Refused)
}

/// Resolves the client folder and opens the PC archive cipher.
fn open_client(client: Option<&PathBuf>, context: &Context) -> Result<(Client, Cipher), Failure> {
    let folder = match client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let Some(client) = lookup::client(Some(folder))? else {
        return Err(Failure::Refused("no client folder".to_owned()));
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    Ok((client, cipher))
}

/// `stage deps`.
fn deps(args: &DepsArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let (client, cipher) = open_client(args.client.as_ref(), context)?;
    let effect = effect(&client.dirs.native);
    let resolved = resolve(&client, &cipher, effect.as_ref(), args.number)?;
    line(&resolved, out)?;
    if args.json {
        serde_json::to_writer_pretty(&mut *out, &resolved.tree)
            .map_err(|error| Failure::Refused(error.to_string()))?;
        writeln!(out)?;
    }
    match lookup::report(&resolved.tree, "stage", args.strictness(), out)? {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// `stage events`.
fn events(args: &EventsArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let (client, cipher) = open_client(args.client.as_ref(), context)?;
    let archives = ClientArchives {
        index: &client.index,
        source: &client.source,
        cipher: &cipher,
        own: None,
    };
    let resolved = stage_events(
        archives,
        Some(&client.source as &dyn ByteSource),
        args.number,
    )
    .map_err(|error| Failure::Refused(error.to_string()))?;
    if args.json {
        serde_json::to_writer_pretty(&mut *out, &resolved)
            .map_err(|error| Failure::Refused(error.to_string()))?;
        writeln!(out)?;
        return Ok(());
    }
    write_events_tsv(&resolved, out)
}

fn write_events_tsv(events: &StageEvents, out: &mut impl Write) -> Result<(), Failure> {
    writeln!(
        out,
        "stage\t{}\t{}\t{}",
        events.number,
        events.name.as_deref().unwrap_or(""),
        events.archives.join(",")
    )?;
    writeln!(
        out,
        "fsm\tnode\taction\tevent\tstage_no\tevent_no\tid\ttype\tflags\tarchive\tnpcs"
    )?;
    for call in &events.calls {
        let event_name = call
            .event_name
            .map_or_else(|| "-".to_owned(), |name| name.to_string());
        let (id, kind, flags) = match &call.registered {
            Some(reg) => (
                reg.id.to_string(),
                reg.kind.to_string(),
                reg.flags.to_string(),
            ),
            None => ("-".to_owned(), "-".to_owned(), "-".to_owned()),
        };
        let archive = call.archive.as_deref().unwrap_or("no archive");
        let npcs = if call.npc_ids.is_empty() {
            "-".to_owned()
        } else {
            call.npc_ids
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        writeln!(
            out,
            "{}\t{}\t{}\t{event_name}\t{}\t{}\t{id}\t{kind}\t{flags}\t{archive}\t{npcs}",
            call.fsm_path, call.node, call.action, call.stage_no, call.event_no
        )?;
    }
    let registered_count = events
        .calls
        .iter()
        .filter(|call| call.registered.is_some())
        .count();
    let archive_count = events
        .calls
        .iter()
        .filter(|call| call.archive.is_some())
        .count();
    writeln!(out, "total\tfsms\t{}", events.fsm_count)?;
    writeln!(out, "total\tcalls\t{}", events.calls.len())?;
    writeln!(out, "total\tregistered\t{registered_count}")?;
    writeln!(out, "total\tarchive\t{archive_count}")?;
    Ok(())
}

/// The native folder's effect file, where it reads: it names the textures' slots.
fn effect(native: &Path) -> Option<Effect> {
    let bytes = std::fs::read(native.join(EFFECT_FILE)).ok()?;
    Shader::read(&bytes, Layout::Pc).ok()?.effect().cloned()
}
