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

use crate::model::lookup::{self, Client};
use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{EFFECT_FILE, Reading, ResourceKey};
use ddon_client::gui_message::GuiMessage;
use ddon_client::shader::{Effect, Shader};
use ddon_client::stage_info::StageInfo;
use ddon_client::stage_list::{Info, StageList};
use ddon_client_fs::{ClientArchives, ClientFolder, Holder, Resolver, Strictness};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The stage list's path in the archives.
const STAGE_LIST: &str = "scr\\stage_list";
/// The stage names' message file's path in the archives.
const STAGE_NAMES: &str = "ui\\00_message\\common\\stage_list";

/// The stage commands.
#[derive(Subcommand, Debug)]
pub(crate) enum StageCommand {
    /// Print a stage's dependency tree: what its stage info names, its layouts and their
    /// objects, each node missing or not applied, and the completeness line.
    Deps(DepsArgs),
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
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        StageCommand::Deps(args) => deps(args, context, out),
    }
}

/// The key of the resource of class `class` at `path`.
fn key(class: &str, path: &str) -> Result<ResourceKey, Failure> {
    ResourceKey::of_class(class, path)
        .ok_or_else(|| Failure::Refused(format!("{class} has no DTI id")))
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
    let rom = client.dirs.rom.clone();
    let read = move |archive: &Path, offset: u64, len: usize| {
        ddon_client_fs::read_range(&rom.join(archive), offset, len)
    };
    let mut resolver = Resolver {
        native: Some(client.dirs.native.clone()),
        archives: Some(ClientArchives {
            index: &client.index,
            read: &read,
            cipher: &cipher,
            own: None,
        }),
        ..Resolver::default()
    };
    let stage = listed(&resolver, args.number)?;
    let name = name(&resolver, stage.message_id);
    let info = stage_info(&client, &read, &cipher, args.number)?;
    let own = client.index.archive_of(info);
    let layouts = ddon_client_fs::layouts(&client.index, own);
    let objects = ddon_client_fs::object_table(&resolver)
        .map_err(|why| Failure::Refused(format!("the object parameter table: {why}")))?;
    let effect = effect(&client.dirs.native);
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(own);
    }
    let reading = Reading {
        layout: Layout::Pc,
        effect: effect.as_ref(),
        objects: Some(&objects),
    };
    let root = key(StageInfo::CLASS, &info.info.path_text())?;
    let tree = resolver.tree_with(&root, layouts, &reading);
    writeln!(
        out,
        "stage\t{}\t{}\t{root}",
        args.number,
        name.as_deref().unwrap_or("")
    )?;
    if args.json {
        serde_json::to_writer_pretty(&mut *out, &tree)
            .map_err(|error| Failure::Refused(error.to_string()))?;
        writeln!(out)?;
    }
    match lookup::report(&tree, "stage", args.strictness(), out)? {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// The record of stage `number` in the stage list.
fn listed(resolver: &Resolver<'_>, number: u32) -> Result<Info, Failure> {
    let lookup = resolver.lookup(&key(StageList::CLASS, STAGE_LIST)?);
    let bytes = lookup
        .bytes
        .map_err(|why| Failure::Refused(format!("the stage list: {why}")))?;
    let list = match StageList::read(&bytes, Layout::Pc) {
        Ok(StageList::V34(list)) => list,
        Ok(StageList::Unknown { version, .. }) => {
            return Err(Failure::Refused(format!(
                "the stage list's version {version} has no layout here"
            )));
        }
        Err(error) => return Err(Failure::Refused(format!("the stage list: {error}"))),
    };
    list.by_stage_no(number)
        .copied()
        .ok_or_else(|| Failure::Refused(format!("no stage {number} in the stage list")))
}

/// The stage's name: message `message_id` of the stage names, where it reads.
fn name(resolver: &Resolver<'_>, message_id: u32) -> Option<String> {
    let bytes = resolver
        .lookup(&ResourceKey::of_class(GuiMessage::CLASS, STAGE_NAMES)?)
        .bytes
        .ok()?;
    let GuiMessage::V10302(package) = GuiMessage::read(&bytes, Layout::Pc).ok()? else {
        return None;
    };
    let message = package.messages.get(usize::try_from(message_id).ok()?)?;
    Some(String::from_utf8_lossy(message.as_bytes()).into_owned())
}

/// The stage info entry whose `mStageNo` is `number`, the first in path order.
fn stage_info<'a>(
    client: &'a Client,
    read: &ddon_client_fs::ReadRange<'_>,
    cipher: &Cipher,
    number: u32,
) -> Result<&'a Holder, Failure> {
    ddon_client_fs::stage_infos(&client.index)
        .into_iter()
        .find(|holder| {
            let Ok(bytes) = client.index.read_entry(holder, read, cipher) else {
                return false;
            };
            matches!(
                StageInfo::read(&bytes, Layout::Pc),
                Ok(StageInfo::V81(info)) if u32::try_from(info.stage_no) == Ok(number)
            )
        })
        .ok_or_else(|| Failure::Refused(format!("no stage info of stage {number}")))
}

/// The native folder's effect file, where it reads: it names the textures' slots.
fn effect(native: &Path) -> Option<Effect> {
    let bytes = std::fs::read(native.join(EFFECT_FILE)).ok()?;
    Shader::read(&bytes, Layout::Pc).ok()?.effect().cloned()
}
