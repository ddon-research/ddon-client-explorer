use super::{IdGen, prop};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::{Resource, Rest};
use ddon_client::tbl2::types::F32;
use ddon_client::xfs::{AiFsm, Bytes, ObjectType, TypedClass, TypedValues, TypedXfs, XfsFile};
use ddon_export::convo_graph::{ConvoGraphError, StateGraph, StateNodeKind};
use rstest::rstest;
use std::collections::BTreeSet;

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
        obj(
            0x1886_8106,
            vec![
                prop("mName", 14, Bytes::Pointer),
                prop("mpNodeList", 2, Bytes::Pointer),
            ],
        ),
        // 2: cAIFSMNode
        obj(
            0x5035_d8fd,
            vec![
                prop("mUniqueId", 6, Bytes::Fixed(4)),
                prop("mName", 14, Bytes::Pointer),
                prop("mpSubCluster", 2, Bytes::Pointer),
                prop("mpProcessList", 2, Bytes::Pointer),
                prop("mpLinkList", 2, Bytes::Pointer),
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
        // 5: cAIFSMLink
        obj(
            0x63e6_a949,
            vec![
                prop("mConditionName", 14, Bytes::Pointer),
                prop("mPriority", 10, Bytes::Fixed(4)),
                prop("mpDestinationNode", 2, Bytes::Pointer),
                prop("mDestinationNodeId", 6, Bytes::Fixed(4)),
            ],
        ),
        // 6: generic param
        obj(0x1111_2222, vec![prop("mWaitTime", 12, Bytes::Fixed(4))]),
    ]
}

fn fsm_node(
    ids: &mut IdGen,
    uid: u32,
    name: &str,
    subclusters: Vec<TypedClass>,
    processes: Vec<TypedClass>,
    links: Vec<TypedClass>,
) -> TypedClass {
    TypedClass::Instance {
        object: 2,
        id: ids.next(),
        properties: vec![
            TypedValues::Unsigned(vec![u64::from(uid)]),
            TypedValues::Strings(vec![Text::from(name)]),
            TypedValues::Classes(subclusters),
            TypedValues::Classes(processes),
            TypedValues::Classes(links),
        ],
    }
}

fn fsm_link_by_id(ids: &mut IdGen, condition: &str, priority: i32, dest_id: u32) -> TypedClass {
    TypedClass::Instance {
        object: 5,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from(condition)]),
            TypedValues::Signed(vec![i64::from(priority)]),
            TypedValues::Classes(vec![TypedClass::Null { inst: false, id: 0 }]),
            TypedValues::Unsigned(vec![u64::from(dest_id)]),
        ],
    }
}

fn fsm_link_by_ref(
    ids: &mut IdGen,
    condition: &str,
    priority: i32,
    target_xfs_id: u16,
) -> TypedClass {
    TypedClass::Instance {
        object: 5,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from(condition)]),
            TypedValues::Signed(vec![i64::from(priority)]),
            TypedValues::Classes(vec![TypedClass::Reference {
                object: 2,
                id: target_xfs_id,
            }]),
            TypedValues::Unsigned(vec![0]),
        ],
    }
}

fn build_fsm_processes(ids: &mut IdGen) -> (TypedClass, TypedClass) {
    let call_param = TypedClass::Instance {
        object: 4,
        id: ids.next(),
        properties: vec![
            TypedValues::Signed(vec![201]),
            TypedValues::Signed(vec![5]),
            TypedValues::Classes(vec![TypedClass::Null { inst: false, id: 0 }]),
        ],
    };
    let call_proc = TypedClass::Instance {
        object: 3,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("CallFsmEvent")]),
            TypedValues::Classes(vec![call_param]),
        ],
    };
    let wait_param = TypedClass::Instance {
        object: 6,
        id: ids.next(),
        properties: vec![TypedValues::F32(vec![F32(2.5)])],
    };
    let wait_proc = TypedClass::Instance {
        object: 3,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("Wait")]),
            TypedValues::Classes(vec![wait_param]),
        ],
    };
    (call_proc, wait_proc)
}

fn build_complex_fsm(layout: Layout) -> Vec<u8> {
    let mut ids = IdGen(1);
    let (call_proc, wait_proc) = build_fsm_processes(&mut ids);

    let sub_link = fsm_link_by_id(&mut ids, "completed", 1, 40);
    let sub_leaf = fsm_node(
        &mut ids,
        30,
        "SubAction",
        vec![],
        vec![call_proc],
        vec![sub_link],
    );
    let sub_cluster = TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("CombatSub")]),
            TypedValues::Classes(vec![sub_leaf]),
        ],
    };

    let idle_link_a = fsm_link_by_id(&mut ids, "see_player", 10, 20);
    let idle_link_b = fsm_link_by_id(&mut ids, "skip_to_end", 1, 40);
    let idle_xfs_id = ids.0;
    let idle = fsm_node(
        &mut ids,
        10,
        "Idle",
        vec![],
        vec![wait_proc],
        vec![idle_link_a, idle_link_b],
    );

    let engage_link = fsm_link_by_ref(&mut ids, "lost_aggro", 5, idle_xfs_id);
    let engage = fsm_node(
        &mut ids,
        20,
        "Engage",
        vec![sub_cluster],
        vec![],
        vec![engage_link],
    );
    let done = fsm_node(&mut ids, 40, "Done", vec![], vec![], vec![]);

    let root_cluster = TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("Root")]),
            TypedValues::Classes(vec![idle, engage, done]),
        ],
    };

    let typed = TypedXfs {
        minor_version: 2,
        max_object_id: u32::from(ids.0),
        reserved: 0,
        objects: fsm_objects(),
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from("st0201_boss")]),
                TypedValues::Classes(vec![root_cluster]),
            ],
        },
    };
    AiFsm(XfsFile::V15(typed.graph().expect("valid fsm graph")))
        .write(layout)
        .expect("writes AiFsm")
}

#[rstest]
#[case::pc(Layout::Pc)]
#[case::ps4(Layout::Ps4)]
fn state_graph_extracts_nodes_edges_actions_and_centered_layout(#[case] layout: Layout) {
    let bytes = build_complex_fsm(layout);
    let graph_a = StateGraph::from_bytes(&bytes, layout).expect("parses fsm");
    let graph_b = StateGraph::from_bytes(&bytes, layout).expect("parses deterministically");
    assert_eq!(graph_a, graph_b);

    assert_eq!(graph_a.owner, "st0201_boss");
    assert_eq!(graph_a.minor_version, 2);
    assert_eq!(graph_a.nodes.len(), 4);
    assert_eq!(graph_a.edges.len(), 5);

    let idle = graph_a
        .nodes
        .iter()
        .find(|n| n.name == "Idle")
        .expect("Idle");
    assert_eq!(idle.kind, StateNodeKind::Entry);
    assert_eq!(idle.actions, vec!["Wait(mWaitTime=2.50)"]);

    let engage = graph_a
        .nodes
        .iter()
        .find(|n| n.name == "Engage")
        .expect("Engage");
    assert_eq!(engage.kind, StateNodeKind::SubCluster);

    let sub = graph_a
        .nodes
        .iter()
        .find(|n| n.name == "SubAction")
        .expect("SubAction");
    assert_eq!(sub.cluster.as_deref(), Some("Root/CombatSub"));
    assert_eq!(sub.actions, vec!["CallFsmEvent(st0201ev005)"]);

    let done = graph_a
        .nodes
        .iter()
        .find(|n| n.name == "Done")
        .expect("Done");
    assert_eq!(done.kind, StateNodeKind::Terminal);

    assert!(idle.layer < engage.layer);
    assert!(engage.layer < sub.layer);
    assert!(sub.layer < done.layer);
    assert!(idle.y < done.y);
    let mut coords = BTreeSet::new();
    for node in &graph_a.nodes {
        assert!(node.x.is_finite() && node.y.is_finite());
        assert!(coords.insert((node.x.to_bits(), node.y.to_bits())));
    }
}

#[test]
fn state_graph_handles_empty_cluster_and_errors() {
    let empty = TypedXfs {
        minor_version: 2,
        max_object_id: 1,
        reserved: 0,
        objects: fsm_objects(),
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from("empty_owner")]),
                TypedValues::Classes(vec![TypedClass::Null { inst: false, id: 0 }]),
            ],
        },
    };
    let empty_bytes = AiFsm(XfsFile::V15(empty.graph().expect("valid")))
        .write(Layout::Pc)
        .expect("writes");
    let graph = StateGraph::from_bytes(&empty_bytes, Layout::Pc).expect("parses");
    assert_eq!(graph.owner, "empty_owner");
    assert_eq!(graph.nodes.len(), 0);
    assert_eq!(graph.edges.len(), 0);

    let unknown = AiFsm(XfsFile::Unknown {
        version: 14,
        bytes: Rest(vec![0, 0, 0, 0]),
    })
    .write(Layout::Pc)
    .expect("writes");
    assert!(matches!(
        StateGraph::from_bytes(&unknown, Layout::Pc),
        Err(ConvoGraphError::UnsupportedVersion {
            class: "rAIFSM",
            version: 14
        })
    ));
    assert!(matches!(
        StateGraph::from_bytes(b"NOT_FSM", Layout::Pc),
        Err(ConvoGraphError::Read {
            class: "rAIFSM",
            ..
        })
    ));
}
