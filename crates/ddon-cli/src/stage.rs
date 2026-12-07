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

/// `stage deps`.
fn deps(args: &DepsArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let folder = match &args.client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let Some(client) = lookup::client(Some(folder))? else {
        return Err(Failure::Refused("no client folder".to_owned()));
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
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

/// The native folder's effect file, where it reads: it names the textures' slots.
fn effect(native: &Path) -> Option<Effect> {
    let bytes = std::fs::read(native.join(EFFECT_FILE)).ok()?;
    Shader::read(&bytes, Layout::Pc).ok()?.effect().cloned()
}
