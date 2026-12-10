//! `event list`, `event resolve`, and `event export`: the client's event register,
//! event dependency resolution, and event scene/timeline/subtitle/audio export.

mod export;
mod resolve;

use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::event_list::{EVENT_FOLDER, EVENT_LIST, Event, EventList, EventName, EventType};
use ddon_client::tbl2::EventParam;
use ddon_client_fs::ClientFolder;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The event commands.
#[derive(Subcommand, Debug)]
pub(crate) enum EventCommand {
    /// Print each event of the client's register: its id, name, type, flags, file path and
    /// whether its archive is there; then each event archive no record names, and the totals.
    List(ListArgs),
    /// Resolve an event's `.sdl` timelines, units, and resource dependencies through the client's
    /// archives and native folder.
    Resolve(resolve::ResolveArgs),
    /// Export an event's timeline JSON, glTF/GLB scene (camera, actors, lights, optional stage),
    /// WebVTT subtitles, and audio cue list.
    Export(export::ExportArgs),
}

/// `event list`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ListArgs {
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long, visible_alias = "client")]
    rom: Option<PathBuf>,
}

/// Runs an event command.
pub(crate) fn run(
    command: &EventCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        EventCommand::List(args) => list(args, context, out),
        EventCommand::Resolve(args) => resolve::run(args, context, out),
        EventCommand::Export(args) => export::run(args, context, out),
    }
}

/// `event list`: one tab-separated line per event, a warning per record the game's lookup
/// never finds, a line per archive with no record, then the totals.
fn list(args: &ListArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let folder = match &args.rom {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let rom = match folder {
        ClientFolder::Available(dirs) => dirs.rom,
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };
    let path = rom.join(EVENT_LIST);
    let bytes = (context.files.read)(&path).map_err(Failure::Input)?;
    let refused =
        |error: ddon_client::Error| Failure::Refused(format!("{}: {error}", path.display()));
    let events =
        EventList::new(&EventParam::read(&bytes, Layout::Pc).map_err(refused)?).map_err(refused)?;
    let archives = archives(&rom, context)?;
    writeln!(out, "id\tname\ttype\tflags\tfname\tarchive")?;
    for event in &events.events {
        line(event, &archives, out)?;
    }
    for shadowed in events.shadowed() {
        writeln!(
            out,
            "warning\t{}\tthe game's lookup finds id {} for the same stage and number",
            shadowed.id, shadowed.first
        )?;
    }
    let named: BTreeSet<EventName> = events.events.iter().map(|event| event.name).collect();
    let unnamed: Vec<&EventName> = archives.difference(&named).collect();
    for name in &unnamed {
        writeln!(out, "no record\t{name}\t{}", name.archive())?;
    }
    totals(&events, &archives, unnamed.len(), out)
}

/// The events whose archives are under `rom/event`.
fn archives(rom: &Path, context: &Context) -> Result<BTreeSet<EventName>, Failure> {
    let files = (context.files.walk)(&rom.join(EVENT_FOLDER)).map_err(Failure::Input)?;
    Ok(files
        .iter()
        .filter_map(|file| EventName::of_archive(&under(file, rom)?))
        .collect())
}

/// A file's path under `rom`, its folders separated by `/`.
fn under(file: &Path, rom: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = file
        .strip_prefix(rom)
        .ok()?
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect();
    Some(parts?.join("/"))
}

/// One event's line.
fn line(
    event: &Event,
    archives: &BTreeSet<EventName>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let archive = if archives.contains(&event.name) {
        "archive"
    } else {
        "no archive"
    };
    writeln!(
        out,
        "{}\t{}\t{}\t{}\t{}\t{archive}",
        event.id,
        event.name,
        event.kind,
        event.flags,
        String::from_utf8_lossy(event.fname.as_bytes())
    )?;
    Ok(())
}

/// The totals: events, each type's, those with and without an archive, the archives with no
/// record.
fn totals(
    events: &EventList,
    archives: &BTreeSet<EventName>,
    unnamed: usize,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let mut kinds = BTreeMap::<EventType, usize>::new();
    for event in &events.events {
        *kinds.entry(event.kind).or_default() += 1;
    }
    let with = events
        .events
        .iter()
        .filter(|event| archives.contains(&event.name))
        .count();
    writeln!(out, "total\tevents\t{}", events.events.len())?;
    for (kind, count) in kinds {
        writeln!(out, "total\t{kind}\t{count}")?;
    }
    writeln!(out, "total\tarchive\t{with}")?;
    writeln!(out, "total\tno archive\t{}", events.events.len() - with)?;
    writeln!(out, "total\tno record\t{unnamed}")?;
    Ok(())
}
