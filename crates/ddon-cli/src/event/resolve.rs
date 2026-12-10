//! `event resolve`: resolves an event's `.sdl` timelines, units, referenced resources,
//! transitive dependencies, and completeness summary through the client's archives and native
//! folder.

use crate::model::lookup::{self, Client};
use crate::{Context, Failure};
use clap::Args;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::EFFECT_FILE;
use ddon_client::event::{EventRequest, EventResolution, ResolutionSource, resolve_event_request};
use ddon_client::event_list::EventName;
use ddon_client::index::ByteSource;
use ddon_client::resolve::{Origin, Status};
use ddon_client::shader::{Effect, Shader};
use ddon_client_fs::{ClientArchives, ClientFolder, Strictness};
use std::io::Write;
use std::path::{Path, PathBuf};

/// `event resolve`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ResolveArgs {
    /// The event identifier (`stNNNNevMMM`) or its archive path, or omitted when `--timeline`
    /// names explicit `.sdl` paths.
    #[arg(value_name = "EVENT")]
    event: Option<String>,
    /// A `.sdl` timeline path inside the event archive or the client's archives; repeatable.
    #[arg(long)]
    timeline: Vec<String>,
    /// The event archive under `rom` searched first; defaults to `event/stNNNN/stNNNNevMMM.arc`.
    #[arg(long)]
    archive: Option<String>,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long, alias = "rom")]
    client: Option<PathBuf>,
    /// An archive under `rom` taken as loaded, looked in after the event's own; repeatable,
    /// in order.
    #[arg(long)]
    loaded: Vec<String>,
    /// Print the resolution report as JSON.
    #[arg(long)]
    json: bool,
    /// Exit 1 on each missing node but one drawn at run time.
    #[arg(long)]
    strict: bool,
    /// As `--strict`, and on each node not applied.
    #[arg(long)]
    strict_applied: bool,
}

impl ResolveArgs {
    const fn strictness(&self) -> Strictness {
        if self.strict_applied {
            Strictness::MissingAndNotApplied
        } else if self.strict {
            Strictness::Missing
        } else {
            Strictness::Lenient
        }
    }
}

/// Runs `event resolve`.
pub(crate) fn run(
    args: &ResolveArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let request = build_request(args)?;
    let folder = match &args.client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let Some(client) = lookup::client(Some(folder))? else {
        return Err(Failure::Refused("no client folder".to_owned()));
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let effect = load_effect(&client.dirs.native);
    let resolved = resolve(&client, &cipher, effect.as_ref(), &request)?;
    if args.json {
        serde_json::to_writer_pretty(&mut *out, &resolved)
            .map_err(|error| Failure::Refused(error.to_string()))?;
        writeln!(out)?;
    } else {
        write_text(&resolved, out)?;
    }
    match resolved.completeness.counts.findings(args.strictness()) {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

fn build_request(args: &ResolveArgs) -> Result<EventRequest, Failure> {
    let event = match &args.event {
        Some(raw) => {
            let parsed = EventName::parse(raw)
                .or_else(|| EventName::of_archive(&raw.replace('\\', "/")))
                .ok_or_else(|| {
                    Failure::Refused(format!("{raw}: expected event identifier stNNNNevMMM"))
                })?;
            Some(parsed)
        }
        None => None,
    };
    if event.is_none() && args.timeline.is_empty() && args.archive.is_none() {
        return Err(Failure::Refused(
            "event resolve needs an event identifier (stNNNNevMMM) or --timeline".to_owned(),
        ));
    }
    Ok(EventRequest {
        event,
        archive: args.archive.clone(),
        timelines: args.timeline.clone(),
        loaded: args.loaded.clone(),
    })
}

fn resolve(
    client: &Client,
    cipher: &Cipher,
    effect: Option<&Effect>,
    request: &EventRequest,
) -> Result<EventResolution, Failure> {
    let archives = ClientArchives {
        index: &client.index,
        source: &client.source,
        cipher,
        own: None,
    };
    resolve_event_request(
        archives,
        Some(&client.source as &dyn ByteSource),
        effect,
        request,
    )
    .map_err(Failure::Refused)
}

fn load_effect(native: &Path) -> Option<Effect> {
    let bytes = std::fs::read(native.join(EFFECT_FILE)).ok()?;
    Shader::read(&bytes, Layout::Pc).ok()?.effect().cloned()
}

fn write_text(resolved: &EventResolution, out: &mut impl Write) -> Result<(), Failure> {
    writeln!(
        out,
        "event\t{}\t{}\t{}",
        resolved.event.as_deref().unwrap_or("-"),
        resolved.own_archive.as_deref().unwrap_or("-"),
        resolved.timelines.len(),
    )?;
    if let Some(record) = &resolved.record {
        writeln!(
            out,
            "record\t{}\t{}\t{}\t{}",
            record.id, record.kind, record.flags, record.fname
        )?;
    }
    for timeline in &resolved.timelines {
        write_timeline(timeline, out)?;
    }
    write_completeness(resolved, out)
}

fn write_timeline(
    timeline: &ddon_client::event::TimelineResolution,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let tl_key = timeline.key.to_string();
    writeln!(
        out,
        "timeline\t{tl_key}\t{}",
        origin_label(&timeline.origin)
    )?;
    for unit in &timeline.units {
        let class_text = unit
            .class
            .clone()
            .unwrap_or_else(|| format!("0x{:08x}", unit.dti_id));
        writeln!(
            out,
            "unit\t{tl_key}\t{}\t{}\t{class_text}\t{}",
            unit.track_index, unit.name, unit.role
        )?;
        for res in &unit.resources {
            writeln!(
                out,
                "resource\t{tl_key}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                unit.name,
                res.property,
                res.key,
                res.class.as_deref().unwrap_or("-"),
                res.category,
                res.scope,
                status_label(res.status),
                origin_label(&res.origin),
            )?;
            for dep in &res.transitive {
                writeln!(
                    out,
                    "transitive\t{tl_key}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    unit.name,
                    res.property,
                    dep.edge_path,
                    dep.key,
                    dep.class.as_deref().unwrap_or("-"),
                    dep.category,
                    dep.scope,
                    status_label(dep.status),
                    origin_label(&dep.origin),
                )?;
            }
        }
    }
    Ok(())
}

pub(super) fn write_completeness(
    resolved: &EventResolution,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let comp = &resolved.completeness;
    for entry in &comp.resolved {
        writeln!(
            out,
            "resolved\t{}\t{}\t{}\t{}\t{}",
            entry.key,
            entry.category,
            entry.scope,
            source_label(entry.source),
            entry.location,
        )?;
    }
    for entry in &comp.missing {
        writeln!(
            out,
            "missing\t{}\t{}\t{}\t{}\t{}",
            entry.key,
            entry.category,
            entry.scope,
            entry.reason,
            entry.referenced_by.join(", "),
        )?;
    }
    for entry in &comp.not_applied {
        writeln!(
            out,
            "not-applied\t{}\t{}\t{}\t{}",
            entry.key,
            entry.category,
            entry.reasons.join("; "),
            entry.location,
        )?;
    }
    for (category, keys) in &comp.non_exported {
        let joined: Vec<String> = keys.iter().map(ToString::to_string).collect();
        writeln!(
            out,
            "non-exported\t{category}\t{}\t{}",
            keys.len(),
            joined.join(", "),
        )?;
    }
    for unit in &comp.unrecognized_units {
        writeln!(
            out,
            "unrecognized-unit\t{}\t{}\t0x{:08x}",
            unit.timeline, unit.name, unit.dti_id,
        )?;
    }
    for res in &comp.unrecognized_resources {
        writeln!(
            out,
            "unrecognized-resource\t{}\t0x{:08x}\t{}",
            res.key,
            res.type_id,
            res.referenced_by.join(", "),
        )?;
    }
    writeln!(out, "completeness\t{}", comp.counts)?;
    Ok(())
}

fn origin_label(origin: &Origin) -> String {
    match origin {
        Origin::OwnArchive {
            archive, record, ..
        } => format!("own:{archive}#{record}"),
        Origin::Indexed {
            archive, record, ..
        } => format!("indexed:{archive}#{record}"),
        Origin::Loose { file } => format!("loose:{file}"),
        Origin::RunTimeOnly { holder } => format!("run-time:{holder}"),
        Origin::Absent { .. } => "absent".to_owned(),
    }
}

const fn status_label(status: Status) -> &'static str {
    match status {
        Status::Resolved => "resolved",
        Status::RunTimeOnly => "run-time-only",
        Status::Absent => "absent",
        Status::Unreadable => "unreadable",
        Status::NotApplied => "not-applied",
    }
}

const fn source_label(source: ResolutionSource) -> &'static str {
    match source {
        ResolutionSource::OwnArchive => "own_archive",
        ResolutionSource::Indexed => "indexed",
        ResolutionSource::Loose => "loose",
    }
}
