//! Enum and bitflag enrichment rules, each cited by the client type or reader that interprets
//! the field as that enum.

use super::rules::{Bits, Lookup, Rule};

const fn enumerated(
    class: &'static str,
    record: &'static str,
    field: &'static str,
    name: &'static str,
) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Enum(name),
    }
}

const fn flags(
    class: &'static str,
    record: &'static str,
    field: &'static str,
    name: &'static str,
    bits: Bits,
) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Flags(name, bits),
    }
}

/// Enum and bitflag fields named by their declared enum or reader's conversion.
pub(super) const ENUM_RULES: &[Rule] = &[
    enumerated(
        "rLayoutGroupParamList",
        "GroupParam",
        "kill_area_type",
        "cGroupParam::KILL_AREA_TYPE",
    ),
    enumerated(
        "rGUIFont",
        "DynamicTextures",
        "texture_format",
        "nDraw::FORMAT_TYPE",
    ),
    enumerated(
        "rStaminaDecTbl",
        "StaminaDecList",
        "value_type",
        "nStamina::VALUE_TYPE",
    ),
    enumerated(
        "rStaminaDecTbl",
        "StaminaDecList",
        "c_type",
        "nStamina::CONTINUATION_TYPE",
    ),
    enumerated(
        "rStaminaDecTbl",
        "StaminaDecList",
        "execute_type",
        "nStamina::UPDATE_TYPE",
    ),
    // `cChildRegionStatus::setParamFromRes` converts the value to the enum of its own
    // `mCorePointType`.
    enumerated(
        "rChildRegionStatusParam",
        "CChildRegionStatusParam",
        "core_point_type",
        "nRegionStatus::CORE_POINT_TYPE",
    ),
    // `uDDOModel::makeOcdAttackInfo` converts the value to the enum
    // `cOcdDamageInfo::getOcdDataEnchantTarget` takes.
    enumerated(
        "rAttackParam",
        "CAttackParam",
        "element_type2",
        "nDDOGame::ELEMENT_TYPE",
    ),
    // `cpEnemyBloodStain::setBloodStainRes` copies the value into `cpEnemyBloodStain::mBloodStainType`.
    enumerated(
        "rEnemyBloodStain",
        "CEnemyBloodStain",
        "blood_stain_type",
        "nEnemy::ENEMY_BLOOD_STAIN_TYPE",
    ),
    // `uEnemy::decideDamageReaction` switches on the value across the `nEnemy::DM_DIR_JUDGE_TYPE` handlers.
    enumerated(
        "rEmDamageDirInfo",
        "CEmDamageDirInfo",
        "dir_judge_type",
        "nEnemy::DM_DIR_JUDGE_TYPE",
    ),
    // `sObjCollision::getEmDamageDirShrinkInfo` compares the value with its `nEnemy::EM_CLASS_TYPE` parameter.
    enumerated(
        "rEmDamageDirInfo",
        "CEmDamageDirInfo",
        "em_category",
        "nEnemy::EM_CLASS_TYPE",
    ),
    // `cpEmDmgTimer::setDownTimer` searches the table by its `nEnemy::DMG_TIMER_TYPE` parameter.
    enumerated(
        "rEmDmgTimerTbl",
        "CEmDmgTimerTbl",
        "type_",
        "nEnemy::DMG_TIMER_TYPE",
    ),
    // `sSetManager::getNamedMessage` stores the value and `sGUIExt::getNamedEnemyName` switches on it as `cNamedParam::NAMED_TYPE`.
    enumerated(
        "rNamedParam",
        "CNamedParam",
        "type_",
        "cNamedParam::NAMED_TYPE",
    ),
    // `sObjCollision::getShBlValue` compares the value with its `nObjCollision::SHRINK_BLOW_TYPE` parameter.
    enumerated(
        "rShrinkBlowValue",
        "CShrinkBlowValue",
        "damage_type",
        "nObjCollision::SHRINK_BLOW_TYPE",
    ),
    // `cpCatchCtrl::catchHitGroupPlayer` passes the value to `cpCatchCtrl::setClutched`, whose stored `mCatchType` is returned as `nCatch::CATCH_TYPE` by `uDDOModel::getCatchType`.
    enumerated(
        "rCatchInfoParam",
        "CCatchInfoParam",
        "catch_type",
        "nCatch::CATCH_TYPE",
    ),
    // `cpCatchCtrl::setCaught` compares the value with `mCaughtInfo.mCatchType`, written by `cpCatchCtrl::setClutched` from its `nCatch::CATCH_TYPE` parameter.
    enumerated(
        "rCaughtInfoParam",
        "CCaughtInfoParam",
        "catch_type",
        "nCatch::CATCH_TYPE",
    ),
    // `sEventManager::reqPlay`, `move_r0_cancel` and `loadResource` branch on `cEventParam::mType` as `cEventParam::EVENT_TYPE`.
    enumerated(
        "rEventParam",
        "CEventParam",
        "type_",
        "cEventParam::EVENT_TYPE",
    ),
    // `aStage::stopMoveUnitLight` branches on `cEventParam::mLightCtrl` as `cEventParam::LIGHT_CTRL_TYPE`.
    enumerated(
        "rEventParam",
        "CEventParam",
        "light_ctrl",
        "cEventParam::LIGHT_CTRL_TYPE",
    ),
    // `aStage::move_event`, `isPartyLoadFinish`, `sEventManager::loadResourceFSM` and `loadResource` test bits of `cEventParam::mFlag` against `cEventParam::EVENT_FLAG` masks.
    flags(
        "rEventParam",
        "CEventParam",
        "flag",
        "cEventParam::EVENT_FLAG",
        Bits::Mask,
    ),
    // `sOmManager::startCutscene` branches on `cEventParam::cOmList::mCtrlType` as `cEventParam::OM_CTRL_TYPE`.
    enumerated(
        "rEventParam",
        "CEventParamCOmList",
        "ctrl_type",
        "cEventParam::OM_CTRL_TYPE",
    ),
    // `rPawnQuestTalk::cTalkData::getMsgType` returns `mMsgType` as `rPawnQuestTalk::MSGTYPE` and `rPawnQuestTalk::getTalkData` compares against it.
    enumerated(
        "rPawnQuestTalk",
        "RPawnQuestTalkCTalkData",
        "msg_type",
        "rPawnQuestTalk::MSGTYPE",
    ),
    // `rPawnQuestTalk::getTalkData` writes `mResType` into its `rPawnQuestTalk::RESTYPE*` out-parameter.
    enumerated(
        "rPawnQuestTalk",
        "RPawnQuestTalkCTalkData",
        "res_type",
        "rPawnQuestTalk::RESTYPE",
    ),
    // `sEnemyManager::isCategoryActive` tests bit `category` of `mEmCategory` with `_bittest` for `nEnemy::ENEMY_CATEGORY`.
    flags(
        "rEmBaseInfoSv",
        "CEmBaseInfoSv",
        "em_category",
        "nEnemy::ENEMY_CATEGORY",
        Bits::Position,
    ),
    // `cQuestResourceManager::cQuestResource::getRewardName` and `getOrderMsg` compare `rQuestTextData::cTextData::mType` against `nQuest::QUEST_TEXT_TYPE` enumerators (`getGmdIdx`).
    enumerated(
        "rQuestTextData",
        "TextData",
        "kind",
        "nQuest::QUEST_TEXT_TYPE",
    ),
];
