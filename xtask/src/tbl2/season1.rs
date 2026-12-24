//! Season 1 (`01010004..=01020003`) version compatibility tables for the generated `tbl2` and
//! `framed` resource classes.
//!
//! Each class listed in [`SAME_LAYOUT`] loads its season 2 version word with the same wire layout
//! in the season 1 client (`01010004`), so its variant cites `01010004..=02030010`. Each class in
//! [`VERSION_ONLY`] loads an older version word with the same wire layout in the season 1 client,
//! so the generator emits an extra variant citing `01010004..=01020003`.

/// `rTbl2` and `framed` classes whose season 2 version word and wire layout match season 1.
pub(crate) const SAME_LAYOUT: &[&str] = &[
    "rAIPawnActNoSwitch",
    "rAIPawnSkillParamTbl",
    "rAISensor",
    "rAchievement",
    "rAchievementHeader",
    "rAcquirement-rAbilityAddData",
    "rAcquirement-rAbilityData",
    "rAcquirement-rCustomSkillData",
    "rAcquirement-rNormalSkillData",
    "rActorLight",
    "rAdjLimitParam",
    "rAdjustParam",
    "rAreaInfoJointArea",
    "rAreaInfoStage",
    "rBakeJoint",
    "rBitTable",
    "rCalcDamageAtdmAdj",
    "rCalcDamageAtdmAdjRate",
    "rCalcDamageLvAdj",
    "rCaughtDamageRateRefTbl",
    "rCaughtDamageRateTbl",
    "rCharacterEditCameraParam",
    "rCharacterEditColorDef",
    "rCharacterEditModelPalette",
    "rCharacterEditMuscle",
    "rCharacterEditPresetPalette",
    "rCharacterEditTexturePalette",
    "rCharacterEditVoicePalette",
    "rCraftCapPass",
    "rCraftElementExp",
    "rCraftQuality",
    "rCraftSkillCost",
    "rCraftSkillSpd",
    "rCraftUpGradeExp",
    "rCustimShlLimit",
    "rCycleQuestInfo",
    "rDmJobPawnAdjParam",
    "rDmVecWeightParam",
    "rEmDamageDirInfo",
    "rEmDmgTimerTbl",
    "rEmEffectTable",
    "rEmScaleTable",
    "rEmScrAdjust",
    "rEmSoundTable",
    "rEmStatusAdj",
    "rEmblemColorTable",
    "rEnemyGroup",
    "rEnemyLocalEst",
    "rEnemyLocalShelTable",
    "rEnemyMaterialTable",
    "rEnemyReactResEx",
    "rEnemyStatusChange",
    "rEquipPreset",
    "rEquipPresetPalette",
    "rEvaluationTable",
    "rFacialEditJointPreset",
    "rFatAdjust",
    "rGUIDogmaOrb",
    "rGatheringItem",
    "rHeadCtrl",
    "rHumanEnemyCustomSkill",
    "rHumanEnemyEquip",
    "rHumanEnemyPreset",
    "rIKCtrl",
    "rJobLevelUpTbl2",
    "rJobMasterCtrl",
    "rJobTutorialQuestList",
    "rJointEx2",
    "rJointInfo",
    "rJointOrder",
    "rLargeCameraParam",
    "rLayoutPreset",
    "rLegCtrl",
    "rMagicChantParam",
    "rMagicCommandWord",
    "rMotionFilter",
    "rMotionParam",
    "rNamedParam",
    "rNpcConstItem",
    "rNpcCustomSkill",
    "rNpcMeetingPlace",
    "rOcdElectricParam",
    "rOcdIrAdj",
    "rPartsCtrlTable",
    "rPlayerExpTable",
    "rPrologueHmStatus",
    "rPushRate",
    "rQuestHistoryData",
    "rQuestMarkerInfo",
    "rQuestSequenceList",
    "rRageTable",
    "rReplaceWardGmdList",
    "rShakeCtrl",
    "rShlLimit",
    "rShopGoods",
    "rShotReqInfo",
    "rShrinkBlowValue",
    "rSituationMsgCtrl",
    "rSndPitchLimit",
    "rSoundOptData",
    "rSoundParamOfs",
    "rStageMap",
    "rStageToSpot",
    "rStartPosArea",
    "rStatusCheck",
    "rStatusGainTable",
    "rTargetCursorOffset",
    "rTbl2ChatMacro",
    "rTutorialDialogMessage",
    "rTutorialQuestGroup",
    "rVfxLightInfluence",
    "rWaypoint",
    "rWeaponOffset",
    "rWeaponResTable",
    "rWeatherEffectParam",
    "rWeatherFogInfo",
    "rWeatherInfoTbl",
    "rWeatherParamEfcInfo",
    "rWeatherParamInfoTbl",
    "rWeatherStageInfo",
    "rWepCateResTbl",
];

/// `rTbl2` and `framed` classes whose season 1 build loads an older version word with the same
/// wire layout as season 2.
pub(crate) const VERSION_ONLY: &[(&str, u32)] = &[
    ("rAreaMasterRankData", 2),
    ("rCatchInfoParam", 17),
    ("rCaughtInfoParam", 13),
    ("rCollGeom", 105),
    ("rCollIndex", 105),
    ("rEmBaseInfoSv", 3),
    ("rEmLvUpParam", 6),
    ("rEmWorkRateTable", 257),
    ("rOcdImmuneParamRes", 18),
    ("rOcdStatusParamRes", 18),
    ("rTutorialList", 3),
];

/// `rTbl2` and `framed` classes whose season 1 build loads an older version word with a distinct
/// wire layout, supplied by a hand-written record (and optional head) type.
pub(crate) struct ExtraVariant {
    pub(crate) class: &'static str,
    pub(crate) version: u32,
    /// Head type for `Tbl2Body<Head, Record>` (unused for `framed` classes).
    pub(crate) head: &'static str,
    pub(crate) record: &'static str,
}

/// `rTbl2` and `framed` classes whose season 1 build loads an older version word with a distinct
/// wire layout.
pub(crate) const EXTRA_VARIANTS: &[ExtraVariant] = &[
    ExtraVariant {
        class: "rAIPawnAutoWordTbl",
        version: 3,
        head: "()",
        record: "super::season1::CAIPawnAutoWordNodeS1",
    },
    ExtraVariant {
        class: "rAIPawnEmParam",
        version: 12,
        head: "AIPawnEmParamHead",
        record: "super::season1::CAIPawnEmNodeS1",
    },
    ExtraVariant {
        class: "rAIPawnOrder",
        version: 13,
        head: "()",
        record: "super::season1::CAIPawnOrderParamS1",
    },
    ExtraVariant {
        class: "rAreaMasterSpotData",
        version: 6,
        head: "()",
        record: "super::season1::CAreaMasterSpotDataS1",
    },
    ExtraVariant {
        class: "rAreaMasterSpotDetailData",
        version: 3,
        head: "()",
        record: "super::season1::CAreaMasterSpotDetailDataS1",
    },
    ExtraVariant {
        class: "rAttackParam",
        version: 105,
        head: "()",
        record: "super::season1::CAttackParamS1",
    },
    ExtraVariant {
        class: "rChildRegionStatusParam",
        version: 50,
        head: "()",
        record: "super::season1::CChildRegionStatusParamS1",
    },
    ExtraVariant {
        class: "rChildRegionStatusParamList",
        version: 50,
        head: "()",
        record: "super::season1::CChildRegionStatusParamListS1",
    },
    ExtraVariant {
        class: "rDmJobAdjParam",
        version: 7,
        head: "()",
        record: "super::season1::CDmJobAdjParamS1",
    },
    ExtraVariant {
        class: "rDmLvPawnAdjParam",
        version: 1,
        head: "()",
        record: "super::season1::CDmLvPawnAdjParamS1",
    },
    ExtraVariant {
        class: "rEventParam",
        version: 9,
        head: "super::season1::EventParamHeadS1",
        record: "super::season1::CEventParamS1",
    },
    ExtraVariant {
        class: "rHumanEnemyParam",
        version: 9,
        head: "()",
        record: "super::season1::CHumanEnemyParamS1",
    },
    ExtraVariant {
        class: "rJobBaseParam",
        version: 262,
        head: "()",
        record: "super::season1::NJobParamCJobInfoS1",
    },
    ExtraVariant {
        class: "rJumpParamTbl",
        version: 1,
        head: "()",
        record: "super::season1::CJumpParamTblS1",
    },
    ExtraVariant {
        class: "rKeyCustomParam",
        version: 11,
        head: "()",
        record: "super::season1::CKeyCustomParamS1",
    },
    ExtraVariant {
        class: "rOcdPriorityParam",
        version: 18,
        head: "()",
        record: "super::season1::COcdPriorityParamS1",
    },
    ExtraVariant {
        class: "rParentRegionStatusParam",
        version: 50,
        head: "()",
        record: "super::season1::CParentRegionStatusParamS1",
    },
    ExtraVariant {
        class: "rPawnAIAction",
        version: 52,
        head: "PawnAIActionHead",
        record: "super::season1::CPawnAIActionS1",
    },
    ExtraVariant {
        class: "rPriorityThink",
        version: 40,
        head: "PriorityThinkHead",
        record: "super::season1::CPrioThkCodeS1",
    },
    ExtraVariant {
        class: "rRegionBreakInfo",
        version: 1,
        head: "()",
        record: "super::season1::CRegionBreakInfoS1",
    },
    ExtraVariant {
        class: "rSoundAreaInfo",
        version: 11,
        head: "",
        record: "super::season1::SoundAreaInfoV11",
    },
    ExtraVariant {
        class: "rWarpLocation",
        version: 304,
        head: "()",
        record: "super::season1::CWarpLocationS1",
    },
];

/// Whether `class`'s season 2 version word applies to season 1 as well.
pub(crate) fn same_layout(class: &str) -> bool {
    SAME_LAYOUT.binary_search(&class).is_ok()
}

/// The season 1 version word for `class` when its wire layout matches season 2.
pub(crate) fn version_only(class: &str) -> Option<u32> {
    VERSION_ONLY
        .binary_search_by_key(&class, |(name, _)| *name)
        .ok()
        .map(|at| VERSION_ONLY[at].1)
}

/// The season 1 distinct-layout variant descriptor for `class`.
pub(crate) fn extra_variant(class: &str) -> Option<&'static ExtraVariant> {
    EXTRA_VARIANTS
        .binary_search_by_key(&class, |entry| entry.class)
        .ok()
        .map(|at| &EXTRA_VARIANTS[at])
}
