//! Builders for synthetic `rAIFSM` XFS state-machine fixtures.

use ddon_client::core::Resource;
use ddon_client::tbl2::types::F32;
use ddon_client::xfs::{
    AiFsm, Bytes, ObjectType, Property, TypedClass, TypedValues, TypedXfs, XfsFile,
};
use ddon_client::{Layout, Text};

/// Sequential object-id allocator for synthetic XFS graphs.
pub struct IdGen(pub u16);

impl IdGen {
    /// Return the current id and advance the counter.
    pub const fn next(&mut self) -> u16 {
        let id = self.0;
        self.0 += 1;
        id
    }
}

/// Build a synthetic XFS [`Property`] descriptor with default flags and zero offsets.
pub fn xfs_prop(name: &str, kind: u8, bytes: Bytes) -> Property {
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

/// Standard `rAIFSM` object type table used by synthetic state-machine fixtures.
pub fn fsm_objects() -> Vec<ObjectType> {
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
                xfs_prop("mOwnerObjectName", 14, Bytes::Pointer),
                xfs_prop("mpRootCluster", 2, Bytes::Pointer),
            ],
        ),
        // 1: cAIFSMCluster
        obj(
            0x1886_8106,
            vec![
                xfs_prop("mName", 14, Bytes::Pointer),
                xfs_prop("mpNodeList", 2, Bytes::Pointer),
            ],
        ),
        // 2: cAIFSMNode
        obj(
            0x5035_d8fd,
            vec![
                xfs_prop("mUniqueId", 6, Bytes::Fixed(4)),
                xfs_prop("mName", 14, Bytes::Pointer),
                xfs_prop("mpSubCluster", 2, Bytes::Pointer),
                xfs_prop("mpProcessList", 2, Bytes::Pointer),
                xfs_prop("mpLinkList", 2, Bytes::Pointer),
            ],
        ),
        // 3: cAIFSMNodeProcess
        obj(
            0x609d_b540,
            vec![
                xfs_prop("mContainerName", 14, Bytes::Pointer),
                xfs_prop("mpParameter", 2, Bytes::Pointer),
            ],
        ),
        // 4: cFSMOrderParamCallEvent
        obj(
            0x51f3_8e90,
            vec![
                xfs_prop("mStageNo", 10, Bytes::Fixed(4)),
                xfs_prop("mEventNo", 10, Bytes::Fixed(4)),
                xfs_prop("mNpcArray", 1, Bytes::Pointer),
            ],
        ),
        // 5: cAIFSMLink
        obj(
            0x63e6_a949,
            vec![
                xfs_prop("mConditionName", 14, Bytes::Pointer),
                xfs_prop("mPriority", 10, Bytes::Fixed(4)),
                xfs_prop("mpDestinationNode", 2, Bytes::Pointer),
                xfs_prop("mDestinationNodeId", 6, Bytes::Fixed(4)),
            ],
        ),
        // 6: generic wait param
        obj(
            0x1111_2222,
            vec![xfs_prop("mWaitTime", 12, Bytes::Fixed(4))],
        ),
    ]
}

/// Build a `cAIFSMNode` instance.
pub fn fsm_node(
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

/// Build a `cAIFSMLink` targeting a node by `dest_id`.
pub fn fsm_link_by_id(ids: &mut IdGen, condition: &str, priority: i32, dest_id: u32) -> TypedClass {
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

/// Build a `cAIFSMLink` targeting a node by XFS instance reference `target_xfs_id`.
pub fn fsm_link_by_ref(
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

/// Build a `(CallFsmEvent, Wait)` process pair for synthetic FSM nodes.
pub fn build_fsm_processes(
    ids: &mut IdGen,
    stage_no: i32,
    event_no: i32,
) -> (TypedClass, TypedClass) {
    let call_param = TypedClass::Instance {
        object: 4,
        id: ids.next(),
        properties: vec![
            TypedValues::Signed(vec![i64::from(stage_no)]),
            TypedValues::Signed(vec![i64::from(event_no)]),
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

/// Build the canonical 4-node multi-cluster `rAIFSM` fixture in PC layout.
pub fn build_complex_fsm() -> Vec<u8> {
    let mut ids = IdGen(1);
    let (call_proc, wait_proc) = build_fsm_processes(&mut ids, 100, 1);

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
    let idle_link = fsm_link_by_id(&mut ids, "enemy_spotted", 1, 20);
    let idle = fsm_node(
        &mut ids,
        10,
        "IdleState",
        vec![],
        vec![wait_proc],
        vec![idle_link],
    );
    let combat_link = fsm_link_by_id(&mut ids, "lost_target", 2, 10);
    let combat = fsm_node(
        &mut ids,
        20,
        "CombatEntry",
        vec![sub_cluster],
        vec![],
        vec![combat_link],
    );
    let finish = fsm_node(&mut ids, 40, "VictoryEnd", vec![], vec![], vec![]);
    let root_cluster = TypedClass::Instance {
        object: 1,
        id: ids.next(),
        properties: vec![
            TypedValues::Strings(vec![Text::from("Root")]),
            TypedValues::Classes(vec![idle, combat, finish]),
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
                TypedValues::Strings(vec![Text::from("em010100")]),
                TypedValues::Classes(vec![root_cluster]),
            ],
        },
    };
    AiFsm(XfsFile::V15(typed.graph().expect("valid fsm")))
        .write(Layout::Pc)
        .expect("writes fsm")
}
