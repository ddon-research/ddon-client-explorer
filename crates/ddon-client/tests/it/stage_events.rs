//! `stage_events` and `fsm_event_calls`: parsing `rAIFSM` object graphs across clusters,
//! sub-clusters, cycles, and object references, and resolving stage archives, event register
//! entries, and event archive presence through `MemorySource`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::{Resource, Rest};
use ddon_client::dti::type_id_of_class;
use ddon_client::event_list::{EventFlag, EventFlags, EventName, EventType};
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::index::SourceName;
use ddon_client::resolve::ClientArchives;
use ddon_client::source::MemorySource;
use ddon_client::stage_events::{
    RegisteredEvent, StageEventAction, StageEventCall, StageEventsError, fsm_event_calls,
    stage_events,
};
use ddon_client::stage_info::StageInfo;
use ddon_client::stage_list::{self, StageList, Stages};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::xfs::{
    AiFsm, Bytes, ObjectType, Property, TypedClass, TypedValues, TypedXfs, XfsFile,
};
use ddon_client::{ClientBuild, Layout, Platform, Text};
use rstest::rstest;

const PC_BUILD: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};

fn prop(name: &str, kind: u8, bytes: Bytes) -> Property {
    Property {
        name: name.into(),
        kind,
        attr: 0,
        bytes,
        disable: false,
        offset: 0,
        count: 0,
        setter: 0,
        setcount: 0,
    }
}

fn fsm_objects() -> Vec<ObjectType> {
    let obj = |dti, properties| ObjectType {
        dti,
        init: false,
        reserved: 0,
        properties,
    };
    vec![
        // 0: rAIFSM
        obj(
            0x2e3e_872e,
            vec![
                prop("mOwnerObjectName", 14, Bytes::Pointer),
                prop("mpRootCluster", 2, Bytes::Pointer),
            ],
        ),
        // 1: cAIFSMCluster
        obj(0x1886_8106, vec![prop("mpNodeList", 2, Bytes::Pointer)]),
        // 2: cAIFSMNode
        obj(
            0x5035_d8fd,
            vec![
                prop("mName", 14, Bytes::Pointer),
                prop("mpSubCluster", 2, Bytes::Pointer),
                prop("mpProcessList", 2, Bytes::Pointer),
            ],
        ),
        // 3: cAIFSMNodeProcess
        obj(
            0x609d_b540,
            vec![
                prop("mContainerName", 14, Bytes::Pointer),
                prop("mpParameter", 2, Bytes::Pointer),
            ],
        ),
        // 4: cFSMOrderParamCallEvent
        obj(
            0x51f3_8e90,
            vec![
                prop("mStageNo", 10, Bytes::Fixed(4)),
                prop("mEventNo", 10, Bytes::Fixed(4)),
                prop("mNpcArray", 1, Bytes::Pointer),
            ],
        ),
        // 5: MtTypedArray<cFSMOrderParamCallEvent::cNpcId>
        obj(0x6925_f45c, vec![prop("mpArray", 2, Bytes::Pointer)]),
        // 6: cFSMOrderParamCallEvent::cNpcId
        obj(0x5aab_020f, vec![prop("mNpcId", 6, Bytes::Fixed(4))]),
        // 7: unrelated parameter class
        obj(0x1111_2222, vec![]),
    ]
}

struct IdGen(u16);

impl IdGen {
    fn next(&mut self) -> u16 {
        let id = self.0;
        self.0 += 1;
        id
    }
}

fn npc_id_class(ids: &mut IdGen, npc_id: u32) -> TypedClass {
    TypedClass::Instance {
        object: 6,
        id: ids.next(),
        properties: vec![TypedValues::Unsigned(vec![u64::from(npc_id)])],
    }
}

fn call_event_param(
    ids: &mut IdGen,
    stage_no: i32,
    event_no: i32,
    npcs: Option<&[u32]>,
) -> TypedClass {
    let npc_array = match npcs {
        Some(list) => {
            let items = list.iter().map(|&id| npc_id_class(ids, id)).collect();
            vec![TypedClass::Instance {
                object: 5,
                id: ids.next(),
                properties: vec![TypedValues::Classes(items)],
            }]
        }
        None => vec![TypedClass::Null { inst: false, id: 0 }],
    };
    TypedClass::Instance {
        object: 4,
        id: ids.next(),
        properties: vec![
            TypedValues::Signed(vec![i64::from(stage_no)]),
            TypedValues::Signed(vec![i64::from(event_no)]),
            TypedValues::Classes(npc_array),
        ],
    }
}

fn process(ids: &mut IdGen, container: &str, param: TypedClass) -> TypedClass {
    TypedClass::Instance {
        object: 3,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from(container)]),
            TypedValues::Classes(vec![param]),
        ],
    }
}

fn node(
    ids: &mut IdGen,
    name: &str,
    subclusters: Vec<TypedClass>,
    processes: Vec<TypedClass>,
) -> TypedClass {
    TypedClass::Instance {
        object: 2,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from(name)]),
            TypedValues::Classes(subclusters),
            TypedValues::Classes(processes),
        ],
    }
}

fn cluster(ids: &mut IdGen, nodes: Vec<TypedClass>) -> TypedClass {
    TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![TypedValues::Classes(nodes)],
    }
}

fn build_fsm(owner: &str, root_clusters: Vec<TypedClass>, max_id: u16, layout: Layout) -> Vec<u8> {
    let typed = TypedXfs {
        minor_version: 2,
        max_object_id: u32::from(max_id),
        reserved: 0,
        objects: fsm_objects(),
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from(owner)]),
                TypedValues::Classes(root_clusters),
            ],
        },
    };
    AiFsm(XfsFile::V15(typed.graph().expect("valid graph")))
        .write(layout)
        .expect("writes AiFsm")
}

fn simple_fsm_bytes(
    owner: &str,
    node_name: &str,
    container: &str,
    stage_no: i32,
    event_no: i32,
    npcs: Option<&[u32]>,
    layout: Layout,
) -> Vec<u8> {
    let mut ids = IdGen(1);
    let param = call_event_param(&mut ids, stage_no, event_no, npcs);
    let proc = process(&mut ids, container, param);
    let n = node(
        &mut ids,
        node_name,
        vec![TypedClass::Null { inst: false, id: 0 }],
        vec![proc],
    );
    let root = cluster(&mut ids, vec![n]);
    build_fsm(owner, vec![root], ids.0, layout)
}

#[rstest]
#[case::call_fsm_event(
    "CallFsmEvent",
    201,
    5,
    Some(&[100u32, 200u32][..]),
    StageEventAction::Fsm,
    Some(EventName { stage: 201, number: 5 }),
    vec![100, 200]
)]
#[case::call_scheduler_event(
    "CallSchedulerEvent",
    100,
    12,
    None,
    StageEventAction::Scheduler,
    Some(EventName { stage: 100, number: 12 }),
    vec![]
)]
#[case::other_action_by_dti(
    "CustomEventOrder",
    403,
    0,
    Some(&[][..]),
    StageEventAction::Other("CustomEventOrder".to_owned()),
    Some(EventName { stage: 403, number: 0 }),
    vec![]
)]
#[case::negative_numbers_leave_event_name_none(
    "CallFsmEvent",
    -1,
    5,
    None,
    StageEventAction::Fsm,
    None,
    vec![]
)]
#[case::out_of_u16_range_leaves_event_name_none(
    "CallFsmEvent",
    201,
    70_000,
    None,
    StageEventAction::Fsm,
    None,
    vec![]
)]
fn fsm_event_calls_extracts_call_cases(
    #[case] container: &str,
    #[case] stage_no: i32,
    #[case] event_no: i32,
    #[case] npcs: Option<&[u32]>,
    #[case] expected_action: StageEventAction,
    #[case] expected_event_name: Option<EventName>,
    #[case] expected_npcs: Vec<u32>,
) {
    let bytes = simple_fsm_bytes(
        "st0201",
        "NodeA",
        container,
        stage_no,
        event_no,
        npcs,
        Layout::Pc,
    );
    let calls = fsm_event_calls(&bytes, Layout::Pc, "scr\\st0201\\fsm\\sample").expect("parses");
    assert_eq!(
        calls,
        vec![StageEventCall {
            fsm_path: "scr\\st0201\\fsm\\sample".to_owned(),
            owner: "st0201".to_owned(),
            node: "NodeA".to_owned(),
            action: expected_action,
            stage_no,
            event_no,
            event_name: expected_event_name,
            npc_ids: expected_npcs,
            registered: None,
            archive: None,
        }]
    );
}

#[test]
fn fsm_event_calls_handles_null_root_cluster_and_unrelated_processes() {
    let empty_bytes = build_fsm(
        "st0100",
        vec![TypedClass::Null { inst: false, id: 0 }],
        1,
        Layout::Pc,
    );
    assert_eq!(
        fsm_event_calls(&empty_bytes, Layout::Pc, "scr\\st0100\\fsm\\empty").expect("parses"),
        Vec::new()
    );

    let mut ids = IdGen(1);
    let unrelated_param = TypedClass::Instance {
        object: 7,
        id: ids.next(),
        properties: vec![],
    };
    let unrelated = process(&mut ids, "PlayMotion", unrelated_param);
    let n = node(&mut ids, "Idle", vec![], vec![unrelated]);
    let root = cluster(&mut ids, vec![n]);
    let bytes = build_fsm("st0100", vec![root], ids.0, Layout::Pc);
    assert_eq!(
        fsm_event_calls(&bytes, Layout::Pc, "scr\\st0100\\fsm\\idle").expect("parses"),
        Vec::new()
    );
}

#[test]
fn fsm_event_calls_traverses_subclusters_guards_cycles_and_resolves_references() {
    let mut ids = IdGen(1);
    let root_cluster_id = ids.next(); // 1
    let param_id = ids.next(); // 2
    let param = TypedClass::Instance {
        object: 4,
        id: param_id,
        properties: vec![
            TypedValues::Signed(vec![201]),
            TypedValues::Signed(vec![7]),
            TypedValues::Classes(vec![TypedClass::Null { inst: false, id: 0 }]),
        ],
    };
    let sub_proc = process(&mut ids, "CallSchedulerEvent", param);
    let ref_proc = process(
        &mut ids,
        "CallFsmEvent",
        TypedClass::Reference {
            object: 4,
            id: param_id,
        },
    );
    // Subcluster points back to root_cluster_id (cycle) and holds sub_proc + ref_proc.
    let sub_node = node(
        &mut ids,
        "SubNode",
        vec![TypedClass::Reference {
            object: 1,
            id: root_cluster_id,
        }],
        vec![sub_proc, ref_proc],
    );
    let sub_cluster = cluster(&mut ids, vec![sub_node]);
    let root_node = node(&mut ids, "RootNode", vec![sub_cluster], vec![]);
    let root_cluster = TypedClass::Instance {
        object: 1,
        id: root_cluster_id,
        properties: vec![TypedValues::Classes(vec![root_node])],
    };
    let bytes = build_fsm("st0201", vec![root_cluster], ids.0, Layout::Ps4);
    let calls = fsm_event_calls(&bytes, Layout::Ps4, "scr\\st0201\\fsm\\nested").expect("parses");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].action, StageEventAction::Scheduler);
    assert_eq!(calls[0].node, "SubNode");
    assert_eq!(
        calls[0].event_name,
        Some(EventName {
            stage: 201,
            number: 7
        })
    );
    assert_eq!(calls[1].action, StageEventAction::Fsm);
    assert_eq!(
        calls[1].event_name,
        Some(EventName {
            stage: 201,
            number: 7
        })
    );
}

#[test]
fn fsm_event_calls_refuses_unknown_xfs_major_and_malformed_bytes() {
    let unknown = AiFsm(XfsFile::Unknown {
        version: 14,
        bytes: Rest(vec![0, 0, 0, 0]),
    })
    .write(Layout::Pc)
    .expect("writes");
    let err = fsm_event_calls(&unknown, Layout::Pc, "bad\\fsm").expect_err("refused");
    assert!(matches!(
        err,
        StageEventsError::UnsupportedXfsVersion { version: 14, .. }
    ));

    let bad = fsm_event_calls(b"NOT_XFS", Layout::Pc, "corrupt\\fsm").expect_err("refused");
    assert!(matches!(bad, StageEventsError::Read { .. }));
}

fn class_id(name: &str) -> u32 {
    type_id_of_class(name).expect("known DTI class")
}

fn make_archive(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut arc = ResourceArchive::new(Ciphering::Plain);
    for (path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id: *type_id,
            quality: 2,
        };
        arc.entries
            .push(Entry::new(name, data).expect("entry compresses"));
    }
    arc.relayout().expect("relayouts");
    Archive::Resources(arc)
        .write(&Cipher::pc().expect("PC cipher"))
        .expect("archive writes")
}

fn stage_info_bytes(stage_no: i32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(b"sti\0");
    bytes.extend(81u32.to_le_bytes());
    bytes.extend(stage_no.to_le_bytes());
    // Remaining pointer/value fields of version 81 (all empty/zero).
    bytes.resize(bytes.len() + 117, 0);
    bytes
}

fn event_record(type_: u16, stage: u16, ev_no: u16, flag: u16, fname: &str) -> CEventParam {
    CEventParam {
        type_,
        stage,
        ev_no,
        flag,
        fname: Text::from(fname),
        quest_id: 0,
        light_ctrl: 0,
        start_fade_type: 0,
        end_fade_type: 0,
        sub_mixer_before: -1,
        sub_mixer_after: -1,
        om_aqc_scale: F32(1.0),
        om_list: List(Vec::new()),
    }
}

fn stage_list_bytes(stage_no: u32, message_id: u32) -> Vec<u8> {
    StageList::V34(Stages {
        stages: List(vec![stage_list::Info {
            stage_no,
            message_id,
            ..stage_list::Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("writes")
}

fn stage_names_bytes(names: &[&str]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("stage_list"),
        hash_table: None,
        indices: Vec::new(),
        messages: names.iter().map(|&s| Text::from(s)).collect(),
    })
    .write(Layout::Pc)
    .expect("writes")
}

fn enriched_stage_source() -> MemorySource {
    let evp = EventParam::V18(Tbl2Body {
        head: (),
        records: vec![
            event_record(2, 201, 1, EventFlag::Light1.bit(), "event\\st0201\\ev001"),
            // Shadowed duplicate for (201, 1): id 0 must win.
            event_record(0, 201, 1, 0, "event\\st0201\\ev001_shadow"),
        ],
    })
    .write(Layout::Pc)
    .expect("writes");
    let base = make_archive(&[
        (
            "scr\\stage_list",
            class_id(StageList::CLASS),
            stage_list_bytes(201, 1),
        ),
        ("base\\event\\event_list", class_id(EventParam::CLASS), evp),
    ]);
    let gui_cmn = make_archive(&[(
        "ui\\00_message\\common\\stage_list",
        class_id(GuiMessage::CLASS),
        stage_names_bytes(&["Unused", "Hydra Ridge"]),
    )]);
    let fsm_b = simple_fsm_bytes(
        "st0201",
        "NodeB",
        "CallSchedulerEvent",
        201,
        2,
        None,
        Layout::Pc,
    );
    let fsm_a = simple_fsm_bytes(
        "st0201",
        "NodeA",
        "CallFsmEvent",
        201,
        1,
        Some(&[42]),
        Layout::Pc,
    );
    let stage = make_archive(&[
        (
            "scr\\st0201\\etc\\st0201",
            class_id(StageInfo::CLASS),
            stage_info_bytes(201),
        ),
        ("scr\\st0201\\fsm\\b", class_id(AiFsm::CLASS), fsm_b),
        ("scr\\st0201\\fsm\\a", class_id(AiFsm::CLASS), fsm_a),
    ]);
    let ev_arc = make_archive(&[]);

    MemorySource::new(
        PC_BUILD,
        [
            (SourceName::Archive("base.arc".to_owned()), base),
            (SourceName::Archive("ui/gui_cmn.arc".to_owned()), gui_cmn),
            (
                SourceName::Archive("stage/st0201/st0201.arc".to_owned()),
                stage,
            ),
            (
                SourceName::Archive("event/st0201/st0201ev001.arc".to_owned()),
                ev_arc,
            ),
        ],
    )
}

#[test]
fn stage_events_enriches_calls_from_archives_and_event_list() {
    let source = enriched_stage_source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    let archives = ClientArchives {
        index: &index,
        source: &source,
        cipher: &cipher,
        own: None,
    };

    let result = stage_events(archives, Some(&source), 201).expect("stage_events succeeds");
    assert_eq!(result.number, 201);
    assert_eq!(result.name.as_deref(), Some("Hydra Ridge"));
    assert_eq!(result.archives, vec!["stage/st0201/st0201.arc"]);
    assert_eq!(result.fsm_count, 2);
    assert_eq!(result.calls.len(), 2);

    assert_eq!(result.calls[0].fsm_path, "scr\\st0201\\fsm\\a");
    assert_eq!(
        result.calls[0].registered,
        Some(RegisteredEvent {
            id: 0,
            kind: EventType::Fsm,
            flags: EventFlags(EventFlag::Light1.bit()),
            fname: "event\\st0201\\ev001".to_owned(),
        })
    );
    assert_eq!(
        result.calls[0].archive.as_deref(),
        Some("event/st0201/st0201ev001.arc")
    );
    assert_eq!(result.calls[0].npc_ids, vec![42]);

    assert_eq!(result.calls[1].fsm_path, "scr\\st0201\\fsm\\b");
    assert_eq!(result.calls[1].registered, None);
    assert_eq!(result.calls[1].archive, None);
}

#[test]
fn stage_events_handles_absent_event_list_and_zero_fsms_and_missing_stage() {
    let stage = make_archive(&[(
        "scr\\st0100\\etc\\st0100",
        class_id(StageInfo::CLASS),
        stage_info_bytes(100),
    )]);
    let source = MemorySource::new(
        PC_BUILD,
        [(
            SourceName::Archive("stage/st0100/st0100.arc".to_owned()),
            stage,
        )],
    );
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    let archives = ClientArchives {
        index: &index,
        source: &source,
        cipher: &cipher,
        own: None,
    };

    let ok = stage_events(archives, None, 100).expect("succeeds with 0 fsms and no event_list");
    assert_eq!(ok.name, None);
    assert_eq!(ok.fsm_count, 0);
    assert_eq!(ok.calls, Vec::new());

    let err = stage_events(
        ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: None,
        },
        None,
        999,
    )
    .expect_err("unknown stage fails");
    assert!(matches!(err, StageEventsError::NoStage(999)));
}

#[test]
fn stage_events_errors_when_event_list_is_present_and_malformed() {
    let stage = make_archive(&[(
        "scr\\st0100\\etc\\st0100",
        class_id(StageInfo::CLASS),
        stage_info_bytes(100),
    )]);
    let bad_base = make_archive(&[(
        "base\\event\\event_list",
        class_id(EventParam::CLASS),
        b"BAD_EVP".to_vec(),
    )]);
    let source = MemorySource::new(
        PC_BUILD,
        [
            (SourceName::Archive("base.arc".to_owned()), bad_base),
            (
                SourceName::Archive("stage/st0100/st0100.arc".to_owned()),
                stage,
            ),
        ],
    );
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    let err = stage_events(
        ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: None,
        },
        None,
        100,
    )
    .expect_err("malformed event_list must error");
    assert!(matches!(err, StageEventsError::Read { .. }));
}
