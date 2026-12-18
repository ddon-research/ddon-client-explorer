//! Event calls extracted from a stage's AI state machines (`rAIFSM`), enriched with the
//! event register (`rEventParam`) and event archive presence.
//!
//! An `rAIFSM` graph (`rAIFSM.h`, `cFSMOrder.cpp`, `cFSMOrderParam.h`) holds a root cluster
//! (`mpRootCluster`) of nodes (`mpNodeList`) that may nest sub-clusters (`mpSubCluster`). Each
//! node's `mpProcessList` holds `cAIFSMNodeProcess` entries whose `mContainerName` is
//! `"CallFsmEvent"` or `"CallSchedulerEvent"`, or whose `mpParameter` has DTI `0x51f38e90`
//! (`cFSMOrderParamCallEvent`).

use crate::core::Resource;
use crate::deps::ResourceKey;
use crate::dti::type_id_of_class;
use crate::event_list::{EventFlags, EventList, EventName, EventType};
use crate::index::{ArchiveIndex, ByteSource, EntryError, Holder, stage_infos, stage_name};
use crate::resolve::{ClientArchives, LookupError, Origin, Resolver};
use crate::stage_info::StageInfo;
use crate::tbl2::EventParam;
use crate::xfs::{AiFsm, TypedClass, TypedValues, TypedXfs, XfsFile};
use crate::{Error, Layout};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The DTI id of `cFSMOrderParamCallEvent`.
const CALL_EVENT_PARAM_DTI: u32 = 0x51f3_8e90;

/// Primary archive path for the event register (`rEventParam`, without extension).
const EVENT_LIST_PATH: &str = "base\\event\\event_list";

/// Fallback path inside `base.arc` for the event register.
const EVENT_LIST_IN_BASE: &str = "event\\event_list";

/// The kind of event call made by a `cAIFSMNodeProcess`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StageEventAction {
    /// `CallFsmEvent`: invokes a scripted FSM event.
    Fsm,
    /// `CallSchedulerEvent`: invokes a scheduler-driven event.
    Scheduler,
    /// Another `mContainerName` whose parameter object is `cFSMOrderParamCallEvent`.
    Other(String),
}

impl fmt::Display for StageEventAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fsm => f.write_str("CallFsmEvent"),
            Self::Scheduler => f.write_str("CallSchedulerEvent"),
            Self::Other(name) => f.write_str(name),
        }
    }
}

/// An event's registration in `base/event/event_list.evp` (`rEventParam`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RegisteredEvent {
    /// The event's record index (`sEventManager::getEventID`).
    pub id: usize,
    /// The event's playback type (`cEventParam::EVENT_TYPE`).
    #[serde(serialize_with = "serialize_display")]
    pub kind: EventType,
    /// The event's flags (`cEventParam::EVENT_FLAG`).
    #[serde(serialize_with = "serialize_display")]
    pub flags: EventFlags,
    /// The event's resource path (`mFname`).
    pub fname: String,
}

/// One event call extracted from an `rAIFSM` graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StageEventCall {
    /// The `rAIFSM` entry's path in the stage archive.
    pub fsm_path: String,
    /// The FSM's `mOwnerObjectName`.
    pub owner: String,
    /// The calling `cAIFSMNode`'s `mName`.
    pub node: String,
    /// The process action kind.
    pub action: StageEventAction,
    /// The target stage number (`cFSMOrderParamCallEvent::mStageNo`).
    pub stage_no: i32,
    /// The target event number (`cFSMOrderParamCallEvent::mEventNo`).
    pub event_no: i32,
    /// `stNNNNevMMM` when both `stage_no` and `event_no` fit in `u16`.
    #[serde(serialize_with = "serialize_option_display")]
    pub event_name: Option<EventName>,
    /// Target NPC ids (`cFSMOrderParamCallEvent::mNpcArray`).
    pub npc_ids: Vec<u32>,
    /// Matching entry in `event_list.evp`, when registered.
    pub registered: Option<RegisteredEvent>,
    /// Archive path `event/stNNNN/stNNNNevMMM.arc`, when present in the archive index.
    pub archive: Option<String>,
}

/// Every event call extracted across a stage's `rAIFSM` entries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StageEvents {
    /// The stage's number (`mStageNo`).
    pub number: u32,
    /// The stage's name from `stage_list.gmd`, when available.
    pub name: Option<String>,
    /// Sorted unique stage archive paths holding an `rStageInfo` for this stage.
    pub archives: Vec<String>,
    /// Total number of `rAIFSM` entries across those archives.
    pub fsm_count: usize,
    /// All extracted event calls, sorted deterministically.
    pub calls: Vec<StageEventCall>,
}

/// Why a stage's events could not be extracted.
#[derive(Debug, thiserror::Error)]
pub enum StageEventsError {
    /// No `rStageInfo` in the client's archives matched the requested stage number.
    #[error("no stage info of stage {0}")]
    NoStage(u32),
    /// An `rAIFSM` file or the event register failed to read or parse.
    #[error("{path}: {error}")]
    Read {
        /// The resource path.
        path: String,
        /// The schema error.
        #[source]
        error: Error,
    },
    /// An `rAIFSM` file uses an XFS major version with no layout here.
    #[error("{path}: XFS major version {version} has no layout here")]
    UnsupportedXfsVersion {
        /// The resource path.
        path: String,
        /// The XFS major version.
        version: u16,
    },
    /// Reading an entry from an archive failed.
    #[error(transparent)]
    Entry(#[from] EntryError),
    /// Looking up or reading the event register failed.
    #[error("{path}: {source}")]
    EventRegister {
        /// The event register path.
        path: String,
        /// Why the lookup failed.
        #[source]
        source: LookupError,
    },
}

fn serialize_display<T: fmt::Display, S: serde::Serializer>(
    value: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
}

#[expect(
    clippy::ref_option,
    reason = "serde's serialize_with passes the field by reference"
)]
fn serialize_option_display<T: fmt::Display, S: serde::Serializer>(
    value: &Option<T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serializer.collect_str(value),
        None => serializer.serialize_none(),
    }
}

/// Shared immutable context while traversing one `TypedXfs` graph.
struct FsmContext<'a> {
    xfs: &'a TypedXfs,
    by_id: &'a BTreeMap<u16, &'a TypedClass>,
    fsm_path: &'a str,
    owner: &'a str,
}

/// Extracts every event call from one `rAIFSM` file (`bytes` in `layout`).
///
/// Leaves `registered` and `archive` as `None`; [`stage_events`] enriches them from the client
/// index and event register.
pub fn fsm_event_calls(
    bytes: &[u8],
    layout: Layout,
    fsm_path: &str,
) -> Result<Vec<StageEventCall>, StageEventsError> {
    let AiFsm(file) = AiFsm::read(bytes, layout).map_err(|error| StageEventsError::Read {
        path: fsm_path.to_owned(),
        error,
    })?;
    let xfs = match file {
        XfsFile::V15(graph) => graph,
        XfsFile::Unknown { version, .. } => {
            return Err(StageEventsError::UnsupportedXfsVersion {
                path: fsm_path.to_owned(),
                version,
            });
        }
    };
    let typed = TypedXfs::of(&xfs).map_err(|error| StageEventsError::Read {
        path: fsm_path.to_owned(),
        error,
    })?;
    let mut by_id = BTreeMap::new();
    index_instances(&typed.root, &mut by_id);
    let Some((root_obj, _, root_props)) = resolve_instance(&typed.root, &by_id) else {
        return Ok(Vec::new());
    };
    let owner = read_string(&typed, root_obj, root_props, "mOwnerObjectName").unwrap_or_default();
    let Some(TypedValues::Classes(roots)) = property(&typed, root_obj, root_props, "mpRootCluster")
    else {
        return Ok(Vec::new());
    };
    let ctx = FsmContext {
        xfs: &typed,
        by_id: &by_id,
        fsm_path,
        owner: &owner,
    };
    let mut visited = BTreeSet::new();
    let mut calls = Vec::new();
    for root in roots {
        visit_cluster(&ctx, root, &mut visited, &mut calls);
    }
    Ok(calls)
}

/// Extracts every `rAIFSM` event call for stage `number` across all matching stage archives,
/// enriched with the stage name, `event_list.evp` registrations, and event archive presence.
pub fn stage_events(
    mut archives: ClientArchives<'_>,
    native: Option<&dyn ByteSource>,
    number: u32,
) -> Result<StageEvents, StageEventsError> {
    archives.own = None;
    let (index, source, cipher) = (archives.index, archives.source, archives.cipher);
    let layout = index.client_build().layout();
    let stage_archive_ids = find_stage_archives(index, source, cipher, layout, number)?;
    let archive_names: Vec<String> = stage_archive_ids
        .iter()
        .filter_map(|&idx| index.archives().get(idx).map(|name| (*name).to_owned()))
        .collect();
    let resolver = Resolver {
        native,
        archives: Some(archives),
        ..Resolver::default()
    };
    let name = stage_name(&resolver, number);
    let event_map = load_event_register(&resolver, layout)?;
    let archive_set: BTreeSet<String> = index
        .archives()
        .into_iter()
        .map(|entry| entry.replace('\\', "/").to_ascii_lowercase())
        .collect();
    let fsm_holders = collect_stage_fsms(index, &stage_archive_ids);
    let fsm_count = fsm_holders.len();
    let mut calls = Vec::new();
    for holder in fsm_holders {
        let bytes = index.read_entry(holder, source, cipher)?;
        let fsm_path = holder.info.path_text();
        for mut call in fsm_event_calls(&bytes, layout, &fsm_path)? {
            enrich_call(&mut call, &event_map, &archive_set);
            calls.push(call);
        }
    }
    sort_calls(&mut calls);
    Ok(StageEvents {
        number,
        name,
        archives: archive_names,
        fsm_count,
        calls,
    })
}

fn find_stage_archives(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &crate::container::Cipher,
    layout: Layout,
    number: u32,
) -> Result<BTreeSet<usize>, StageEventsError> {
    let mut found = BTreeSet::new();
    for holder in stage_infos(index) {
        let Ok(bytes) = index.read_entry(holder, source, cipher) else {
            continue;
        };
        if matches!(
            StageInfo::read(&bytes, layout),
            Ok(StageInfo::V81(info)) if u32::try_from(info.stage_no) == Ok(number)
        ) {
            found.insert(holder.archive);
        }
    }
    if found.is_empty() {
        return Err(StageEventsError::NoStage(number));
    }
    Ok(found)
}

fn load_event_register(
    resolver: &Resolver<'_>,
    layout: Layout,
) -> Result<BTreeMap<EventName, RegisteredEvent>, StageEventsError> {
    let mut found = None;
    for path in [EVENT_LIST_PATH, EVENT_LIST_IN_BASE] {
        let Some(key) = ResourceKey::of_class(EventParam::CLASS, path) else {
            continue;
        };
        let lookup = resolver.lookup(&key);
        if lookup
            .origin
            .as_ref()
            .is_some_and(|origin| !matches!(origin, Origin::Absent { .. }))
        {
            found = Some((path, lookup));
            break;
        }
    }
    let Some((path, lookup)) = found else {
        return Ok(BTreeMap::new());
    };
    let bytes = lookup
        .bytes
        .map_err(|source| StageEventsError::EventRegister {
            path: path.to_owned(),
            source,
        })?;
    let param = EventParam::read(&bytes, layout).map_err(|error| StageEventsError::Read {
        path: path.to_owned(),
        error,
    })?;
    let list = EventList::new(&param).map_err(|error| StageEventsError::Read {
        path: path.to_owned(),
        error,
    })?;
    let mut by_name = BTreeMap::new();
    for event in &list.events {
        by_name
            .entry(event.name)
            .or_insert_with(|| RegisteredEvent {
                id: event.id,
                kind: event.kind,
                flags: event.flags,
                fname: String::from_utf8_lossy(event.fname.as_bytes()).into_owned(),
            });
    }
    Ok(by_name)
}

fn collect_stage_fsms<'a>(
    index: &'a ArchiveIndex,
    stage_archives: &BTreeSet<usize>,
) -> Vec<&'a Holder> {
    let fsm_type = type_id_of_class(AiFsm::CLASS);
    let mut holders: Vec<&Holder> = index
        .entries()
        .filter(|holder| {
            stage_archives.contains(&holder.archive) && Some(holder.info.type_id) == fsm_type
        })
        .collect();
    holders.sort_by(|a, b| {
        a.info
            .path_text()
            .to_ascii_lowercase()
            .cmp(&b.info.path_text().to_ascii_lowercase())
            .then_with(|| a.info.path_text().cmp(&b.info.path_text()))
            .then_with(|| a.archive.cmp(&b.archive))
            .then_with(|| a.record.cmp(&b.record))
    });
    holders
}

fn enrich_call(
    call: &mut StageEventCall,
    event_map: &BTreeMap<EventName, RegisteredEvent>,
    archive_set: &BTreeSet<String>,
) {
    let Some(event_name) = call.event_name else {
        return;
    };
    call.registered = event_map.get(&event_name).cloned();
    let archive = event_name.archive();
    if archive_set.contains(&archive) {
        call.archive = Some(archive);
    }
}

fn sort_calls(calls: &mut [StageEventCall]) {
    calls.sort_by(|a, b| {
        a.fsm_path
            .cmp(&b.fsm_path)
            .then_with(|| a.node.cmp(&b.node))
            .then_with(|| a.action.cmp(&b.action))
            .then_with(|| a.stage_no.cmp(&b.stage_no))
            .then_with(|| a.event_no.cmp(&b.event_no))
            .then_with(|| a.owner.cmp(&b.owner))
            .then_with(|| a.npc_ids.cmp(&b.npc_ids))
    });
}

fn index_instances<'a>(class: &'a TypedClass, by_id: &mut BTreeMap<u16, &'a TypedClass>) {
    if let TypedClass::Instance { id, properties, .. } = class {
        by_id.entry(*id).or_insert(class);
        for values in properties {
            if let TypedValues::Classes(children) = values {
                for child in children {
                    index_instances(child, by_id);
                }
            }
        }
    }
}

fn resolve_instance<'a>(
    class: &'a TypedClass,
    by_id: &BTreeMap<u16, &'a TypedClass>,
) -> Option<(u16, u16, &'a [TypedValues])> {
    let instance = match class {
        TypedClass::Instance { .. } => class,
        TypedClass::Reference { id, .. } => *by_id.get(id)?,
        TypedClass::Null { .. } => return None,
    };
    match instance {
        TypedClass::Instance {
            object,
            id,
            properties,
        } => Some((*object, *id, properties.as_slice())),
        TypedClass::Null { .. } | TypedClass::Reference { .. } => None,
    }
}

fn property<'a>(
    xfs: &'a TypedXfs,
    object: u16,
    properties: &'a [TypedValues],
    name: &str,
) -> Option<&'a TypedValues> {
    let records = xfs.records(object)?;
    records
        .iter()
        .zip(properties)
        .find(|(record, _)| record.name.as_bytes() == name.as_bytes())
        .map(|(_, values)| values)
}

fn read_string(
    xfs: &TypedXfs,
    object: u16,
    properties: &[TypedValues],
    name: &str,
) -> Option<String> {
    let TypedValues::Strings(texts) = property(xfs, object, properties, name)? else {
        return None;
    };
    texts
        .first()
        .map(|text| String::from_utf8_lossy(text.as_bytes()).into_owned())
}

fn read_i32(xfs: &TypedXfs, object: u16, properties: &[TypedValues], name: &str) -> Option<i32> {
    match property(xfs, object, properties, name)? {
        TypedValues::Signed(values) => values.first().and_then(|&v| i32::try_from(v).ok()),
        TypedValues::Unsigned(values) => values.first().and_then(|&v| i32::try_from(v).ok()),
        _ => None,
    }
}

fn read_u32(xfs: &TypedXfs, object: u16, properties: &[TypedValues], name: &str) -> Option<u32> {
    match property(xfs, object, properties, name)? {
        TypedValues::Unsigned(values) => values.first().and_then(|&v| u32::try_from(v).ok()),
        TypedValues::Signed(values) => values.first().and_then(|&v| u32::try_from(v).ok()),
        _ => None,
    }
}

fn visit_cluster(
    ctx: &FsmContext<'_>,
    cluster: &TypedClass,
    visited: &mut BTreeSet<u16>,
    out: &mut Vec<StageEventCall>,
) {
    let Some((object, id, properties)) = resolve_instance(cluster, ctx.by_id) else {
        return;
    };
    if !visited.insert(id) {
        return;
    }
    let Some(TypedValues::Classes(nodes)) = property(ctx.xfs, object, properties, "mpNodeList")
    else {
        return;
    };
    for node in nodes {
        visit_node(ctx, node, visited, out);
    }
}

fn visit_node(
    ctx: &FsmContext<'_>,
    node: &TypedClass,
    visited: &mut BTreeSet<u16>,
    out: &mut Vec<StageEventCall>,
) {
    let Some((object, id, properties)) = resolve_instance(node, ctx.by_id) else {
        return;
    };
    if !visited.insert(id) {
        return;
    }
    let node_name = read_string(ctx.xfs, object, properties, "mName").unwrap_or_default();
    if let Some(TypedValues::Classes(processes)) =
        property(ctx.xfs, object, properties, "mpProcessList")
    {
        for process in processes {
            if let Some(call) = inspect_process(ctx, &node_name, process) {
                out.push(call);
            }
        }
    }
    if let Some(TypedValues::Classes(subclusters)) =
        property(ctx.xfs, object, properties, "mpSubCluster")
    {
        for subcluster in subclusters {
            visit_cluster(ctx, subcluster, visited, out);
        }
    }
}

fn inspect_process(
    ctx: &FsmContext<'_>,
    node_name: &str,
    process: &TypedClass,
) -> Option<StageEventCall> {
    let (proc_obj, _, proc_props) = resolve_instance(process, ctx.by_id)?;
    let container_name = read_string(ctx.xfs, proc_obj, proc_props, "mContainerName");
    let param = match property(ctx.xfs, proc_obj, proc_props, "mpParameter") {
        Some(TypedValues::Classes(classes)) => classes
            .first()
            .and_then(|class| resolve_instance(class, ctx.by_id)),
        _ => None,
    };
    let param_is_call_event = param.is_some_and(|(obj, _, _)| {
        ctx.xfs
            .objects
            .get(usize::from(obj))
            .is_some_and(|ty| ty.dti == CALL_EVENT_PARAM_DTI)
    });
    let action = match container_name.as_deref() {
        Some("CallFsmEvent") => StageEventAction::Fsm,
        Some("CallSchedulerEvent") => StageEventAction::Scheduler,
        _ if param_is_call_event => StageEventAction::Other(container_name.unwrap_or_default()),
        _ => return None,
    };
    let (stage_no, event_no, npc_ids) = match param {
        Some((param_obj, _, param_props)) => (
            read_i32(ctx.xfs, param_obj, param_props, "mStageNo").unwrap_or(-1),
            read_i32(ctx.xfs, param_obj, param_props, "mEventNo").unwrap_or(-1),
            extract_npc_ids(ctx, param_obj, param_props),
        ),
        None => (-1, -1, Vec::new()),
    };
    let event_name = match (u16::try_from(stage_no), u16::try_from(event_no)) {
        (Ok(stage), Ok(number)) => Some(EventName { stage, number }),
        _ => None,
    };
    Some(StageEventCall {
        fsm_path: ctx.fsm_path.to_owned(),
        owner: ctx.owner.to_owned(),
        node: node_name.to_owned(),
        action,
        stage_no,
        event_no,
        event_name,
        npc_ids,
        registered: None,
        archive: None,
    })
}

fn extract_npc_ids(ctx: &FsmContext<'_>, param_obj: u16, param_props: &[TypedValues]) -> Vec<u32> {
    let Some(TypedValues::Classes(npc_arrays)) =
        property(ctx.xfs, param_obj, param_props, "mNpcArray")
    else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for npc_array in npc_arrays {
        let Some((arr_obj, _, arr_props)) = resolve_instance(npc_array, ctx.by_id) else {
            continue;
        };
        let Some(TypedValues::Classes(entries)) = property(ctx.xfs, arr_obj, arr_props, "mpArray")
        else {
            continue;
        };
        for entry in entries {
            let Some((npc_obj, _, npc_props)) = resolve_instance(entry, ctx.by_id) else {
                continue;
            };
            if let Some(npc_id) = read_u32(ctx.xfs, npc_obj, npc_props, "mNpcId") {
                ids.push(npc_id);
            }
        }
    }
    ids
}
