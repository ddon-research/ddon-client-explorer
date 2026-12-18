use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::{Resource, Rest};
use ddon_client::framed::{PawnQuestTalk, PawnQuestTalkV1, RPawnQuestTalkCTalkData};
use ddon_client::gui_message::{GuiMessage, Index as GmdIndex, Package};
use ddon_client::tbl2::types::List;
use ddon_client::xfs::{Bytes, ObjectType, Scenario, TypedClass, TypedValues, TypedXfs, XfsFile};
use ddon_client_test::fixture::event::fsm::{IdGen, xfs_prop as prop};
use ddon_export::convo_graph::{
    ConvoGraphError, DialogueGraph, DialogueNodeKind, GmdLookup, MessageLookup,
};
use rstest::rstest;

fn scenario_objects() -> Vec<ObjectType> {
    let obj = |dti, properties| ObjectType {
        dti,
        init: false,
        reserved: 0,
        properties,
    };
    vec![
        // 0: rScenario
        obj(
            0x65b2_75e5,
            vec![
                prop("mName", 14, Bytes::Pointer),
                prop("mpElementList", 2, Bytes::Pointer),
            ],
        ),
        // 1: cScenario
        obj(
            0x5e09_23d7,
            vec![
                prop("mUniqueId", 6, Bytes::Fixed(4)),
                prop("mName", 14, Bytes::Pointer),
                prop("mSpeakerName", 14, Bytes::Pointer),
                prop("mMsgId", 6, Bytes::Fixed(4)),
                prop("mpParam", 2, Bytes::Pointer),
                prop("mpTrue", 2, Bytes::Pointer),
                prop("mpFalse", 2, Bytes::Pointer),
                prop("mNextId", 6, Bytes::Fixed(4)),
            ],
        ),
        // 2: cScenarioParam
        obj(
            0x3a21_d417,
            vec![
                prop("mTaskType", 6, Bytes::Fixed(4)),
                prop("mBootType", 6, Bytes::Fixed(4)),
                prop("mCheckType", 6, Bytes::Fixed(4)),
                prop("mStatus", 6, Bytes::Fixed(4)),
            ],
        ),
    ]
}

#[expect(
    clippy::too_many_arguments,
    reason = "test scenario builder accepts node fields directly"
)]
fn scenario_step(
    ids: &mut IdGen,
    uid: u32,
    name: &str,
    speaker: &str,
    msg_id: u32,
    param: Option<TypedClass>,
    true_branch: Vec<TypedClass>,
    false_branch: Vec<TypedClass>,
    next_id: Option<u32>,
) -> TypedClass {
    let param_list = param.map_or_else(
        || vec![TypedClass::Null { inst: false, id: 0 }],
        |p| vec![p],
    );
    let next_list = next_id.map_or_else(Vec::new, |id| vec![u64::from(id)]);
    TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![
            TypedValues::Unsigned(vec![u64::from(uid)]),
            TypedValues::Strings(vec![Text::from(name)]),
            TypedValues::Strings(vec![Text::from(speaker)]),
            TypedValues::Unsigned(vec![u64::from(msg_id)]),
            TypedValues::Classes(param_list),
            TypedValues::Classes(true_branch),
            TypedValues::Classes(false_branch),
            TypedValues::Unsigned(next_list),
        ],
    }
}

fn build_branching_scenario(layout: Layout) -> Vec<u8> {
    let mut ids = IdGen(1);
    let param = TypedClass::Instance {
        object: 2,
        id: ids.next(),
        properties: vec![
            TypedValues::Unsigned(vec![2]),
            TypedValues::Unsigned(vec![5]),
            TypedValues::Unsigned(vec![1]),
            TypedValues::Unsigned(vec![129]),
        ],
    };
    let accept = scenario_step(
        &mut ids,
        20,
        "AcceptLine",
        "Joseph",
        1,
        None,
        vec![],
        vec![],
        None,
    );
    // Decline links back to PromptChoice (uid 10) via mNextId to test cycle handling + ID links.
    let decline = scenario_step(
        &mut ids,
        30,
        "DeclineLine",
        "Joseph",
        2,
        None,
        vec![],
        vec![],
        Some(10),
    );
    let intro = scenario_step(
        &mut ids,
        10,
        "PromptChoice",
        "Joseph",
        0,
        Some(param),
        vec![accept],
        vec![decline],
        None,
    );

    let typed = TypedXfs {
        minor_version: 6,
        max_object_id: u32::from(ids.0),
        reserved: 0,
        objects: scenario_objects(),
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from("q0001_talk")]),
                TypedValues::Classes(vec![intro]),
            ],
        },
    };
    Scenario(XfsFile::V15(typed.graph().expect("valid scenario")))
        .write(layout)
        .expect("writes scenario")
}

fn build_sample_gmd(layout: Layout) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("q0001"),
        hash_table: None,
        indices: vec![
            GmdIndex {
                index: 0,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from("Q0001_INTRO"),
                link: None,
            },
            GmdIndex {
                index: 1,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from("Q0001_ACCEPT"),
                link: None,
            },
        ],
        messages: vec![
            Text::from("Arisen, will you aid us?"),
            Text::from("Thank you. Head to the rift."),
            Text::from("Return when you are ready."),
        ],
    })
    .write(layout)
    .expect("writes gmd")
}

#[rstest]
#[case::with_gmd(true)]
#[case::without_gmd_fallback(false)]
fn dialogue_graph_from_scenario_resolves_branches_and_fallback(#[case] with_gmd: bool) {
    let sce_bytes = build_branching_scenario(Layout::Pc);
    let gmd_bytes = build_sample_gmd(Layout::Pc);
    let lookup = GmdLookup::from_bytes(&gmd_bytes, Layout::Pc).expect("parses gmd");
    assert_eq!(lookup.len(), 3);
    assert!(!lookup.is_empty());
    assert_eq!(
        lookup.get_by_key("Q0001_INTRO").as_deref(),
        Some("Arisen, will you aid us?")
    );
    assert_eq!(lookup.get(99), None);

    let resolver = |id| lookup.get(id);
    let messages: MessageLookup<'_> =
        with_gmd.then_some(&resolver as &dyn Fn(u32) -> Option<String>);
    let graph = DialogueGraph::from_scenario(&sce_bytes, Layout::Pc, messages).expect("parses");

    assert_eq!(graph.title, "q0001_talk");
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.edges.len(), 4);

    let root = &graph.nodes[0];
    assert_eq!(root.kind, DialogueNodeKind::Root);

    let intro = graph
        .nodes
        .iter()
        .find(|n| n.name == "PromptChoice")
        .expect("PromptChoice");
    assert_eq!(intro.speaker.as_deref(), Some("Joseph"));
    assert_eq!(
        intro.task_type.as_deref(),
        Some("SCENARIO_TASK_FSM | SCENARIO_BOOT_BTN")
    );
    assert_eq!(
        intro.condition.as_deref(),
        Some("SCENARIO_CHECK_AND & SCENARIO_STATUS_HIT | SCENARIO_STATUS_INIT")
    );
    if with_gmd {
        assert_eq!(intro.text.as_deref(), Some("Arisen, will you aid us?"));
        assert_eq!(intro.summary, "Arisen, will you aid us?");
    } else {
        assert_eq!(intro.text, None);
        assert_eq!(intro.summary, "[msg #0]");
    }

    let accept = graph
        .nodes
        .iter()
        .find(|n| n.name == "AcceptLine")
        .expect("AcceptLine");
    let decline = graph
        .nodes
        .iter()
        .find(|n| n.name == "DeclineLine")
        .expect("DeclineLine");
    assert_eq!(accept.layer, 2);
    assert_eq!(decline.layer, 2);
    assert!((accept.x + decline.x).abs() < 1e-4);
    assert!((accept.x - decline.x).abs() > 100.0);
    assert!(
        graph
            .edges
            .iter()
            .any(|e| e.from == decline.id && e.to == intro.id && e.label == "next")
    );
}

#[rstest]
#[case::empty(vec![], 0, 0)]
#[case::grouped_talks(
    vec![
        RPawnQuestTalkCTalkData { group_serial: 0, msg_type: 1, res_type: 1, parsonality: 0 },
        RPawnQuestTalkCTalkData { group_serial: 1, msg_type: 1, res_type: 1, parsonality: 2 },
        RPawnQuestTalkCTalkData { group_serial: 2, msg_type: 13, res_type: 0, parsonality: 1 },
    ],
    6,
    5
)]
fn dialogue_graph_from_pawn_quest_talk_builds_tree(
    #[case] entries: Vec<RPawnQuestTalkCTalkData>,
    #[case] expected_nodes: usize,
    #[case] expected_edges: usize,
) {
    let pqt_bytes = PawnQuestTalk::V1(Box::new(PawnQuestTalkV1 {
        talk_data_list: List(entries),
    }))
    .write(Layout::Pc)
    .expect("writes pqt");
    let gmd_bytes = build_sample_gmd(Layout::Pc);
    let lookup = GmdLookup::from_bytes(&gmd_bytes, Layout::Pc).expect("parses gmd");
    let resolver = |id| lookup.get(id);

    let graph = DialogueGraph::from_pawn_quest_talk(&pqt_bytes, Layout::Pc, Some(&resolver))
        .expect("parses pqt");
    assert_eq!(graph.nodes.len(), expected_nodes);
    assert_eq!(graph.edges.len(), expected_edges);

    if expected_nodes > 0 {
        let first_talk = graph
            .nodes
            .iter()
            .find(|n| n.message_id == Some(0))
            .expect("talk 0");
        assert_eq!(first_talk.text.as_deref(), Some("Arisen, will you aid us?"));
        assert_eq!(first_talk.speaker.as_deref(), Some("Pawn (personality 0)"));
    }
}

#[test]
fn dialogue_graph_and_gmd_lookup_refuse_malformed_and_unknown_versions() {
    assert!(matches!(
        DialogueGraph::from_scenario(b"BAD_SCE", Layout::Pc, None),
        Err(ConvoGraphError::Read {
            class: "rScenario",
            ..
        })
    ));

    let unknown_sce = Scenario(XfsFile::Unknown {
        version: 13,
        bytes: Rest(vec![0, 0, 0, 0]),
    })
    .write(Layout::Pc)
    .expect("writes");
    assert!(matches!(
        DialogueGraph::from_scenario(&unknown_sce, Layout::Pc, None),
        Err(ConvoGraphError::UnsupportedVersion {
            class: "rScenario",
            version: 13
        })
    ));

    let unknown_pqt = PawnQuestTalk::Unknown {
        version: 9,
        bytes: Rest(vec![0, 0, 0, 0]),
    }
    .write(Layout::Pc)
    .expect("writes");
    assert!(matches!(
        DialogueGraph::from_pawn_quest_talk(&unknown_pqt, Layout::Pc, None),
        Err(ConvoGraphError::UnsupportedVersion {
            class: "rPawnQuestTalk",
            version: 9
        })
    ));
    assert!(matches!(
        DialogueGraph::from_pawn_quest_talk(b"BAD_PQT", Layout::Pc, None),
        Err(ConvoGraphError::Read {
            class: "rPawnQuestTalk",
            ..
        })
    ));

    let unknown_gmd = GuiMessage::Unknown {
        version: 42,
        bytes: Rest(vec![0, 0, 0, 0]),
    }
    .write(Layout::Pc)
    .expect("writes");
    assert!(matches!(
        GmdLookup::from_bytes(&unknown_gmd, Layout::Pc),
        Err(ConvoGraphError::UnsupportedVersion {
            class: "rGUIMessage",
            version: 42
        })
    ));
    assert!(matches!(
        GmdLookup::from_bytes(b"BAD_GMD", Layout::Pc),
        Err(ConvoGraphError::Read {
            class: "rGUIMessage",
            ..
        })
    ));
}
