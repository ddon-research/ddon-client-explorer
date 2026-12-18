use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::{Resource, Rest};
use ddon_client::xfs::{AiFsm, TypedClass, TypedValues, TypedXfs, XfsFile};
use ddon_client_test::fixture::event::fsm::{
    IdGen, build_fsm_processes, fsm_link_by_id, fsm_link_by_ref, fsm_node, fsm_objects,
};
use ddon_export::convo_graph::{ConvoGraphError, StateGraph, StateNodeKind};
use rstest::rstest;
use std::collections::BTreeSet;

fn build_complex_fsm(layout: Layout) -> Vec<u8> {
    let mut ids = IdGen(1);
    let (call_proc, wait_proc) = build_fsm_processes(&mut ids, 201, 5);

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
