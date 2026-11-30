//! The table classes [`super`] reads: those that keep the default `loadCore` and whose
//! `loadData` reads only fixed-width values and strings. Each entry is its class's
//! `getExt()`, `getDataVersion()` and `loadData` from the reconstruction's
//! `recompilation/src/DD_ONLINE/prog/<class>.cpp`, with each field's type and DWARF member
//! offset from the record class's declaration in `<class>.h` (ddon-data-s2, 2026-11-30).

use super::Kind::{Bool, F32, S16, S32, String, U8, U16, U32, U64, Vector3};
use super::{Field, Kind, Tbl2Class};

const fn f(name: &'static str, kind: Kind, member_offset: usize) -> Field {
    Field {
        name,
        kind,
        member_offset,
    }
}

const fn class(
    class: &'static str,
    element: &'static str,
    extension: &'static str,
    version: u32,
    fields: &'static [Field],
) -> Tbl2Class {
    Tbl2Class {
        class,
        element,
        extension,
        version,
        fields,
    }
}

/// The classes, by name.
pub static CLASSES: &[Tbl2Class] = &[
    // `rAchievement::loadData`; cAchievementData in rAchievement.h.
    class(
        "rAchievement",
        "cAchievementData",
        "acv",
        2,
        &[
            f("mID", U32, 0x8),
            f("mTargetNum", U32, 0xc),
            f("mMessageIndex", U32, 0x10),
            f("mCategory", U8, 0x14),
            f("mTrophy", U8, 0x15),
        ],
    ),
    // `rAdjustParam::loadData`; cAdjustParam in rAdjustParam.h.
    class(
        "rAdjustParam",
        "cAdjustParam",
        "ajp",
        256,
        &[f("mParam", F32, 0x8)],
    ),
    // `rBitTable::loadData`; cBitTable in rBitTable.h.
    class(
        "rBitTable",
        "cBitTable",
        "btb",
        2,
        &[f("mBitData", U64, 0x8), f("mCommandType", U32, 0x10)],
    ),
    // `rCatchInfoParam::loadData`; cCatchInfoParam in rCatchInfoParam.h.
    class(
        "rCatchInfoParam",
        "cCatchInfoParam",
        "cip",
        18,
        &[
            f("mCatchType", U32, 0x8),
            f("mCatchActionTblNo", U32, 0xc),
            f("mIsConst", Bool, 0x10),
            f("mRevAdjust", Bool, 0x11),
            f("mConstScaleOff", Bool, 0x12),
            f("mConstJointNo", U32, 0x18),
            f("mLoopTimer", F32, 0x1c),
            f("mLeverGachaPoint", S32, 0x20),
            f("mIsCheckSlaveDist", Bool, 0x13),
            f("mCheckSlaveDist", F32, 0x14),
        ],
    ),
    // `rCaughtInfoParam::loadData`; cCaughtInfoParam in rCaughtInfoParam.h.
    class(
        "rCaughtInfoParam",
        "cCaughtInfoParam",
        "caip",
        15,
        &[
            f("mCatchType", U32, 0x8),
            f("mCaughtActionTblNo", U32, 0xc),
            f("mConstOffsetPos", Vector3, 0x10),
            f("mConstOffsetAngle", Vector3, 0x20),
        ],
    ),
    // `rCharacterEditMuscle::loadData`; cCharacterEditMuscle in rCharacterEditMuscle.h.
    class(
        "rCharacterEditMuscle",
        "cCharacterEditMuscle",
        "edt_muscle",
        256,
        &[
            f("mFatP", Vector3, 0x10),
            f("mFatM", Vector3, 0x20),
            f("mMuscle", Vector3, 0x30),
        ],
    ),
    // `rCraftCapPass::loadData`; cCraftCapPassData in rCraftCapPass.h.
    class(
        "rCraftCapPass",
        "cCraftCapPassData",
        "ccp",
        2,
        &[
            f("mRecipeId", U32, 0x8),
            f("mStartLv", U16, 0xc),
            f("mLvCap", U16, 0xe),
            f("mVer", U16, 0x10),
            f("mRound", U8, 0x12),
            f("mType", U8, 0x13),
        ],
    ),
    // `rCraftElementExp::loadData`; cCraftElementExpData in rCraftElementExp.h.
    class(
        "rCraftElementExp",
        "cCraftElementExpData",
        "cee",
        1,
        &[f("mExp", U64, 0x8), f("mPrice", U32, 0x10)],
    ),
    // `rCraftQuality::loadData`; cCraftQualityData in rCraftQuality.h.
    class(
        "rCraftQuality",
        "cCraftQualityData",
        "cqr",
        1,
        &[
            f("mItemNo", U32, 0x8),
            f("mBonus", U32, 0xc),
            f("mRankLimit", U16, 0x10),
            f("mLv", U8, 0x12),
        ],
    ),
    // `rCraftSkillCost::loadData`; cCraftSkillCostData in rCraftSkillCost.h.
    class(
        "rCraftSkillCost",
        "cCraftSkillCostData",
        "ckc",
        2,
        &[
            f("mTotal", U32, 0x8),
            f("mCostRate1", F32, 0xc),
            f("mCostRate2", F32, 0x10),
            f("mCostRate3", F32, 0x14),
            f("mCostRate4", F32, 0x18),
        ],
    ),
    // `rCraftSkillSpd::loadData`; cCraftSkillSpdData in rCraftSkillSpd.h.
    class(
        "rCraftSkillSpd",
        "cCraftSkillSpdData",
        "cks",
        3,
        &[f("mSpdRate1", U32, 0x8), f("mSpdRate2", U32, 0xc)],
    ),
    // `rCraftUpGradeExp::loadData`; cCraftUpGradeExpData in rCraftUpGradeExp.h.
    class(
        "rCraftUpGradeExp",
        "cCraftUpGradeExpData",
        "cuex",
        1,
        &[f("mExpMax", U64, 0x8)],
    ),
    // `rDmVecWeightParam::loadData`; cDmVecWeightParam in rDmVecWeightParam.h.
    class(
        "rDmVecWeightParam",
        "cDmVecWeightParam",
        "dvw",
        1,
        &[
            f("mWeight", F32, 0x8),
            f("mWeightAdjSpeedXZ", F32, 0xc),
            f("mWeightAdjSpeedY", F32, 0x10),
            f("mWeightAdjAccXZ", F32, 0x14),
            f("mWeightAdjAccY", F32, 0x18),
        ],
    ),
    // `rEmDamageDirInfo::loadData`; cEmDamageDirInfo in rEmDamageDirInfo.h.
    class(
        "rEmDamageDirInfo",
        "cEmDamageDirInfo",
        "edv",
        2,
        &[
            f("mEmCategory", U32, 0x8),
            f("mDmReactionType", U32, 0xc),
            f("mDirJudgeType", U32, 0x10),
            f("mIsAdjustDir", Bool, 0x14),
            f("mIsWeightSpeedXZ", Bool, 0x15),
            f("mIsWeightSpeedY", Bool, 0x16),
            f("mIsWeightAccXZ", Bool, 0x17),
            f("mIsWeightAccY", Bool, 0x18),
        ],
    ),
    // `rEmScaleTable::loadData`; cEmScaleTable in rEmScaleTable.h.
    class(
        "rEmScaleTable",
        "cEmScaleTable",
        "esl",
        257,
        &[
            f("mBoneNo", U32, 0x8),
            f("mFrame", F32, 0xc),
            f("mScale", Vector3, 0x10),
        ],
    ),
    // `rEmSoundTable::loadData`; cEmSoundTable in rEmSoundTable.h.
    class(
        "rEmSoundTable",
        "cEmSoundTable",
        "esn",
        261,
        &[
            f("mIdx", U32, 0x8),
            f("mSoundResNo", U32, 0x10),
            f("mSoundNo", U32, 0x14),
            f("mAttachFlag", Bool, 0x18),
            f("mRequestType", U32, 0x1c),
            f("mBoneNo", S32, 0x20),
            f("mOffsetPos", Vector3, 0x30),
            f("mDieIsNoCall", Bool, 0xc),
        ],
    ),
    // `rEmWorkRateTable::loadData`; cEmWorkRateTable in rEmWorkRateTable.h.
    class(
        "rEmWorkRateTable",
        "cEmWorkRateTable",
        "ewk",
        258,
        &[f("mWorkRate", F32, 0x8), f("mWorkRateStatus", U32, 0xc)],
    ),
    // `rEnemyLocalShelTable::loadData`; cEnemyLocalShelTable in rEnemyLocalShelTable.h.
    class(
        "rEnemyLocalShelTable",
        "cEnemyLocalShelTable",
        "esh",
        260,
        &[
            f("mIdx", U32, 0x8),
            f("mShellNo", U32, 0xc),
            f("mDieIsNoCall", Bool, 0x14),
            f("mSyncFlagMax32", U32, 0x10),
        ],
    ),
    // `rEnemyMaterialTable::loadData`; cEnemyMaterialTable in rEnemyMaterialTable.h.
    class(
        "rEnemyMaterialTable",
        "cEnemyMaterialTable",
        "ema",
        260,
        &[
            f("mIdx", U32, 0x8),
            f("mMaterialType", U32, 0xc),
            f("mMaterialNo", S32, 0x10),
            f("mMaterialWeakPointNo", U32, 0x14),
            f("mMaterialAnimationType", U32, 0x18),
            f("mDieIsNoCall", Bool, 0x1c),
        ],
    ),
    // `rEvaluationTable::loadData`; cEvaluationTable in rEvaluationTable.h.
    class(
        "rEvaluationTable",
        "cEvaluationTable",
        "evl",
        4,
        &[
            f("mEvalutionCategory", U32, 0x8),
            f("mEvalutionCategoryMax", U32, 0xc),
            f("mEvalutionCategoryDecPer", F32, 0x10),
            f("mEvalutionCategoryHosei", F32, 0x14),
            f("mEvalutionCategoryEizokuHosei", F32, 0x18),
        ],
    ),
    // `rFacialEditJointPreset::loadData`; cFacialEditJointPreset in rFacialEditJointPreset.h.
    class(
        "rFacialEditJointPreset",
        "cFacialEditJointPreset",
        "fedt_jntpreset",
        256,
        &[
            f("mJntNo", S32, 0x8),
            f("mTrans", Vector3, 0x10),
            f("mRot", Vector3, 0x20),
            f("mScale", Vector3, 0x30),
        ],
    ),
    // `rJointInfo::loadData`; cJointInfo in rJointInfo.h.
    class(
        "rJointInfo",
        "cJointInfo",
        "jnt_info",
        259,
        &[
            f("mJntNo", U16, 0x8),
            f("mAttr", U16, 0xa),
            f("mRadius", F32, 0xc),
            f("mOfsPos", Vector3, 0x10),
            f("mJointInfoID", U16, 0x20),
        ],
    ),
    // `rKeyCustomParam::loadData`; cKeyCustomParam in rKeyCustomParam.h.
    class(
        "rKeyCustomParam",
        "cKeyCustomParam",
        "kcp",
        21,
        &[
            f("mKbc", U16, 0x8),
            f("mOverlapGroup", U16, 0xa),
            f("mGmdId", U32, 0xc),
            f("mKbmFlags", U16, 0x10),
            f("mKey", U16, 0x12),
            f("mBtn", U16, 0x14),
            f("mPadFlags", U16, 0x16),
            f("mPad", U32, 0x1c),
            f("mPadFlags2", U16, 0x18),
            f("mPad2", U32, 0x20),
        ],
    ),
    // `rLargeCameraParam::loadData`; cLargeCameraParam in rLargeCameraParam.h.
    class(
        "rLargeCameraParam",
        "cLargeCameraParam",
        "lcp",
        3,
        &[
            f("mEmId", U32, 0x8),
            f("mRange1", F32, 0xc),
            f("mRange2", F32, 0x10),
            f("mCamera", U32, 0x14),
            f("mGroup", Bool, 0x18),
        ],
    ),
    // `rLayoutPreset::loadData`; cLayoutPreset in rLayoutPreset.h.
    class(
        "rLayoutPreset",
        "cLayoutPreset",
        "lop",
        5,
        &[
            f("mKeyword", String, 0x8),
            f("mCtrlType", U32, 0x10),
            f("mID", U32, 0x14),
        ],
    ),
    // `rNpcConstItem::loadData`; cNpcConstItem in rNpcConstItem.h.
    class(
        "rNpcConstItem",
        "cNpcConstItem",
        "nci",
        2,
        &[f("mMTag", U32, 0x8), f("mOffset", U32, 0xc)],
    ),
    // `rNpcCustomSkill::loadData`; cNpcCustomSkill in rNpcCustomSkill.h.
    class(
        "rNpcCustomSkill",
        "cNpcCustomSkill",
        "ncs",
        5,
        &[
            f("mThinkId", U32, 0x8),
            f("mCustomSkill1", U16, 0xc),
            f("mCustomSkill2", U16, 0xe),
            f("mCustomSkill3", U16, 0x10),
            f("mCustomSkill4", U16, 0x12),
            f("mCustomSkillLv1", U16, 0x14),
            f("mCustomSkillLv2", U16, 0x16),
            f("mCustomSkillLv3", U16, 0x18),
            f("mCustomSkillLv4", U16, 0x1a),
            f("mNormalSkillBit", U16, 0x1c),
        ],
    ),
    // `rOcdIrAdj::loadData`; cOcdIrAdj in rOcdIrAdj.h.
    class(
        "rOcdIrAdj",
        "cOcdIrAdj",
        "ir_adj",
        1,
        &[f("mLv", U32, 0x8), f("mOcdRank", F32, 0xc)],
    ),
    // `rPartnerReactParam::loadData`; cPartnerReactParam in rPartnerReactParam.h.
    class(
        "rPartnerReactParam",
        "cPartnerReactParam",
        "ppr",
        4,
        &[
            f("mIsNmlAct", Bool, 0x8),
            f("mActNo", U32, 0xc),
            f("mNpcMotNo", S16, 0x10),
            f("mNpcMotNo2", S16, 0x12),
            f("mNpcMotNo3", S16, 0x14),
            f("mNpcMotNo4", S16, 0x16),
        ],
    ),
    // `rPlayerExpTable::loadData`; cPlayerExpTable in rPlayerExpTable.h.
    class(
        "rPlayerExpTable",
        "cPlayerExpTable",
        "exp",
        2,
        &[f("mNeedExp", U32, 0x8), f("mGainJobPoint", U32, 0xc)],
    ),
    // `rPrologueHmStatus::loadData`; cPrologueHmStatus in rPrologueHmStatus.h.
    class(
        "rPrologueHmStatus",
        "cPrologueHmStatus",
        "phs",
        0,
        &[
            f("mJob", U8, 0x8),
            f("mLv", U8, 0x9),
            f("mAtk", U16, 0xa),
            f("mDef", U16, 0xc),
            f("mMAtk", U16, 0xe),
            f("mMDef", U16, 0x10),
            f("mCustomId1", U8, 0x12),
            f("mCustomId1Lv", U8, 0x16),
            f("mCustomId2", U8, 0x13),
            f("mCustomId2Lv", U8, 0x17),
            f("mCustomId3", U8, 0x14),
            f("mCustomId3Lv", U8, 0x18),
            f("mCustomId4", U8, 0x15),
            f("mCustomId4Lv", U8, 0x19),
            f("mNormalId1", U8, 0x1a),
            f("mNormalId2", U8, 0x1b),
            f("mNormalId3", U8, 0x1c),
        ],
    ),
    // `rRoomWearParam::loadData`; cRoomWearParam in rRoomWearParam.h.
    class(
        "rRoomWearParam",
        "cRoomWearParam",
        "rwr",
        1,
        &[
            f("mItem", U32, 0x8),
            f("mType", U32, 0xc),
            f("mAH_M", U16, 0x10),
            f("mAB_M", U16, 0x12),
            f("mWB_M", U16, 0x14),
            f("mAA_M", U16, 0x16),
            f("mAL_M", U16, 0x18),
            f("mWL_M", U16, 0x1a),
            f("mAC_M", U16, 0x1c),
            f("mAH_W", U16, 0x1e),
            f("mAB_W", U16, 0x20),
            f("mWB_W", U16, 0x22),
            f("mAA_W", U16, 0x24),
            f("mAL_W", U16, 0x26),
            f("mWL_W", U16, 0x28),
            f("mAC_W", U16, 0x2a),
        ],
    ),
    // `rShotReqInfo::loadData`; cShotReqInfo in rShotReqInfo.h.
    class(
        "rShotReqInfo",
        "cShotReqInfo",
        "sri",
        9,
        &[
            f("mShotGroup", U32, 0x8),
            f("mShotIndex", U32, 0xc),
            f("mSetTarget", U32, 0x10),
            f("mJointNo", U32, 0x14),
            f("mIsConst", Bool, 0x18),
            f("mOffsetPos", Vector3, 0x20),
            f("mOffsetDir", Vector3, 0x30),
            f("mIsLockOnTarget", Bool, 0x40),
        ],
    ),
    // `rSndPitchLimit::loadData`; cSndPitchLimitData in rSndPitchLimit.h.
    class(
        "rSndPitchLimit",
        "cSndPitchLimitData",
        "spl",
        1,
        &[
            f("mVoiceType", U32, 0x8),
            f("mSex", U32, 0xc),
            f("mLimitUpper", S32, 0x10),
            f("mLimitDowner", S32, 0x14),
        ],
    ),
    // `rStartPosArea::loadData`; cStartPosArea in rStartPosArea.h.
    class(
        "rStartPosArea",
        "cStartPosArea",
        "sta",
        0,
        &[f("mStartPosNo", U16, 0x8), f("mAreaId", U16, 0xa)],
    ),
    // `rStatusGainTable::loadData`; cStatusGain in rStatusGainTable.h.
    class(
        "rStatusGainTable",
        "cStatusGain",
        "sg_tbl",
        257,
        &[f("mRequiedDogma", U32, 0x8), f("mUpStatusValue", U32, 0xc)],
    ),
    // `rTargetCursorOffset::loadData`; cTargetCursorOffset in rTargetCursorOffset.h.
    class(
        "rTargetCursorOffset",
        "cTargetCursorOffset",
        "tco",
        272,
        &[
            f("mId", U32, 0x8),
            f("mJointNo", S32, 0xc),
            f("mOffsetFromJoint", Vector3, 0x10),
        ],
    ),
    // `rWarpLocation::loadData`; cWarpLocation in rWarpLocation.h.
    class(
        "rWarpLocation",
        "cWarpLocation",
        "wal",
        352,
        &[
            f("mId", U32, 0x8),
            f("mSortNo", U32, 0xc),
            f("mAreaId", U32, 0x10),
            f("mSpotId", U32, 0x14),
            f("mStageNo", S32, 0x18),
            f("mPosNo", U32, 0x1c),
            f("mMapPosX", U16, 0x20),
            f("mMapPosY", U16, 0x22),
            f("mIconType", U8, 0x24),
        ],
    ),
];
