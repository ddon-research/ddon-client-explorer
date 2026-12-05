//! What the framed family adds to the whole folder's checks; its rows read the
//! client's files through the command line.

use crate::support::FamilyInfo;

/// The framed classes the generator reads, by name.
const CLASSES: &[&str] = &[
    "rAIPawnAutoMotionTbl",
    "rAISensor",
    "rAreaInfo",
    "rAreaInfoJointArea",
    "rAreaInfoStage",
    "rCycleQuestInfo",
    "rDungeonMarker",
    "rFieldAreaMarkerInfo",
    "rJobTutorialQuestList",
    "rLandInfo",
    "rPawnQuestTalk",
    "rQuestMarkerInfo",
    "rSituationMsgCtrl",
    "rSoundAreaInfo",
    "rTutorialDialogMessage",
    "rTutorialList",
    "rTutorialQuestGroup",
    "rWaypoint",
    "rWaypoint2",
    "rWeatherEffectParam",
    "rWeatherStageInfo",
];

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: CLASSES,
    same_crossed: CLASSES,
    ..FamilyInfo::NONE
};
