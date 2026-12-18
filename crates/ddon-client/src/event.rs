//! Event timeline dependency resolution: walks every unit and resource track of an event's
//! `rScheduler` (`.sdl`) timelines, resolves references first in the event archive and then
//! through the client [`ArchiveIndex`], walks transitive sub-resource
//! dependencies, and produces a structured completeness report.

mod classify;
mod report;

pub use classify::{ResourceCategory, ResourceScope, UnitRole};
pub use report::{
    EventCompleteness, MissingEntry, NotAppliedEntry, ResolutionSource, ResolvedEntry,
    UnrecognizedResource, UnrecognizedUnit,
};

use classify::classify_resource;
use report::build_completeness;

use crate::Layout;
use crate::core::Resource;
use crate::deps::{Edge, Reading, ResourceKey, scheduler_resource_key};
use crate::dti::type_id_of_class;
use crate::event_list::{EVENT_LIST, EventList, EventName};
use crate::index::{ArchiveIndex, ByteSource, Holder};
use crate::resolve::{ClientArchives, LookupError, Node, Origin, Resolver, Status};
use crate::scheduler::{Schedule, Scheduler, TrackType, Value};
use crate::shader::Effect;
use crate::tbl2::EventParam;
use serde::Serialize;
use std::collections::BTreeSet;

/// Why resolving an event's timelines failed.
#[derive(Debug, thiserror::Error)]
pub enum EventError {
    /// No event name, archive, or timeline paths were supplied.
    #[error("event resolution needs an event name, an archive, or timeline paths")]
    EmptyRequest,
    /// The named event archive is not present in the client index.
    #[error("no event archive {0} in the client's archives")]
    MissingArchive(String),
    /// A required resource class had no registered DTI id.
    #[error("{class} has no DTI id")]
    MissingDtiId {
        /// Class name.
        class: &'static str,
    },
    /// Looking up a timeline `.sdl` failed.
    #[error("{0}")]
    Lookup(#[from] LookupError),
    /// A timeline `.sdl` has a version without a supported layout.
    #[error("{key}: {class} version {version} has no layout here")]
    UnsupportedSchedulerVersion {
        /// Timeline resource key.
        key: ResourceKey,
        /// Class name.
        class: &'static str,
        /// Resource version found.
        version: u16,
    },
    /// Parsing a timeline `.sdl` failed.
    #[error("{key}: {source}")]
    SchedulerRead {
        /// Timeline resource key.
        key: ResourceKey,
        /// Underlying schema error.
        #[source]
        source: crate::Error,
    },
}

/// Which event archive and `.sdl` timelines to resolve.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventRequest {
    /// The event identifier (`stNNNNevMMM`), when targeting an event by name.
    pub event: Option<EventName>,
    /// The event archive under `rom` searched first; defaults to `event/stNNNN/stNNNNevMMM.arc`
    /// when omitted and `event` is set.
    pub archive: Option<String>,
    /// Explicit `.sdl` timeline paths (with or without `.sdl`); when empty, every `rScheduler`
    /// entry inside the event archive is walked.
    pub timelines: Vec<String>,
    /// Additional archives under `rom` searched after the event's own archive, in order.
    pub loaded: Vec<String>,
}

impl EventRequest {
    /// A request that resolves every `.sdl` timeline inside `event`'s archive.
    pub const fn for_event(event: EventName) -> Self {
        Self {
            event: Some(event),
            archive: None,
            timelines: Vec::new(),
            loaded: Vec::new(),
        }
    }

    /// A request that resolves explicit `.sdl` timeline paths, optionally prioritizing `archive`.
    pub fn for_timelines(archive: Option<String>, timelines: Vec<String>) -> Self {
        Self {
            event: None,
            archive,
            timelines,
            loaded: Vec::new(),
        }
    }
}

/// Optional metadata from the client's event register (`base/event/event_list.evp`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EventRecordInfo {
    /// The record's index in `event_list.evp`.
    pub id: usize,
    /// `mType` as its string label (`TYPE_CUTIN`, `TYPE_MOVIE`, `TYPE_FSM`, ...).
    pub kind: String,
    /// `mFlag` formatted (`FLAG_LIGHT1|...`, or `-`).
    pub flags: String,
    /// `mFname`, the event's file path without its extension.
    pub fname: String,
}

/// One transitive sub-resource dependency reachable from a unit's direct resource reference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TransitiveDependency {
    /// Edge labels from the direct unit resource to this sub-resource, joined by `/`.
    pub edge_path: String,
    /// The sub-resource's key.
    pub key: ResourceKey,
    /// The sub-resource's class name, where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Domain category.
    pub category: ResourceCategory,
    /// Export scope classification.
    pub scope: ResourceScope,
    /// Where the sub-resource was found, or why it was not.
    pub origin: Origin,
    /// Resolution status.
    pub status: Status,
    /// Reason when missing or unreadable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// One resource-typed property reference on a scheduler unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitResource {
    /// Property track name (`mpCameraList`, `mpModel`, `mpMotionList`, `MessageResource`, ...).
    pub property: String,
    /// Referenced resource key.
    pub key: ResourceKey,
    /// Resource class name, where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Domain category.
    pub category: ResourceCategory,
    /// Export scope classification.
    pub scope: ResourceScope,
    /// Where the direct resource was found, or why it was not.
    pub origin: Origin,
    /// Resolution status.
    pub status: Status,
    /// Why the file did not read, when unreadable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    /// Parts not applied (`no reader`, ...), when any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_applied: Vec<String>,
    /// Transitive sub-resource dependencies walked from this resource, sorted by `(edge_path, key)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transitive: Vec<TransitiveDependency>,
}

/// One `TYPE_UNIT` or `TYPE_SYSTEM` track in a timeline `.sdl`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EventUnit {
    /// Track index in the scheduler's track table.
    pub track_index: usize,
    /// Unit track name.
    pub name: String,
    /// Unit DTI id.
    pub dti_id: u32,
    /// Unit class name from `Unit::class()`, where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Domain role inferred from `class`.
    pub role: UnitRole,
    /// Resource-typed property references on this unit, sorted by `(property, key)`.
    pub resources: Vec<UnitResource>,
}

/// One resolved `rScheduler` `.sdl` timeline belonging to an event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimelineResolution {
    /// The timeline's `rScheduler` key.
    pub key: ResourceKey,
    /// Where the `.sdl` file itself was located.
    pub origin: Origin,
    /// Every unit in the timeline, in track order.
    pub units: Vec<EventUnit>,
    /// Full hierarchical dependency tree for the timeline (`Resolver::tree`).
    pub tree: Node,
}

/// Complete dependency resolution result for an event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EventResolution {
    /// Event identifier (`stNNNNevMMM`), when requested by event name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// Event archive searched first (`event/stNNNN/stNNNNevMMM.arc`), when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_archive: Option<String>,
    /// Record from `base/event/event_list.evp`, when present and matching `event`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<EventRecordInfo>,
    /// Resolved `.sdl` timelines for the event.
    pub timelines: Vec<TimelineResolution>,
    /// Deduplicated, ordered completeness summary across all timelines and transitive children.
    pub completeness: EventCompleteness,
}

/// Resolves every `.sdl` timeline and transitive dependency of `event` through `archives` (looking
/// in the event's archive first) and `native`.
///
/// # Errors
///
/// The event archive is absent from the index, or a timeline `.sdl` in it does not read.
pub fn resolve_event(
    archives: ClientArchives<'_>,
    native: Option<&dyn ByteSource>,
    effect: Option<&Effect>,
    event: EventName,
) -> Result<EventResolution, EventError> {
    resolve_event_request(archives, native, effect, &EventRequest::for_event(event))
}

/// Resolves an event described by `request` (by `EventName`, explicit `.sdl` timeline paths, or
/// both) through `archives` and `native`.
///
/// # Errors
///
/// Neither an event nor any timeline was requested, the named event archive is absent from the
/// index, or a requested timeline `.sdl` is missing or fails to read.
pub fn resolve_event_request(
    mut archives: ClientArchives<'_>,
    native: Option<&dyn ByteSource>,
    effect: Option<&Effect>,
    request: &EventRequest,
) -> Result<EventResolution, EventError> {
    archives.own = None;
    let own = request
        .archive
        .clone()
        .or_else(|| request.event.map(EventName::archive));
    if own.is_none() && request.timelines.is_empty() {
        return Err(EventError::EmptyRequest);
    }
    let index = archives.index;
    if let Some(archive) = &own
        && !has_archive(index, archive)
    {
        return Err(EventError::MissingArchive(archive.clone()));
    }

    let layout = index.client_build().layout();
    let base_resolver = Resolver {
        native,
        archives: Some(ClientArchives {
            index,
            source: archives.source,
            cipher: archives.cipher,
            own: None,
        }),
        ..Resolver::default()
    };
    let record = request
        .event
        .and_then(|name| lookup_event_record(&base_resolver, layout, name));

    let timeline_keys = collect_timeline_keys(index, own.as_deref(), &request.timelines)?;
    let resolver = Resolver {
        native,
        archives: Some(ClientArchives {
            index,
            source: archives.source,
            cipher: archives.cipher,
            own: own.as_deref(),
        }),
        loaded: request.loaded.clone(),
        ..Resolver::default()
    };
    let reading = Reading {
        layout,
        effect,
        objects: None,
    };

    let mut timelines = Vec::with_capacity(timeline_keys.len());
    for key in timeline_keys {
        timelines.push(resolve_timeline(&resolver, &reading, key)?);
    }
    let completeness = build_completeness(&timelines);
    drop(resolver);
    Ok(EventResolution {
        event: request.event.map(|name| name.to_string()),
        own_archive: own,
        record,
        timelines,
        completeness,
    })
}

fn has_archive(index: &ArchiveIndex, archive: &str) -> bool {
    let target = archive.replace('\\', "/");
    index
        .archives()
        .into_iter()
        .any(|held| held.replace('\\', "/").eq_ignore_ascii_case(&target))
}

fn same_archive(a: &str, b: &str) -> bool {
    a.replace('\\', "/")
        .eq_ignore_ascii_case(&b.replace('\\', "/"))
}

fn lookup_event_record(
    resolver: &Resolver<'_>,
    layout: Layout,
    event: EventName,
) -> Option<EventRecordInfo> {
    let archive_key = ResourceKey::of_class(EventParam::CLASS, "base\\event\\event_list")?;
    let rom_key = ResourceKey::File(format!("rom/{EVENT_LIST}"));
    let bytes = resolver
        .lookup(&rom_key)
        .bytes
        .or_else(|_| resolver.lookup(&archive_key).bytes)
        .ok()?;
    let param = EventParam::read(&bytes, layout).ok()?;
    let list = EventList::new(&param).ok()?;
    let found = list.events.into_iter().find(|entry| entry.name == event)?;
    Some(EventRecordInfo {
        id: found.id,
        kind: found.kind.to_string(),
        flags: found.flags.to_string(),
        fname: String::from_utf8_lossy(found.fname.as_bytes()).into_owned(),
    })
}

fn collect_timeline_keys(
    index: &ArchiveIndex,
    own: Option<&str>,
    requested: &[String],
) -> Result<Vec<ResourceKey>, EventError> {
    let sdl_type = type_id_of_class(Scheduler::CLASS).ok_or(EventError::MissingDtiId {
        class: Scheduler::CLASS,
    })?;
    if !requested.is_empty() {
        let mut keys = BTreeSet::new();
        for raw in requested {
            let normalized = normalize_sdl_path(raw);
            if normalized.is_empty() {
                continue;
            }
            keys.insert(ResourceKey::Path {
                type_id: sdl_type,
                path: normalized,
            });
        }
        return Ok(keys.into_iter().collect());
    }
    let Some(archive) = own else {
        return Ok(Vec::new());
    };
    let mut holders: Vec<&Holder> = index
        .entries()
        .filter(|holder| {
            holder.info.type_id == sdl_type && same_archive(index.archive_of(holder), archive)
        })
        .collect();
    holders.sort_by(|a, b| {
        a.info
            .path_text()
            .to_ascii_lowercase()
            .cmp(&b.info.path_text().to_ascii_lowercase())
            .then_with(|| a.record.cmp(&b.record))
    });
    Ok(holders
        .into_iter()
        .map(|holder| ResourceKey::Path {
            type_id: sdl_type,
            path: holder.info.path_text(),
        })
        .collect())
}

fn normalize_sdl_path(raw: &str) -> String {
    let slashed = raw.replace('/', "\\");
    let suffix = format!(".{}", Scheduler::EXTENSION);
    let tail = slashed.len().saturating_sub(suffix.len());
    if slashed
        .as_bytes()
        .get(tail..)
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix.as_bytes()))
    {
        slashed[..tail].to_owned()
    } else {
        slashed
    }
}

fn resolve_timeline(
    resolver: &Resolver<'_>,
    reading: &Reading<'_>,
    key: ResourceKey,
) -> Result<TimelineResolution, EventError> {
    let lookup = resolver.lookup(&key);
    let origin = lookup.origin.unwrap_or_else(|| Origin::Absent {
        tried: Vec::new(),
        held_as: Vec::new(),
    });
    let bytes = lookup.bytes?;
    let schedule = match Scheduler::read(&bytes, reading.layout) {
        Ok(Scheduler::V22(schedule)) => schedule,
        Ok(Scheduler::Unknown { version, .. }) => {
            return Err(EventError::UnsupportedSchedulerVersion {
                key,
                class: Scheduler::CLASS,
                version,
            });
        }
        Err(source) => return Err(EventError::SchedulerRead { key, source }),
    };
    let tree = resolver.tree(&key, reading);
    let units = build_units(&schedule, &tree);
    Ok(TimelineResolution {
        key,
        origin,
        units,
        tree,
    })
}

fn build_units(schedule: &Schedule, tree: &Node) -> Vec<EventUnit> {
    schedule
        .units()
        .into_iter()
        .map(|unit| {
            let name = unit.track.track.name_text().map_or_else(String::new, |t| {
                String::from_utf8_lossy(t.as_bytes()).into_owned()
            });
            let class_name = unit.class();
            let resources = collect_unit_resources(&unit, &name, tree);
            EventUnit {
                track_index: unit.track.index,
                name,
                dti_id: unit.dti_id,
                class: class_name.map(str::to_owned),
                role: UnitRole::of_unit(class_name),
                resources,
            }
        })
        .collect()
}

fn collect_unit_resources(
    unit: &crate::scheduler::Unit<'_>,
    unit_name: &str,
    tree: &Node,
) -> Vec<UnitResource> {
    let mut keys = BTreeSet::new();
    for property in &unit.properties {
        let track = property.track;
        if track.kind() != TrackType::Resource {
            continue;
        }
        let prop_name = track.name_text().map_or_else(String::new, |t| {
            String::from_utf8_lossy(t.as_bytes()).into_owned()
        });
        for key in &track.keys {
            let Value::Resource(Some(resource)) = &key.value else {
                continue;
            };
            let path = String::from_utf8_lossy(resource.path.as_bytes()).into_owned();
            if let Some(resource_key) = scheduler_resource_key(resource.type_id, path) {
                keys.insert((prop_name.clone(), resource_key));
            }
        }
    }
    keys.into_iter()
        .map(|(prop, key)| build_unit_resource(unit_name, prop, key, tree))
        .collect()
}

fn build_unit_resource(
    unit_name: &str,
    property: String,
    key: ResourceKey,
    tree: &Node,
) -> UnitResource {
    let edge = Edge::SchedulerUnit {
        name: unit_name.to_owned(),
        prop: property.clone(),
    };
    let child = tree
        .children
        .iter()
        .find(|node| node.edge.as_ref() == Some(&edge) && node.key == key);
    let Some(node) = child else {
        let (class, category, scope) = classify_resource(
            &key,
            &Origin::Absent {
                tried: Vec::new(),
                held_as: Vec::new(),
            },
        );
        return UnitResource {
            property,
            key,
            class,
            category,
            scope,
            origin: Origin::Absent {
                tried: Vec::new(),
                held_as: Vec::new(),
            },
            status: Status::Absent,
            unreadable: None,
            not_applied: Vec::new(),
            transitive: Vec::new(),
        };
    };
    let (class, category, scope) = classify_resource(&node.key, &node.origin);
    let transitive = collect_transitive(node);
    UnitResource {
        property,
        key: node.key.clone(),
        class,
        category,
        scope,
        origin: node.origin.clone(),
        status: node.status(),
        unreadable: node.unreadable.clone(),
        not_applied: node.not_applied.clone(),
        transitive,
    }
}

fn collect_transitive(root: &Node) -> Vec<TransitiveDependency> {
    let mut deps: Vec<TransitiveDependency> = root
        .walk()
        .into_iter()
        .skip(1)
        .map(|placed| {
            let node = placed.node;
            let (class, category, scope) = classify_resource(&node.key, &node.origin);
            TransitiveDependency {
                edge_path: placed.path,
                key: node.key.clone(),
                class,
                category,
                scope,
                origin: node.origin.clone(),
                status: node.status(),
                why: node.why(),
            }
        })
        .collect();
    deps.sort_by(|a, b| (&a.edge_path, &a.key).cmp(&(&b.edge_path, &b.key)));
    deps
}
