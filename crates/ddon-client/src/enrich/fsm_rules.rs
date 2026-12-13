//! `rAIFSM` XFS node parameter enrichment rules (quest, stage, NPC, and node enum fields).

use super::NameKind;
use super::rules::{Lookup, Rule};

const fn enumerated(record: &'static str, field: &'static str, name: &'static str) -> Rule {
    Rule {
        class: "rAIFSM",
        record,
        field,
        lookup: Lookup::Enum(name),
    }
}

const fn kind(kind: NameKind, record: &'static str, field: &'static str) -> Rule {
    Rule {
        class: "rAIFSM",
        record,
        field,
        lookup: Lookup::Kind(kind),
    }
}

/// Enrichment rules for `rAIFSM` node parameter XFS classes.
pub(super) const FSM_RULES: &[Rule] = &[
    kind(NameKind::Quest, "cFSMBase::cParamCallMessage", "mQstNo"),
    enumerated(
        "cFSMBase::cParamCallMessage",
        "mMsgType",
        "ParamCallMessageType",
    ),
    kind(
        NameKind::Quest,
        "cFSMBase::cParamCallMessageFortDef_Common",
        "mQstNo",
    ),
    enumerated(
        "cFSMBase::cParamCallMessageFortDef_Common",
        "mMsgType",
        "ParamCallMessageType",
    ),
    kind(NameKind::Quest, "cFSMOrderParamCallAnnounce", "mQuestId"),
    enumerated(
        "cFSMOrderParamCallAnnounce",
        "mType",
        "ParamCallAnnounceType",
    ),
    kind(NameKind::Stage, "cFSMOrderParamCallEvent", "mStageNo"),
    kind(NameKind::Npc, "cFSMOrderParamCallEvent::cNpcId", "mNpcId"),
    kind(NameKind::Quest, "cFSMOrderParamSetOpenDoor", "mQuestId"),
    // `cFSMOrderParamSetDispUnit` (`0x44cb6e91`).
    kind(NameKind::Quest, "0x44cb6e91", "mQstId"),
    // `cFSMOrderParamSetLocationName` (`0x52393dfc`).
    kind(NameKind::Stage, "0x52393dfc", "mStageNo"),
    enumerated(
        "cFSMUnit::cParamSetAction",
        "mActionType",
        "ParamSetActionType",
    ),
    enumerated(
        "cFSMUnit::cParamSetChangeThink",
        "mThink",
        "ParamSetChangeThinkType",
    ),
    enumerated("cFSMUnit::cParamSetEffect", "mAct", "ParamSetEffectActType"),
    enumerated(
        "cFSMUnit::cParamSetNeck",
        "mTargetType",
        "ParamSetNeckTargetType",
    ),
    enumerated(
        "cFSMUnit::cParamSetWaypoint",
        "mType",
        "ParamSetWaypointType",
    ),
];
