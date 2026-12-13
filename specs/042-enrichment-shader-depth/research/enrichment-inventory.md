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

- **Game/AI/Combat/Items:** clan furniture layouts (`clankyoten` furniture tables; `CFurnitureLayout` already falls back to `CLAN_FURNITURE_LAYOUT_NAME`).
- **Implemented in Wave 2a (`B2932`):** `rAbilityList`, `rAIPawnAutoMotionTbl`, `rAIPawnAutoWordTbl`, `rAIPawnEmParam`, `rAIPawnOrder`, `rAISensor`, `rAreaMasterRankData`, `rMagicChantParam`, `rWeaponOffset`, `rNavigationMesh` (`NavigationMeshType`), `rPartnerPawnTalk` (`PartnerPawnTalkType`).
- **Implemented in Wave 2b (`B2933`):** `rPlayerExpTable` (`level`), `rCraftElementExp` (`level`), `rCraftUpGradeExp` (`level`), `rItemList` (`item_index`, `category2_name`, `sub_category_name`), `rEmBaseInfoSv` (`enemy_no`), `rStageList` (`stage_id`), `rOmParam` (`unit_type_name`), `rScheduler` (`resource_name`), `rNpcLedgerList` (`function_id_type`, `InstitutionOpenData.kind_name`), `rLayout` / `rQuestList` (`controls_key_door_mechanism`), `rTexture` (`pitch_or_linear_size`), `rReplaceWardGmdList` (`path_crc`, `type_`, `type_name`), `rArchiveListArray` (`path_crc`, `type_name`), `rMagicCommandWord` (`word_name` decoded from `[i32; 32]`).
- **Verified Inapplicable / Excluded:**
  - `rArchive` (`ResourceInfo.QualityName`): `.arc`/`.arcc`/`.arcs` are archive containers handled by `ddon-client::container`, not document resource classes exported by `export --enrich` (`rArchiveListArray` `.ala` has `ArchiveListNode` without a `quality` field, so only `path_crc` and `type_name` apply there).
  - `rItemList` `EquipParam.FormType`: `EquipParamS8::value` already serializes as `FormValue::{S8, U8, S16, U16}` variant keys in the document schema.

## Partially Covered Classes (Missing Specific Fields)

- **`rAIFSM`:** Wave 2a covered the 16 Season 2 `FSM*` node parameter classes (`FSMBaseParamCallMessage`, `FSMOrderParamCallAnnounce`, `FSMOrderParamCallEvent`, `FSMOrderParamCallEventNpcId`, `FSMOrderParamSetDispUnit`, `FSMOrderParamSetEnemySetEmInfo`, `FSMOrderParamSetLocationName`, `FSMOrderParamSetOpenDoor`, `FSMUnitParamSetAction`, `FSMUnitParamSetChangeThink`, `FSMUnitParamSetEffect`, `FSMUnitParamSetNeck`, `FSMUnitParamSetWaypoint`, `FSMOrderParamSetLayout`). `FSMBaseParamCallNpcMessage` and `FSMOrderParamCheckLayoutFlag` are absent from Season 2 `02030004` `.fsm` files.
- **Wave 2a/2b covered fields:** `rAIPawnSkillParamTbl` (`InputInfoType`, `AIPawnSkillParamFlagType`), `rNpcLedgerList` (`SexType`, `VoiceTypeName`, `UnitTypeName`, `FunctionIdType`, `NpcFunctionType`), `rItemList` (`ItemIndex`, `Category2Name`, `SubCategoryName`), `rOmParam` (`UnitTypeName`, `OmSetTypeName`, `BlinkTypeName`), `rEventParam` (`OmList.LotTypeName`), `rLayout` / `rQuestList` (`LocationData.LocationType`, `SetInfoCoord` / `QuestSet`, `SetInfoOmCtrl.ControlsKeyDoorMechanism`), `rFieldMapData` (`FieldMapDataType`), `rStageMap` / `rStageInfo` (`StageFlagType`), `rStageList` (`StageInfoType`, `StageId`), `rRoomWearParam` (`RoomWearType`), `rPawnQuestTalk` (`AIPawnPersonalityType`), `rShrinkBlowValue` (`ObjCollisionBlowShrinkLevel`), `rWeaponResTable` (`WeaponSexType`), `rScheduler` (`Track.resource_name`), `rReplaceWardGmdList` (`path_crc`, `type_`, `type_name`).
- **Remaining:** `rLayout` `LayoutSetInfo.TypeName`.
