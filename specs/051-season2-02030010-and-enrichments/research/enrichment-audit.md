# Season 2 Enrichment Audit (`02030004` / `02030010`)

## 1. Census Summary

Baseline census across all `297` `r*` resource JSON schemas in `crates/ddon-cli/schemas/` compared against the active rules in `crates/ddon-client/src/enrich/`:

| Metric | Before Wave 3 | After Wave 3 | Delta |
| --- | ---: | ---: | ---: |
| Total `r*` resource schemas | `297` | `297` | `0` |
| Enriched `r*` classes | `123` | `139` | `+16` |
| Unenriched `r*` classes | `174` | `158` | `-16` |
| Existing enriched classes deepened | — | `5` | `+5` |

> All enricher rules live in the pure domain crate `crates/ddon-client/src/enrich/` and are consumed by `ddon-export` and `ddon-cli`. Because `02030004` and `02030010` share identical resource layouts and schemas (`research/02030010-audit.md`), every rule applies equally to both Season 2 PC builds.

## 2. Tier 1 — Implemented in Wave 3 (`16` Newly Enriched + `5` Deepened)

### 2.1 Newly Enriched Classes (`16`)

| Class | Ext | Record / Field | Lookup / Derivation | Defining Evidence |
| --- | --- | --- | --- | --- |
| `rObjCollision` | `.col` | `CAttackParam.element_type2` | `Enum("nDDOGame::ELEMENT_TYPE")` | `uDDOModel::makeOcdAttackInfo` |
| `rObjCollision` | `.col` | `CAttackParam.bad_ocd_uid_1..5` | `Enum("nObjCondition::OCD_BAD_TYPE")` (skip `0`) | `nOcdMsg.h`, `rAttackParam.h` |
| `rParentRegionStatusParam` | `.prs` | `CParentRegionStatusParam.region_category` | `Enum("nRegionStatus::P_REGION_CATEGORY")` | `cParentRegionStatus::setParamFromRes` |
| `rParentRegionStatusParam` | `.prs` | `CParentRegionStatusParam.regenerate_proprirty` | `Enum("nRegionStatus::REGION_REGENERATE_PRIORITY")` | `cParentRegionStatus::setParamFromRes` |
| `rChildRegionStatusParamList` | `.rsl` | `CChildRegionStatusParamList.status_type` | `Enum("nRegionStatus::REGION_C_STATUS_TYPE")` | `cpRegionStatusCtrl::getStatusType` |
| `rChildRegionStatusParamList` | `.rsl` | `CChildRegionStatusParam.core_point_type` | `Enum("nRegionStatus::CORE_POINT_TYPE")` | `cChildRegionStatus::setParamFromRes` |
| `rErosionRegion` | `.reg_ersion` | `CErosionRegionRes.region_category` | `Enum("nRegionStatus::P_REGION_CATEGORY")` | `cErosionRegion::getRegionCategory` |
| `rErosionSuperInfoRes` | `.eroSuper_info` | `CErosionSuperInfoRes.region_category` | `Enum("nRegionStatus::P_REGION_CATEGORY")` | `cpErosionEnemy::callbackBreakErosionRegion` |
| `rErosionSuperInfoRes` | `.eroSuper_info` | `CErosionSuperInfoRes.corepoint_type` | `Enum("nRegionStatus::CORE_POINT_TYPE")` | `cErosionSuperInfoRes::mCorepointType` |
| `rEmWorkRateTable` | `.ewk` | `CEmWorkRateTable.work_rate_status` | `Enum("nStatusEnemy::WORKRATE_STATUS_TYPE")` | `cEmWorkRateCtrl::changeWorkRate` |
| `rEvaluationTable` | `.evl` | `CEvaluationTable.evalution_category` | `Enum("cEvaluationName::cEvaluationPoint::CATEGORY")` | `cEvaluation::getCategoryData` |
| `rPawnAIAction` | `.paa` | `CPawnAIAction.enable_job_flag` | `Flags("nHuman::JOB_ENUM", Position)` (skip `0`) | `rPawnAI.h` |
| `rPawnAIAction` | `.paa` | `CPawnAIAction.just_range_job` | `Kind(Job)` (skip `< 0` and `255`) | `rPawnAI.h` |
| `rPawnAIAction` | `.paa` | `CPawnActInterActElementChange.element_type` | `Enum("nDDOGame::ELEMENT_TYPE")` | `cPawnActInterface.h` |
| `rPawnAIAction` | `.paa` | `CPawnActInterActEnchant.element_type` | `Enum("nDDOGame::ELEMENT_TYPE")` | `cPawnActInterface.h` |
| `rPriorityThink` | `.ptk` | `target_party_flag` (7 `CPrioThkCmdAddParty*` records) | `Flags("PrioThkTargetPartyFlag", Mask)` (skip `0`) | `cPrioThkCmdAddParty` (`rPriorityThink.h`) |
| `rPriorityThink` | `.ptk` | `CPrioThkCmdAddPartyAction.do_act_no_job` | `Kind(Job)` (skip `< 0` and `255`) | `rPriorityThink.h` |
| `rZone` | `.zon` | `Area.concave_status` | `Enum("nZone::ShapeInfoArea::CONCAVE_STATUS")` | `nZone::ShapeInfoArea` (`nZone.h`) |
| `rZone` | `.zon` | `ZoneData.category_dti_id` | `Derived("dti_name")` via `dti::name_of` | `MtDTI` id |
| `rGUIMapSetting` | `.gmp` | `Area.concave_status` | `Enum("nZone::ShapeInfoArea::CONCAVE_STATUS")` | `nZone::ShapeInfoArea` (`nZone.h`) |
| `rMaterial` | `.mrl` | `MaterialInfo.dti`, `TextureInfo.dti` | `Derived("dti_name")` via `dti::name_of` | `MtDTI` id |
| `rGUI` | `.gui` | `GeneralResource`, `Instance`, `Object`, `TextureRef`, `Variable` `.dti_id` | `Derived("dti_name")` via `dti::name_of` | `MtDTI` id |
| `rSoundBank` | `.sbkr` | `Element.dti_id` | `Derived("dti_name")` via `dti::name_of` | `MtDTI` id |
| `rGrassWind` | `.grw` | `Wind.dti` | `Derived("dti_name")` via `dti::name_of` | `MtDTI` id |
| `rLanguageResIDConverter` | `.lrc` | `ResList.dti_id` | `Derived("dti_name")` via `dti::name_of` | `MtDTI` id |

### 2.2 Existing Enriched Classes Deepened (`5`)

| Class | New Fields Enriched | Lookup / Derivation |
| --- | --- | --- |
| `rAttackParam` | `CAttackParam.bad_ocd_uid_1..5` | `Enum("nObjCondition::OCD_BAD_TYPE")` (skip `0`) |
| `rGrass` | `TextureName.dti` | `Derived("dti_name")` via `dti::name_of` |
| `rSoundStreamRequest` | `StreamFormat.dti_id` | `Derived("dti_name")` via `dti::name_of` |
| `rLayoutGroupParamList` | `Area.concave_status` | `Enum("nZone::ShapeInfoArea::CONCAVE_STATUS")` |
| `rStageCustomPartsEx` | `Area.concave_status` | `Enum("nZone::ShapeInfoArea::CONCAVE_STATUS")` |

### 2.3 Missing `cResPath` Check

Automated scan across all `297` `r*` schemas found **`0` missing `cResPath` / `ResPathId` fields** outside the existing `rules.rs` resource table.

## 3. Tier 2 — Deferred (Requires Extra Enum Tables or IDA Consumer Proof)

| Class Family | Unresolved Fields | Blocker / Reason Deferred |
| --- | --- | --- |
| `rOcdPriorityParam`, `rOcdStatusParamRes`, `rOcdImmuneParamRes` | `ocd_uid` (75 values across good/bad/enchant/human/enemy ranges), `ocd_class` | Only `OCD_BAD_TYPE` (`4097+`) is currently declared in headers; good/enchant/human/enemy UID ranges (`sObjCondition::getOcdUID`) need full enum definitions. |
| `rSndPitchLimit` | `sex` (`0..=1`), `voice_type` (`1..=12`) | `sex` uses `0`/`1` rather than `NpcSexType` (`1`/`2`); consumer proof needed before mapping. |
| `rSoundEQ` | `EqData.category` (`0..=8`) | Values exceed/do not prove 1:1 equivalence with `rSoundRequest::SOUND_REQUEST_CATEGORY`. |
| `rGUIDogmaOrb` | `element_id`, `param_type`, `param_id` | Consumer code not recovered in headers; cannot assert lookup table without guessing. |
| `rCharParamEnemy` | `damage_bounis_flag`, `enemy_body_size_se`, `weapon_type_se` | Consumer lookup for SE indices not yet proved; `damage_bounis_flag` only declares bit `2` (`BONOUS_RAGE_SHRINK_BOUNUS_FLAG`). |
| `rEnemyLocalEst`, `rEnemyStatusChange`, `rAIPawnEmParam` | `status`, `change_status`, `em_status_no` | Exact status-code enum vs table index proof needed (e.g. `cpEnemyLocalEst::checkStatusPartsNo` checks `mStatus == 10`). |
| `rAttackParam` / `rObjCollision` | `attack_type2`, `bad_status_flag2`, `damage_flag`, `ability_attack_flag`, `catch_flag2`, `climb_attack_flag2`, `effect_flag2` | Bit positions are used inline in `cpOcdCtrl.cpp` / `cHitInfoAfter.cpp` / `cpHpDamageCtrl.cpp` without matching named header enums yet. |
| `rAcquirement-rAbilityAddData`, `rAcquirement-rNormalSkillData` | `sort_category`, `category`, `pre_skill_index` | Enum definitions not present in headers. |
| `rHumanEnemyCustomSkill`, `rHumanEnemyPreset`, `rNpcCustomSkill` | `custom_skill0..4`, `custom_skill_list_id`, `equip_list_id` | Skill lookup requires job context or external preset table mapping not carried inside the record. |
| `rKeyConfigTextTable`, `rKeyCustomParam`, `rTbl2ChatMacro`, `rTutorialDialogMessage` | `detail_msg_id`, `group_msg_id`, `gmd_id`, `help_msg_id`, `category_gmd_idx` | Message file path is not specified by the reader or file name. |
| `rSoundAreaInfo`, `rSoundBossBgm`, `rMsgSet` | `bgm_no`, `voice_req_no`, `msg_serial` | Require external sound-bank/message-set context; `rMsgSet` serial lookups are already exposed directly via `Enricher::msg_serial` / `msg_group`. |

## 4. Tier 3 — No Lookup Targets

The remaining unenriched `r*` schemas consist of pure geometry, meshes, skeletons, animations, textures/render targets, physics/IK curves, shaders, camera/light/fog parameters, and raw numeric tables with floats, vectors, indices, or opaque blobs that have no external string/enum/DTI lookup targets.
