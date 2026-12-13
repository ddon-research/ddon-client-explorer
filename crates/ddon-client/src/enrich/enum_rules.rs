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
    // `cMsgGroup::mGroupType`, `cSetInfoOmGather::mGatheringType` (a treasure box reads its
    // own as a gathering point does): named by ddon-extractor's tables, which no client dump
    // here names (ENRICH-PARITY-2's enums.tsv).
    enumerated("rMsgSet", "MsgGroup", "group_type", "MsgGroupType"),
    enumerated(
        "rLayout",
        "OmGather",
        "gathering_type",
        "SetInfoOmGatherType",
    ),
    enumerated(
        "rLayout",
        "OmTreasureBox",
        "gathering_type",
        "SetInfoOmGatherType",
    ),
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
    // `cScenario::getTaskType` returns `mTaskType` as `SCENARIO_TASK_ENUM` and `cScenario::init` switches on it.
    enumerated(
        "rScenario",
        "cScenarioParam",
        "mTaskType",
        "SCENARIO_TASK_ENUM",
    ),
    // `cScenario::getBootType` returns `mBootType` as `SCENARIO_BOOT_ENUM` and `cScenario::move` switches on it.
    enumerated(
        "rScenario",
        "cScenarioParam",
        "mBootType",
        "SCENARIO_BOOT_ENUM",
    ),
    // `cScenario::getPriority` returns `mPriority` as `SCENARIO_PRIO_ENUM`.
    enumerated(
        "rScenario",
        "cScenarioParam",
        "mPriority",
        "SCENARIO_PRIO_ENUM",
    ),
    // `rScheduler::load` and `uScheduler::updateTrack` switch on `TRACK::track_type` across `rScheduler::TRACK::TYPE`.
    enumerated(
        "rScheduler",
        "Track",
        "track_type",
        "rScheduler::TRACK::TYPE",
    ),
    // `uScheduler::updateTrack` converts `TRACK::prop_type` to `MtProperty::TYPE` for `MtPropertyList::find`.
    enumerated("rScheduler", "Track", "prop_type", "MtProperty::TYPE"),
    // `uScheduler::applyTrack` branches on `KEY::mode` across `rScheduler::KEY::MODE`.
    enumerated("rScheduler", "Key", "mode", "rScheduler::KEY::MODE"),
    // `rGUIMessage::load` reads `mLanguageId`, matching `nGUI::LANGUAGE` (`nGUI::Language::getLanguageShortName`, `sGUI::getLanguageId`).
    enumerated("rGUIMessage", "Package", "language_id", "nGUI::LANGUAGE"),
    // `rItemList::rItemParam::isWeapon`, `isArmor` and `isCostume` check `mCategory == CATEGORY_ARMS` and `rItemParamXml::mCategory` is `rItemList::ITEM_CATEGORY`.
    enumerated(
        "rItemList",
        "ItemParam",
        "category",
        "rItemList::ITEM_CATEGORY",
    ),
    // `rItemList::rItemParam::getWepCategory` returns `mWepCategory`, defaulting to `WEAPON_CATEGORY_NUM`, and `cPlayerLoadManager::loadRequest` passes it to `sGame::getWepCateResData`.
    enumerated(
        "rItemList",
        "WeaponParam",
        "wep_category",
        "nWeapon::WEAPON_CATEGORY",
    ),
    // `rItemList::rItemParam::getSex` returns `WeaponParam::mSex` and `uGUICraft::checkFilter` branches on `SEX_TYPE_BOTH`, `SEX_TYPE_MAN` and `SEX_TYPE_WOMAN`.
    enumerated("rItemList", "WeaponParam", "sex", "rItemList::SEX_TYPE"),
    // `rItemList::rItemParam::getSex` returns `ProtectorParam::mSex` and `uGUICraft::checkFilter` branches on `rItemList::SEX_TYPE`.
    enumerated("rItemList", "ProtectorParam", "sex", "rItemList::SEX_TYPE"),
    // `rItemList::rItemParam::getPhysicalType` maps `mPhysicalType` (`0..=2`: `PHYSICAL_TYPE_SWORD`, `PHYSICAL_TYPE_HIT`, `PHYSICAL_TYPE_ARROW`).
    enumerated(
        "rItemList",
        "WeaponParam",
        "physical_type",
        "rItemList::rItemParam::PHYSICAL_TYPE",
    ),
    // `rItemList::rItemParam::getElementType` returns `mElementType` and `cEquipData::calcStatus` maps `0..=5` (`ELEMENT_TYPE_NONE..ELEMENT_TYPE_DARK`) to `nDDOGame::ELEMENT_TYPE`.
    enumerated(
        "rItemList",
        "WeaponParam",
        "element_type",
        "rItemList::rItemParam::ELEMENT_TYPE",
    ),
    // `rItemList::rItemParam::getItemParam` takes `rItemList::rParam::PARAM_KIND` and compares `mKindType` against it.
    enumerated(
        "rItemList",
        "Param",
        "kind_type",
        "rItemList::rParam::PARAM_KIND",
    ),
    // `rItemList::rVsEnemyParam::getKindType` returns `rItemList::rVsEnemyParam::EM_PHYLOGENY_KIND` and `cEquipData::calcStatus` indexes `mStVsEm` by `mKindType`.
    enumerated(
        "rItemList",
        "VsEnemyParam",
        "kind_type",
        "rItemList::rVsEnemyParam::EM_PHYLOGENY_KIND",
    ),
    // `cEquipData::calcStatus` dispatches `EquipParamS8::mKindType` across the `S8`, `U8`, `S16` and `U16` ranges of `rItemList::KIND_TYPE`.
    enumerated(
        "rItemList",
        "EquipParamS8",
        "kind_type",
        "rItemList::KIND_TYPE",
    ),
    // `cSetInfoOmCtrl::applyParam` converts `cLinkParam::mKind` to `nLayout::U_KIND` for `nLayout::createUniqueID`.
    enumerated("rLayout", "LinkParam", "kind", "nLayout::U_KIND"),
    enumerated(
        "rQuestList",
        "cSetInfoOmCtrl::cLinkParam",
        "mKind",
        "nLayout::U_KIND",
    ),
    // `cSetInfoOmBowlOfLife::applyParam` converts `mKind` to `nLayout::U_KIND` for `nLayout::createUniqueID`.
    enumerated("rLayout", "OmBowlOfLife", "kind", "nLayout::U_KIND"),
    // `cSetInfoOmOldDoor::applyParam` converts `mKind[0..3]` to `nLayout::U_KIND` for `nLayout::createUniqueID`.
    enumerated("rLayout", "OmOldDoor", "kind_0", "nLayout::U_KIND"),
    enumerated("rLayout", "OmOldDoor", "kind_1", "nLayout::U_KIND"),
    enumerated("rLayout", "OmOldDoor", "kind_2", "nLayout::U_KIND"),
    // `cpStatusChange::updateChangeStatus` passes `mBitContrlCommand` via `setChangeStatusBit` to `cBitCtrl::doBitCommand`, which switches on `cEnemyStatusChange::BIT_COMMAND_TYPE`.
    enumerated(
        "rEnemyStatusChange",
        "CEnemyStatusChange",
        "bit_contrl_command",
        "cEnemyStatusChange::BIT_COMMAND_TYPE",
    ),
    // `cBitCtrl::doBitCommand` loads `cBitTable::mCommandType` and switches across `cEnemyStatusChange::BIT_COMMAND_TYPE`.
    enumerated(
        "rBitTable",
        "CBitTable",
        "command_type",
        "cEnemyStatusChange::BIT_COMMAND_TYPE",
    ),
    // `cpShlShotCtrl::selectShotInfo` tests `mShotFlag` bitmasks against `cShotReqInfo2::SHOT_REQ_TYPE`.
    flags(
        "rShotReqInfo2",
        "CShotReqInfo2",
        "data_elems_0_shot_flag",
        "cShotReqInfo2::SHOT_REQ_TYPE",
        Bits::Mask,
    ),
    flags(
        "rShotReqInfo2",
        "CShotReqInfo2",
        "data_elems_1_shot_flag",
        "cShotReqInfo2::SHOT_REQ_TYPE",
        Bits::Mask,
    ),
    flags(
        "rShotReqInfo2",
        "CShotReqInfo2",
        "data_elems_2_shot_flag",
        "cShotReqInfo2::SHOT_REQ_TYPE",
        Bits::Mask,
    ),
    // `cpShlShotCtrl::selectShotInfo` compares `mEnchantElementType` with `nDDOGame::ELEMENT_TYPE::ELEMENT_TYPE_INIT` and passes it to `sObjCondition::convertElementToOcd`.
    enumerated(
        "rShotReqInfo2",
        "CShotReqInfo2",
        "data_elems_0_enchant_element_type",
        "nDDOGame::ELEMENT_TYPE",
    ),
    enumerated(
        "rShotReqInfo2",
        "CShotReqInfo2",
        "data_elems_1_enchant_element_type",
        "nDDOGame::ELEMENT_TYPE",
    ),
    enumerated(
        "rShotReqInfo2",
        "CShotReqInfo2",
        "data_elems_2_enchant_element_type",
        "nDDOGame::ELEMENT_TYPE",
    ),
    // `cKeyCustom::cKeyCustom` masks `cKeyCustomParam::mKbmFlags` against `cKeyCustomParam::KBM_FLAG_BIT` and `mPadFlags`/`mPadFlags2` against `cKeyCustomParam::PAD_FLAG_BIT`.
    flags(
        "rKeyCustomParam",
        "CKeyCustomParam",
        "kbm_flags",
        "cKeyCustomParam::KBM_FLAG_BIT",
        Bits::Mask,
    ),
    flags(
        "rKeyCustomParam",
        "CKeyCustomParam",
        "pad_flags",
        "cKeyCustomParam::PAD_FLAG_BIT",
        Bits::Mask,
    ),
    flags(
        "rKeyCustomParam",
        "CKeyCustomParam",
        "pad_flags2",
        "cKeyCustomParam::PAD_FLAG_BIT",
        Bits::Mask,
    ),
    // `cRage::checkRageStatus` compares `cRage::mMindStatus` with `cRage::MIND_STATUS`.
    enumerated("rRageTable", "CRage", "mind_status", "cRage::MIND_STATUS"),
    // `cShopGoods::createProperty` exposes `mCategory`, `mSaleType` and `mReplenishType` as `cShopGoods`'s own enums.
    enumerated(
        "rShopGoods",
        "CShopGoods",
        "category",
        "cShopGoods::CATEGORY_TYPE",
    ),
    enumerated(
        "rShopGoods",
        "CShopGoods",
        "sale_type",
        "cShopGoods::SALE_TYPE",
    ),
    enumerated(
        "rShopGoods",
        "CShopGoods",
        "replenish_type",
        "cShopGoods::REPLENISH_TYPE",
    ),
    // `rTexture::load` reads `HEADER::type` (`nDraw::TEXTURE_TYPE`) and passes `HEADER::format` to `nDraw::Texture::getGPUFormatType`.
    enumerated("rTexture", "Header", "type", "nDraw::TEXTURE_TYPE"),
    enumerated("rTexture", "Header", "format", "nDraw::FORMAT_TYPE"),
    enumerated(
        "rRenderTargetTexture",
        "Header",
        "type",
        "nDraw::TEXTURE_TYPE",
    ),
    enumerated(
        "rRenderTargetTexture",
        "Header",
        "format",
        "nDraw::FORMAT_TYPE",
    ),
    // `rItemList::rItemParam::getUseJob` tests bit `jobType` (`nHuman::JOB_ENUM`) of `mIsUseJob`.
    flags(
        "rItemList",
        "ItemParam",
        "is_use_job",
        "nHuman::JOB_ENUM",
        Bits::Position,
    ),
    // `uGUIQuestReward::setupDialog` and `uGUIBazaarItemSearch::createSearchItemList` test bits of `rItemParam::mFlag` by `rItemList::rItemParam::FLAG_TYPE`.
    flags(
        "rItemList",
        "ItemParam",
        "flag",
        "rItemList::rItemParam::FLAG_TYPE",
        Bits::Position,
    ),
    // `cPawnActInterActLight::isEnableActInterTarget` passes `cAIPawnSkillParamNode::mSkillOcd` elements to `cpOcdCtrl::isOcdActive` as `nObjCondition::OCD_BAD_TYPE`.
    enumerated(
        "rAIPawnSkillParamTbl",
        "CAIPawnSkillParamNode",
        "skill_ocd",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    // `uGrass::setupVertices` and `uGrass::drawCommonSetup` dispatch on `rGrass::mGrassType` (`rGrass::GRASSTYPE`).
    enumerated("rGrass", "Field", "grass_type", "rGrass::GRASSTYPE"),
    // `rSoundOptData::loadData` reads `cSoundOptData::mCategory` and `rSoundRequest::setup` reads `Element::mCategory` (`rSoundRequest::SOUND_REQUEST_CATEGORY`).
    enumerated(
        "rSoundOptData",
        "CSoundOptData",
        "category",
        "rSoundRequest::SOUND_REQUEST_CATEGORY",
    ),
    enumerated(
        "rSoundRequest",
        "RequestElement",
        "category",
        "rSoundRequest::SOUND_REQUEST_CATEGORY",
    ),
    // `rSoundStreamRequest::load` reads `Element`'s `mReadType`, `mCategory` and `mCommand`.
    enumerated(
        "rSoundStreamRequest",
        "StreamElement",
        "read_type",
        "rSoundStreamRequest::SOUND_STREAM_READ_TYPE",
    ),
    enumerated(
        "rSoundStreamRequest",
        "StreamElement",
        "category",
        "rSoundStreamRequest::SOUND_STREAM_REQUEST_CATEGORY",
    ),
    enumerated(
        "rSoundStreamRequest",
        "StreamElement",
        "command",
        "rSoundStreamRequest::SOUND_STREAM_REQUEST_COMMAND",
    ),
    // `aStage::loadStageResource` tests `rStageInfo::mSceLoadFlag` bits against `rStageInfo::LOAD_FLAG`.
    flags(
        "rStageInfo",
        "Info",
        "sce_load_flag",
        "rStageInfo::LOAD_FLAG",
        Bits::Mask,
    ),
    // `sSceneExt::loadTxd_0` copies `rTexDetailEdit::DetailParam::mType` (`rTexDetailEdit::DETAIL_TYPE`).
    enumerated(
        "rTexDetailEdit",
        "rTexDetailEdit::DetailParam",
        "mType",
        "rTexDetailEdit::DETAIL_TYPE",
    ),
    // `cpPawnThink::reqActInterIDEmActNo` tests bits `0..=5` of `cAIPawnActNoSwitch::mTypeFlag` (`PW_ACT_SW_TYPE`).
    flags(
        "rAIPawnActNoSwitch",
        "CAIPawnActNoSwitch",
        "type_flag",
        "PW_ACT_SW_TYPE",
        Bits::Position,
    ),
    // `cScenario::isDetect` branches on `cScenarioParam::mCheckType` (`SCENARIO_CHECK_ENUM`).
    enumerated(
        "rScenario",
        "cScenarioParam",
        "mCheckType",
        "SCENARIO_CHECK_ENUM",
    ),
    // `cScenario::setup` copies `cScenarioParam::mStatus` into `cScenario::mStatus` (`SCENARIO_STATUS_FLAG`).
    flags(
        "rScenario",
        "cScenarioParam",
        "mStatus",
        "SCENARIO_STATUS_FLAG",
        Bits::Mask,
    ),
    // `sEffectExt::getEpvResourceFromWeaponCategory` and `sSoundExt` look up `rWepCateResTbl` by `nWeapon::WEAPON_CATEGORY`.
    enumerated(
        "rWepCateResTbl",
        "CWepCateResTbl",
        "category",
        "nWeapon::WEAPON_CATEGORY",
    ),
];
