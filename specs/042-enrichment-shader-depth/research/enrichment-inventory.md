# Enrichment Inventory: `ddon-extractor` vs `ddon-client-explorer`

Measured on 2026-12-13 comparing `D:\ddon-extractor` (`lib-api`, `lib-common`, `lib-season2`) against `D:\ddon-client-explorer\crates\ddon-client\src\enrich*`.

## Quantitative Summary

| Metric | `ddon-extractor` (S2) | `ddon-client-explorer` | Gap |
| --- | --- | --- | --- |
| Non-API entity classes w/ metadata | **170** classes / **308** `@MetaInformation` fields | **103** classes / **304** rules | **~67** classes / missing fields |
| Metadata breakdown | 145 `Translation`, 98 enum names, 20 bitflags/lists, 45 derived | 76 lookup classes, 39 enum classes | Cross-field, derived, and remaining enum/GMD rules |
| `GUIMessageLookupTable` (S2) | **26** entries (+ 2 S3-only `EVIDENCE_*`) | **23** constants in `paths.rs` | **3** S2 GMD tables missing |
| `ResourceLookupTable` (S2) | **5** S2 tables (`npc.nll`, `stage_list.slt`, `itemlist.ipa`, `enemy_group.emg`, `area_stage_list.ars`) | **5** S2 tables + `field_area_list.fal` | Table lookups exist; helper modes partial |

## Missing Season 2 GMD Tables (`crates/ddon-client/src/enrich/paths.rs`)

1. `CLAN_FURNITURE_LAYOUT_NAME` -> `clankyoten/ui/00_message/common/clan_furniture_layout_name.gmd`
2. `PARAMETER` -> `ui/menu_cmn/ui/00_message/ui/parameter.gmd`
3. `EVENT_NAME` -> `EventViewRoom/ui/00_message/event/event_name.gmd`

*(Season 3-only tables `EVIDENCE_INFO` and `EVIDENCE_NAME` under `ui/menu_evidence_list/` are out of Season 2 scope.)*

## Missing Lookup Mechanisms (`crates/ddon-client/src/enrich.rs`)

1. **`getStageNameByStageId(stageId)`**: resolves a `stage_list.slt` StageId (distinct from `StageNo`) via `stage_list.slt` + `STAGE_NAMES`.
2. **`getMsgGroupTranslation(msgSetFilePath, msgGroupSerial)`**: resolves a message-group serial across a `MsgGroup` in `rMsgSet`.
3. **`getMsgGroupMessageTranslation(msgSetFilePath, msgSerial)`**: resolves an individual `MsgData` message by `msgSerial`.
4. **Cross-field `getSkillName(jobId, skillNo)`**: resolves a skill using the enclosing record's `jobId` + `skillNo` (`normal_skill_name_%02d.gmd` / `custom_skill_name_%02d.gmd`) when referenced outside per-job skill tables.
5. **`getParameterName(paramId)`**: resolves parameter IDs via `ui/menu_cmn/ui/00_message/ui/parameter.gmd`.
6. **`getMessageTranslationKey(gmdFilePath, msgGmdIdx)`**: resolves GMD message keys alongside text where callers expose key strings.

## Missing Season 2 Classes (Zero Enrich Rules Today)

- **Game/AI/Combat/Items:** `rAbilityList`, `rAIPawnAutoMotionTbl`, `rAIPawnAutoWordTbl`, `rAIPawnEmParam`, `rAIPawnOrderParam` / `rAIPawnOrderTbl`, `rAISensor`, `rAreaMasterRankData`, `rMagicChantParam`, `rMagicCommandWord`, `rWeaponOffset`, clan furniture layouts (`clankyoten` furniture tables).
- **Navigation / Companion:** `rNavigationMesh` (`NavigationMeshType` on header), `rPartnerPawnTalk` (`PartnerPawnTalkType`).
- **Derived Index / Level / Structural Metadata:** `rPlayerExpTable` (`Level`), `rCraftElementExp` (`Level`), `rCraftUpGradeExp` (`Level`), `rItemList` (`ItemIndex`), `rEmBaseInfoSv` (`EnemyNo`), `rStageList` (`StageId`), `rGUI` / `rTexture` (`PitchOrLinearSize`), `rArchive` (`PathCRC`, `TypeName`, `QualityName`).

## Partially Covered Classes (Missing Specific Fields)

- **`rAIFSM` (only 5 of 21 `FSM*` node parameter types covered):** missing 16 node parameter classes from `ddon-extractor`:
  - `FSMBaseParamCallMessage` (`MsgTypeName`, `QuestName`), `FSMBaseParamCallNpcMessage` (`QuestName`; absent from `02030004` `.fsm` files), `FSMOrderParamCallAnnounce` (`TypeName`, `QuestName`), `FSMOrderParamCallEvent` (`StageName`), `FSMOrderParamCallEventNpcId` (`NpcName`), `FSMOrderParamCheckLayoutFlag` (`QuestName`; Season 3-only, absent from `02030004`), `FSMOrderParamSetDispUnit` (`0x44cb6e91`, `QuestName`), `FSMOrderParamSetEnemySetEmInfo` (`EnemyName`), `FSMOrderParamSetLocationName` (`0x52393dfc`, `StageName`), `FSMOrderParamSetOpenDoor` (`QuestName`), `FSMUnitParamSetAction` (`ActionTypeName`), `FSMUnitParamSetChangeThink` (`ThinkType`), `FSMUnitParamSetEffect` (`ActType`), `FSMUnitParamSetNeck` (`TargetTypeName`), `FSMUnitParamSetWaypoint` (`TypeName`), and `FSMOrderParamSetLayout` remaining enum/flag fields.
- **`rAIPawnSkillParamTbl`:** `InputInfoType`, `aiPawnSkillParamFlagType` (currently only `skill_ocd`).
- **`rNpcLedgerList`:** `SexType`, `VoiceTypeName`, `UnitTypeName`, `FunctionIdType`, `NpcFunctionType`.
- **`rItemList`:** `SubCategoryName`, `ItemCategoryName`, `EquipParam.FormType`.
- **`rOmParam`:** `UnitTypeName`, `OmSetTypeName`, `BlinkTypeName`.
- **`rEventParam`:** `OmList.LotTypeName`.
- **`rLayout` / `rQuestList`:** `LayoutSetInfo.TypeName`, `LocationData.LocationType`, `SetInfoCoord` / `QuestSetInfoCoord` / `QuestSet` (`UnitIDType`, `OmIDType`), `SetInfoOmCtrl.ControlsKeyDoorMechanism`.
- **`rFieldMapData`:** `FieldMapDataType`.
- **`rStageMap` / `rStageInfo`:** `StageFlagType`.
- **`rStageList`:** `StageInfoType` (`TypeName`), `StageId`.
- **`rRoomWearParam`:** `RoomWearType`.
- **`rPawnQuestTalk`:** `AIPawnPersonalityType`.
- **`rShrinkBlowValue`:** `ObjCollisionBlowShrinkLevel`.
- **`rWeaponResTable`:** `WeaponSexType`.
- **`rScheduler`:** `SchedulerTrack.ResourceName`.
- **`rReplaceWardGmdList`:** `PathCRC`, `Type`, `TypeName`.
