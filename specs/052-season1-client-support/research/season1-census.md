# Season 1 (`01010004`) Resource Census & Compatibility Matrix

Unified census combining live `ddon-client-explorer verify --entries --client-build 01010004` results over `D:\DDON_01010004\nativePC`, `D:\ddon-data-s1` metadata (`01010004-extensions.txt`, `01010004-headers.csv`, `01010004-resources.csv`, `research/01020003/*.cpp`), shader/catalog/names probes, and the read-only IDA Pro comparison in [season1-ida-diff.md](season1-ida-diff.md).

---

## 1. Build Identity & Container Audit (`T001`–`T002`)

| Property | Value | Verified Via |
| --- | --- | --- |
| Archive source | `D:\DDON_01010004.7z` (`10.55 GB` compressed, `15.34 GB` extracted, `17,997` files) | `7z x -mmt=2 -oD:\` |
| `dlinfo/versionlist` | `01010004` | Direct read |
| `.arc` magic | `ARC\0`, `ARCC`, `ARCS` (all `8,602` loose archives are `ARCC`; `1,157` nested `ARCS` entries) | Live `verify` + IDA `rArchive::load` (`0x10f9280` vs `0x128ffa0`) |
| `DATA_VERSION` | `7` | Live header (`fade.arc`, `camera.arc`, `base.arc`) + IDA (`(_WORD)v51 != 7`) |
| `RESOURCE_INFO` stride | `80` bytes (`0x50`), size mask `0x1FFFFFFF` | IDA (`mnem` MATCH, 448 insns / 80 blocks, `sim=1.000`) |
| Blowfish ARCC key | Identical `mpGetCipherKey` host callback (`Cipher::pc()`); zero container code changes needed | Live extraction (`8,602 / 8,602` archives, `153,778 / 153,778` entries inflated) + IDA |

---

## 2. Overall `verify --entries` Summary (`T003`)

Command: `RAYON_NUM_THREADS=2 ddon-client-explorer verify --entries --client-build 01010004 D:\DDON_01010004\nativePC` (`02:30.10`, exit `1` due to 2 findings).

| Metric | Count | Notes |
| --- | ---: | --- |
| Loose files + archives | **17,988 / 17,988** | 100% read & byte-for-byte round-tripped (`9` classes incl. `rArchive` `ARCC` = `8,602`) |
| Unread loose extensions | **2** (`4` files) | `.hlp` (`1` file, `8,205` B), `.wmv` (`3` files, `431,531,522` B) — non-resource files |
| Archive entries inflated | **153,778 / 153,778** | `ARCC` container layer 100% clean |
| Known-class archive entries | **153,739 / 153,741** | **2** failures (`rAreaInfo`, `rNPCMotionSet`) |
| Entry classes read | **250** | `199` `load-deep`, `48` `carried`, `1` `ARCS` (`rArchive`), `2` failed (`0` classes with entries and no reader) |
| Unregistered DTI type IDs | **6** (`37` entries) | All 6 are Season 1 `rCraft*` classes (5 removed in S2, 1 stubbed in S2) |
| Combined classes read | **252 / 252** | `202` writing back, `12,296` entries carried as raw bytes |
| Classes editable | **251 / 251** | `20` XFS-readable classes: `0` unread, `0` raw values, `0` refused graphs, all editable |

Loose non-zero classes (`9`): `rArchive` (`ARCC`, `8,602`), `rSoundSourceOggVorbis` (`9,102`), `rSoundStreamRequest` (`272`), `rTexture` (`7`), `rMaterial` (`1`), `rModel` (`1`), `rRenderTargetTexture` (`1`), `rShader2` (`1`), `rSoundBossBgm` (`1`).

---

## 3. Classification of All `01010004` Resource Classes

### 3.1 (a) Unchanged Layout — `199` Entry Classes Passing `load-deep`

All **199** `load-deep` entry classes (plus `rArchive` `ARCS` `1,157` entries and all **9** loose classes) read and round-tripped byte-for-byte with zero errors:

- Cross-check against IDA (`season1-ida-diff.md`): **125** shared classes have exact `h_norm` + version match and **70** have exact `h_mnem` + version match (**195** structurally identical loaders across S1 and S2).
- Special verified cases among the `199`:
  - `rAchievement` (`.acv`, `2` entries): live header `ver = 2` (matches S2 `2`), `slot 15` `h_norm` MATCH (`53/53` insns).
  - `rAchievementHeader` (`.ach`, `2` entries): live header `ver = 3` (matches S2 `3`), `slot 15` `h_norm` MATCH (`7/7` insns).
  - `rMagicChantParam` (`.chant`, `11` entries): live header `ver = 17` (`0x11`), passed `load-deep` (`11/11`); **flagged by IDA** (`slot 15` `348 -> 361` insns, `43 -> 43` blocks, `sim=0.908` due to two S2 helper calls `sub_9536C0`/`sub_953690`) — verify semantic field equivalence before widening `#[builds(...)]`.
  - `rQuestList` (`.qst`, `147` entries): `XFS\0`, passed `load-deep` + `xfs readable` (`147/147`).
  - `rShaderPackage` (`.spkg`, `2` entries): `SPK\0` `ver = 36` (`0x24`), passed `load-deep`, IDA `mnem` MATCH (`330/55`, `sim=1.000`).
- **Wave 2 action:** Add `SEASON1` (`BuildRange`: `01010004..=01020003`) in `ddon-schema-api` and widen `#[builds(...)]` for the unchanged classes (double-checking `rMagicChantParam` first).

<details><summary>Full list of 199 <code>load-deep</code> entry classes</summary>

`rAIFSM` (569), `rAIPawnActNoSwitch` (8), `rAIPawnAutoMotionTbl` (1), `rAIPawnSkillParamTbl` (1), `rAISensor` (166), `rAbilityList` (1), `rAchievement` (2), `rAchievementHeader` (2), `rAcquirement-rAbilityAddData` (3), `rAcquirement-rAbilityData` (1), `rAcquirement-rCustomSkillData` (7), `rAcquirement-rNormalSkillData` (7), `rActorLight` (2), `rAdjLimitParam` (1), `rAdjustParam` (64), `rArchiveListArray` (256), `rAreaInfoJointArea` (1), `rAreaInfoStage` (1), `rBakeJoint` (4), `rBitTable` (699), `rBowActParamList` (2), `rBrowserFont` (2), `rCalcDamageAtdmAdj` (2), `rCalcDamageAtdmAdjRate` (1), `rCalcDamageLvAdj` (1), `rCameraList` (14), `rCameraParamList` (99), `rCameraQuakeList` (1), `rCaughtDamageRateRefTbl` (1), `rCaughtDamageRateTbl` (1), `rCharacterEdit` (355), `rCharacterEditCameraParam` (1), `rCharacterEditColorDef` (3), `rCharacterEditModelPalette` (6), `rCharacterEditMuscle` (2), `rCharacterEditPresetPalette` (3), `rCharacterEditTexturePalette` (7), `rCharacterEditVoicePalette` (4), `rCnsIK` (12), `rCnsTinyChain` (23), `rCollision` (1448), `rCraftCapPass` (3), `rCraftElementExp` (9), `rCraftQuality` (1), `rCraftSkillCost` (3), `rCraftSkillSpd` (3), `rCraftUpGradeExp` (5), `rCustimShlLimit` (1), `rCycleQuestInfo` (1), `rDDOModelMontage` (1018), `rDDOModelMontageEm` (157), `rDeformWeightMap` (429), `rDmJobPawnAdjParam` (1), `rDmVecWeightParam` (1), `rEditStageParam` (1), `rEffect2D` (85), `rEffectAnim` (5706), `rEffectList` (8566), `rEffectStrip` (37), `rEmDamageDirInfo` (2), `rEmDmgTimerTbl` (146), `rEmEffectTable` (67), `rEmScaleTable` (64), `rEmScrAdjust` (1), `rEmSoundTable` (63), `rEmStatusAdj` (42), `rEmblemColorTable` (1), `rEnemyGroup` (1), `rEnemyLocalEst` (128), `rEnemyLocalShelTable` (1), `rEnemyMaterialTable` (125), `rEnemyReactResEx` (52), `rEnemyStatusChange` (141), `rEquipPartsInfo` (1), `rEquipPreset` (19), `rEquipPresetPalette` (3), `rEvaluationTable` (1), `rFacialEditJointPreset` (403), `rFatAdjust` (3), `rFreeF32Tbl` (2), `rFullbodyIKHuman2` (2), `rGUI` (552), `rGUIDogmaOrb` (40), `rGUIFont` (269), `rGUIIconInfo` (3), `rGUIMessage` (3500), `rGatheringItem` (1), `rGrass` (219), `rGrassWind` (64), `rHeadCtrl` (132), `rHumanEnemyCustomSkill` (1), `rHumanEnemyEquip` (1), `rHumanEnemyPreset` (1), `rIKCtrl` (128), `rJobLevelUpTbl2` (9), `rJobMasterCtrl` (1), `rJobTutorialQuestList` (1), `rJointEx2` (49), `rJointInfo` (148), `rJointOrder` (129), `rLanguageResIDConverter` (1), `rLargeCameraParam` (1), `rLayoutPreset` (1), `rLegCtrl` (124), `rLoadingParam` (1), `rMagicChantParam` (11), `rMagicCommandList` (1), `rMagicCommandWord` (1), `rMaterial` (6860), `rModel` (6837), `rMotionFilter` (1), `rMotionList` (820), `rMotionParam` (553), `rMsgSet` (2395), `rNamedParam` (1), `rNavigationMesh` (187), `rNpcConstItem` (1), `rNpcCustomSkill` (1), `rNpcEditData` (332), `rNpcMeetingPlace` (1), `rOccluder` (32), `rOccluderEx` (7), `rOcdElectricParam` (126), `rOcdIrAdj` (1), `rOutlineParamList` (1), `rPartsCtrlTable` (61), `rPlPartsInfo` (2), `rPlantTree` (23), `rPlayerExpTable` (1), `rPrologueHmStatus` (1), `rPushRate` (3), `rQuestHistoryData` (1), `rQuestList` (147), `rQuestMarkerInfo` (481), `rQuestSequenceList` (1), `rQuestTextData` (471), `rRageTable` (52), `rRenderTargetTexture` (777), `rReplaceWardGmdList` (1), `rRigidBody` (61), `rScenario` (123), `rScheduler` (999), `rShaderPackage` (2), `rShakeCtrl` (198), `rShlLimit` (1), `rShlParamList` (185), `rShopGoods` (7), `rShotReqInfo` (68), `rShrinkBlowValue` (1), `rSituationMsgCtrl` (431), `rSky` (31), `rSndPitchLimit` (2), `rSoundAttributeSe` (2), `rSoundBank` (3570), `rSoundBossBgm` (1), `rSoundCurveSet` (1), `rSoundDirectionalSet` (1), `rSoundEQ` (1), `rSoundHitInfo` (17), `rSoundMotionSe` (219), `rSoundOptData` (1), `rSoundParamOfs` (1), `rSoundRequest` (2806), `rSoundReverb` (168), `rSoundSequenceSe` (344), `rSoundSourceMSADPCM` (43150), `rSoundStreamRequest` (622), `rSoundSubMixer` (24), `rSoundSubMixerSet` (1), `rStageMap` (1), `rStageToSpot` (1), `rStaminaDecTbl` (8), `rStarCatalog` (31), `rStartPos` (142), `rStartPosArea` (1), `rStatusCheck` (19), `rStatusGainTable` (4), `rSwingModel` (137), `rTargetCursorOffset` (1), `rTbl2ChatMacro` (1), `rTblMenuComm` (3), `rTblMenuOption` (3), `rTexDetailEdit` (1), `rTexture` (39365), `rTutorialDialogMessage` (120), `rTutorialQuestGroup` (1), `rVfxLightInfluence` (1), `rVibration` (71), `rWaypoint` (1), `rWeaponOffset` (3), `rWeaponResTable` (2), `rWeatherEffectParam` (205), `rWeatherFogInfo` (93), `rWeatherInfoTbl` (1), `rWeatherParamEfcInfo` (30), `rWeatherParamInfoTbl` (32), `rWeatherStageInfo` (150), `rWepCateResTbl` (2), `rkThinkData` (172)

</details>

Other non-`carried` entry row: `rArchive` (ARCS, 1157)

### 3.2 (b) Older Version Word (`48` `carried` Classes, `12,296` Entries)

**Every single `carried` class has a genuine version-word bump between S1 and S2** (zero silent same-version breaks among them). Breakdown from IDA:
- **19 version-only bumps** (identical `h_norm` or `h_mnem` loader code — only the version word changed, trivial to support!)
- **29 version + layout diffs** (require evidence-backed S1 version enum variants in Wave 2/3)

| Class | Ext | Entries | Kind | Version (S1 → S2) | Insns (S1 → S2) | Sim | IDA Status | `ddon-data-s1` Pattern |
| --- | --- | ---: | --- | --- | --- | ---: | --- | --- |
| `rAIPawnAutoWordTbl` | `paw` | 1 | rTbl2 | `3 → 4` | 35 → 46 | 0.864 | VER+LAYOUT_DIFF | — |
| `rAIPawnEmParam` | `pep` | 164 | rTbl2 | `12 → 15` | 100 → 106 | 0.903 | VER+LAYOUT_DIFF | — |
| `rAIPawnOrder` | `pao` | 1 | rTbl2 | `13 → 15` | 51 → 55 | 0.962 | VER+LAYOUT_DIFF | — |
| `rAreaMasterRankData` | `amr` | 12 | rTbl2 | `2 → 4` | 34 → 34 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rAreaMasterSpotData` | `ams` | 12 | rTbl2 | `6 → 7` | 96 → 111 | 0.928 | VER+LAYOUT_DIFF | — |
| `rAreaMasterSpotDetailData` | `amsd` | 12 | rTbl2 | `3 → 4` | 21 → 21 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rAttackParam` | `atk` | 640 | rTbl2 | `105 → 110` | 573 → 600 | 0.675 | VER+LAYOUT_DIFF | — |
| `rCatchInfoParam` | `cip` | 37 | rTbl2 | `17 → 18` | 102 → 102 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rCaughtInfoParam` | `caip` | 100 | custom | `13 → 15` | 41 → 41 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rCharParamEnemy` | `cpe` | 148 | custom | `1,3,80 → 1,10,16,80` | 491 → 540 | 1.000 | VER+LAYOUT_DIFF | `rCharParamEnemy-pattern.cpp` |
| `rChildRegionStatusParam` | `crs` | 20 | rTbl2 | `50 → 65` | 208 → 279 | 0.817 | VER+LAYOUT_DIFF | — |
| `rChildRegionStatusParamList` | `rsl` | 147 | rTbl2 | `50 → 65` | 56 → 51 | 0.916 | VER+LAYOUT_DIFF | — |
| `rDmJobAdjParam` | `dja` | 1 | rTbl2 | `7 → 9` | 82 → 87 | 0.970 | VER+LAYOUT_DIFF | — |
| `rDmLvPawnAdjParam` | `cdl_pawn` | 1 | rTbl2 | `1 → 2` | 17 → 22 | 0.872 | VER+LAYOUT_DIFF | — |
| `rEffectProvider` | `epv` | 932 | custom | `1,8,16,68 → 1,8,16,20` | 590 → 600 | 0.933 | VER+LAYOUT_DIFF | — |
| `rEmBaseInfoSv` | `ebi_sv` | 1 | rTbl2 | `3 → 8` | 16 → 16 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rEmLvUpParam` | `lup` | 147 | rTbl2 | `6 → 7` | 107 → 107 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rEmWorkRateTable` | `ewk` | 90 | rTbl2 | `257 → 258` | 17 → 17 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rEventParam` | `evp` | 1 | rTbl2 | `9 → 18` | 136 → 150 | 0.883 | VER+LAYOUT_DIFF | — |
| `rFieldMapData` | `fmd` | 1 | custom | `9 → 16,18` | 77 → 72 | 0.966 | VER+LAYOUT_DIFF | — |
| `rGUIMapSetting` | `gmp` | 122 | custom | `4 → 6` | 82 → 112 | 0.845 | VER+LAYOUT_DIFF | — |
| `rHumanEnemyParam` | `hmeparam` | 26 | rTbl2 | `9 → 10` | 479 → 479 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rItemList` | `ipa` | 1 | custom | `47 → 16,58` | 74 → 209 | 0.402 | VER+LAYOUT_DIFF | — |
| `rJobBaseParam` | `jobbase` | 1 | rTbl2 | `262 → 263` | 569 → 569 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rJumpParamTbl` | `jmp` | 8 | rTbl2 | `1 → 3` | 38 → 8 | 0.348 | VER+LAYOUT_DIFF | — |
| `rKeyCustomParam` | `kcp` | 10 | rTbl2 | `11 → 21` | 154 → 48 | 0.405 | VER+LAYOUT_DIFF | — |
| `rLayout` | `lot` | 5343 | custom | `82 → 16,88,117,180` | 320 → 314 | 0.792 | VER+LAYOUT_DIFF | — |
| `rLayoutGroupParamList` | `gpl` | 1057 | custom | `51 → 16,36,64,108` | 293 → 259 | 0.900 | VER+LAYOUT_DIFF | — |
| `rLocationData` | `lcd` | 11 | custom | `5 → 16` | 88 → 84 | 0.977 | VER+LAYOUT_DIFF | — |
| `rNpcLedgerList` | `nll` | 2 | custom | `1,4 → 1,3,6,16` | 139 → 139 | 1.000 | VER_ONLY (h_mnem eq) | — |
| `rObjCollision` | `col` | 738 | custom | `105 → 16,110,112,144` | 152 → 152 | 1.000 | VER_ONLY (h_mnem eq) | — |
| `rOcdImmuneParamRes` | `oIp` | 146 | rTbl2 | `18 → 23` | 21 → 21 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rOcdPriorityParam` | `opp` | 1 | rTbl2 | `18 → 23` | 145 → 167 | 1.000 | VER+LAYOUT_DIFF | — |
| `rOcdStatusParamRes` | `osp` | 170 | rTbl2 | `18 → 23` | 76 → 101 | 0.859 | VER+LAYOUT_DIFF | — |
| `rOmParam` | `omp` | 2 | rTable | `54 → 56` | 87 → 87 | 1.000 | VER_ONLY (h_mnem eq) | — |
| `rParentRegionStatusParam` | `prs` | 167 | rTbl2 | `50 → 65` | 164 → 194 | 0.792 | VER+LAYOUT_DIFF | — |
| `rPawnAIAction` | `paa` | 1 | rTbl2 | `52 → 68` | 5 → 5 | 1.000 | VER_ONLY (h_norm eq) | `rPawnAIAction-pattern.cpp` |
| `rPriorityThink` | `ptk` | 1 | rTbl2 | `40 → 47` | 45 → 45 | 1.000 | VER_ONLY (h_norm eq) | — |
| `rSoundAreaInfo` | `sar` | 267 | custom | `11,32 → 1,15,32,64` | 296 → 334 | 0.775 | VER+LAYOUT_DIFF | — |
| `rStageAdjoinList` | `sal` | 198 | custom | `2 → 4` | 92 → 49 | 0.582 | VER+LAYOUT_DIFF | — |
| `rStageCustom` | `sca` | 78 | custom | `7 → 9,16` | 119 → 87 | 0.757 | VER+LAYOUT_DIFF | — |
| `rStageCustomParts` | `scp` | 86 | custom | `16 → 16,17,64` | 122 → 122 | 1.000 | VER_ONLY (h_mnem eq) | `rStageCustomParts-pattern.cpp` |
| `rStageInfo` | `sti` | 144 | custom | `74 → 1,64,81` | 600 → 600 | 1.000 | VER_ONLY (h_mnem eq) | — |
| `rStageJoint` | `sja` | 2 | custom | `13 → 16,19` | 81 → 83 | 0.939 | VER+LAYOUT_DIFF | — |
| `rStageList` | `slt` | 1 | custom | `26 → 16,34` | 80 → 101 | 0.785 | VER+LAYOUT_DIFF | — |
| `rTutorialList` | `tlt` | 1 | custom | `3 → 5` | 40 → 40 | 1.000 | VER_ONLY (h_mnem eq) | — |
| `rWarpLocation` | `wal` | 2 | rTbl2 | `304 → 352` | 32 → 58 | 0.689 | VER+LAYOUT_DIFF | — |
| `rZone` | `zon` | 1242 | custom | `- → 4,12,200` | 211 → 211 | 1.000 | VER_ONLY (h_mnem eq) | — |

Note: `ddon-schema` classes with **0 files** in `01010004` that still showed genuine S1→S2 IDA diffs (relevant only if targeting `01020003` or PS4 later): `rCollGeom`/`rCollIndex`/`rCollNode` (`105 -> 110`, `h_norm` eq), `rEmCategory` (`5 -> 10`, `h_mnem` eq), `rEmResTable` (`149 -> 275`, `24 -> 92` insns), `rRegionBreakInfo` (`1 -> 2`, `7 -> 20` insns).

### 3.3 (c) Same Version Word, Differing Layout (`2` Failing Classes)

Confirmed as the **only two** silent same-version-word breaks across all 341 shared `cResource` classes in both PC binaries:

| Class | Ext | Magic | Version (S1 → S2) | Entries | Failure Path | Exact Binary Diff (IDA) |
| --- | --- | --- | --- | ---: | --- | --- |
| `rAreaInfo` | `ari` | `ARI\0` | **`2 → 2`** | 1 | `rom\game_common.arc: scr\area_list` | S1 reads only `mAreaId: u32` (4 B/entry, `sub_7ED070`); S2 reads `mAreaId: u32`, `mPosX: i32`, `mPosY: i32` (12 B/entry, `sub_905D10`). |
| `rNPCMotionSet` | `nms` | `nms\0` | **`14 → 14`** | 1 | `rom\game_common.arc: etc\npc\NPCMotSet` | S1 loops over **7 types** (`while (v3 < 7)`, `sizeof 0xA0`); S2 loops over **8 types** (`while (v3 < 8)`, `sizeof 0xA8`). `InfoBinary` (20 B) and `MotDataBinary` (20 B) are identical. |

### 3.4 (d) Unregistered DTI Type IDs (`6` `rCraft*` Classes, `37` Entries)

All 6 unknown type IDs in `verify --entries` match `01010004-extensions.txt` and `D:\ddon-data-s1\research\01020003\` pattern files (5 removed in S2, `rCraftRecipe` stubbed in S2):

| DTI ID | Class | Ext | Entries | Bytes | Parent | Version / Magic | Pattern File |
| --- | --- | --- | ---: | ---: | --- | --- | --- |
| `3fd51519` | `rCraftSkillGain` | `ckg` | 3 | 4,380 | `rTbl2Base` | `ver = 2` (`3 × u32` = 12 B/rec) | `rCraftSkillGain-pattern.cpp` |
| `46ece09c` | `rCraftSkillStr` | `ckst` | 3 | 5,784 | `rTbl2Base` | `ver = 4` (`4 × u32` = 16 B/rec) | `rCraftSkillStr-pattern.cpp` |
| `4bb8a7c5` | `rCraftSkillBurst` | `ckb` | 3 | 7,344 | `rTbl2Base` | `ver = 2` (`u32 + 4 × f32` = 20 B/rec) | `rCraftSkillBurst-pattern.cpp` |
| `5810d1f1` | `rCraftRecipe` | `rcp` | 6 | 686,565 | `cResource` | `RCP\0` `ver = 6` (stubbed in S2; verify `+24` type from `0x8079b0`) | `rCraftRecipe-pattern.cpp` |
| `60ba5e0b` | `rCraftWepQualityParam` | `cqw` | 11 | 25,344 | `rTbl2Base` | `ver = 2` (`10 × u32 + u8` = 41 B/rec) | `rCraftWepQualityParam-pattern.cpp` |
| `767645be` | `rCraftArmQualityParam` | `cqa` | 11 | 8,404 | `rTbl2Base` | `ver = 3` (`5 × u32 + u8` = 21 B/rec) | `rCraftArmQualityParam-pattern.cpp` |

S1-only classes with **0 files** in `01010004`: `rDDOProjectionTexture` (`.dpt`), `rLandmark` (`.lnd`), `rSoundSubMixerXml` (`.smxr.xml`).

---

## 4. Shader Corpus Summary (`.mfx`, `.spkg`, `sa\DX9\*.arc`)

| File | S1 Size | S2 (`02030004`) Size | SHA-256 vs S2 | Header / Version |
| --- | ---: | ---: | --- | --- |
| `usershader\DDOShaderPackage.mfx` | `1,315,517` B | `1,315,517` B | **IDENTICAL** (`0A93CC47...D5EF`) | `MFX\0`, `+4 = 0x4035`, `ver = 33` (`0x21`) |
| `sa\DX9\launcher.arc` | `37,600` B | `37,600` B | **IDENTICAL** (`890B8B84...B321`) | `ARCC` v7 |
| `sa\DX9\root.arc` | `1,852,784` B | `1,871,672` B | **DIFF** (`C481AC85...37FD`) | `ARCC` v7; `root.spkg` `8,247,568` B vs `8,323,384` B, **same `SPK\0` `ver = 36` (`0x24`)** |

Both `rShader2::load` (`122/27`) and `rShaderPackage::load` (`330/55`) match Season 2 (`mnem` MATCH, `sim=1.000`). **Zero shader format changes are needed for Season 1.**

---

## 5. `catalog export` & `names export` Probes

| Command | Result | Details |
| --- | --- | --- |
| `catalog export --out <dir> D:\DDON_01010004\nativePC` | Exit `1` (refused) | `the client is build 01010004; the catalogue reads season 2 builds 02030004..=02030010 only` |
| `names export --out <dir> D:\DDON_01010004\nativePC` | Exit `0` (`5 of 10` spaces) | Read: `spots` (`183`), `jobs` (`8`), `enemy-groups` (`119`), `enemies` (`164`), `quests` (`471`). Unread (all 5 are in §3.2/§3.3): `stages` (`stage_list.slt`, `rStageList` v26), `areas` (`area_list.ari`, `rAreaInfo` v2 silent break), `lands` (`land_list.lai`, absent in S1), `items` (`itemlist.ipa`, `rItemList` v47), `npcs` (`npc.nll`, `rNpcLedgerList` v1/v4). |

---

## 6. Recommended Wave 2–4 Package Slicing

1. **Wave 2A — `SEASON1` `BuildRange`, `#[builds(...)]` Widening & Disambiguation (`ddon-schema-api`, `ddon-schema-derive`):**
   - Add `pub const SEASON1: BuildRange` (`01010004..=01020003`) in `ddon-schema-api/src/build.rs`.
   - Support build-disambiguated same-version-word variants (or explicit `#[builds(...)]`) so `rAreaInfo` (v2) and `rNPCMotionSet` (v14) preserve Season 2 byte-for-byte while reading Season 1 cleanly (fixes **100%** of `verify --entries` failures: `153,741 / 153,741`).
   - Audit `rMagicChantParam` (v17) and widen `#[builds(...)]` on the unchanged classes.
2. **Wave 2B — 6 `rCraft*` Schemas + `19` Version-Only `carried` Classes (`ddon-schema`, `xtask/src/tbl2.rs`):**
   - Register all 6 `rCraft*` DTI IDs/schemas (citing `PC_01010004` + `ddon-data-s1/research/01020003/rCraft*-pattern.cpp`), closing the remaining `6` unregistered IDs (`37` entries).
   - Add S1 version words for the **19** `VER_ONLY` `carried` classes (where loader code is already identical — immediately unlocks `rNpcLedgerList`, `rObjCollision`, `rStageCustomParts`, `rStageInfo`, `rZone`, `rTutorialList`, etc.!).
3. **Wave 2C — `29` Version+Layout-Diff `carried` Classes (prioritized by impact):**
   - Start with `names export` & `ddon-export` high-impact classes (`rItemList` v47, `rStageList` v26, `rCharParamEnemy`, `rLayout` v82, `rLayoutGroupParamList` v51, `rStageInfo`, `rStageCustom`, `rStageCustomParts`, `rStageAdjoinList`, `rStageJoint`, `rSoundAreaInfo`, `rEffectProvider`, `rFieldMapData`, `rGUIMapSetting`, `rLocationData`, `rAttackParam`, `rPawnAIAction`), citing `PC_01010004` + `ddon-data-s1` pattern files — **no guessed layouts**.
4. **Wave 3 — `ddon-export` Adapters (no shader format changes needed!):**
   - Handle every new S1 version variant cleanly in `ddon-export` match arms (confirm `rShader2`/`rShaderPackage` stay unchanged) and run representative S1 `export -> import` round-trips.
5. **Wave 4 — Multi-Season `server_catalog` / `names` & `DDON_CLIENT_S1_DIR` Conformance:**
   - Verify `names export` rises from `5/10` → `9/10` (`lands` absent in S1).
   - Enable Season 1 in `server_catalog` for compatible tables (explicitly reporting S1-incompatible tables).
   - Add fast named `DDON_CLIENT_S1_DIR`-gated conformance rows (report `unavailable` when unset).

---

## Wave 3 Live Export → Import Round-Trip Verification (`01010004`)

Verified using the release `ddon-client-explorer` binary with `--client-build 01010004` against extracted temporary copies of representative `D:\DDON_01010004\nativePC` files (all temporary artifacts deleted after verification; no game files committed):

### Document JSON (`export --to json` → `import`)

| Class | S1 Version | Sample Entry | Export | Import | Byte-for-Byte (SHA-256) |
| --- | --- | --- | --- | --- | --- |
| `rItemList` | v47 | `base.arc:etc/itemlist.ipa` | ok | ok | match |
| `rLayout` | v82 | `stage/pd000/pd000_00.arc:scr/pd/pd000/etc/pd000_00m00n_s04.lot` | ok | ok | match |
| `rLayoutGroupParamList` | v51 | `stage/pd000/pd000_00.arc:scr/pd/pd000/etc/pd000_00_s.gpl` | ok | ok | match |
| `rOmParam` | v54 | `base.arc:obj/om/pmparam.omp` | ok | ok | match |
| `rAreaInfo` | v2 (S1) | `game_common.arc:scr/area_list.ari` | ok | ok | match |
| `rPawnAIAction` | v52 | `pawn.arc:pw/pwact_tbl.paa` | ok | ok | match |
| `rStageList` | v26 | `base.arc:scr/stage_list.slt` | ok | ok | match |

### 3D, Media, GUI, Shaders & Map

| Family / Subcommand | S1 Version / Details | Sample | Result |
| --- | --- | --- | --- |
| `model export` / `import` | glTF + `--effect DDOShaderPackage.mfx` | `EM010100.arc:.../m_cm01_00_00.mod` | ok, byte-for-byte match |
| `motion export` / `import` | glTF (`--model none`, 11 motions / 275 tracks) | `EM010100.arc:.../em010100_at.lmt` | ok, byte-for-byte match |
| `collision export` / `import` | glTF (`rObjCollision` v105) | `EM010100.arc:.../em010100.col` | ok, byte-for-byte match |
| `sound` / `sound import` | WAV (`rSoundSourceMSADPCM`) | `EM010100.arc:.../em010100_chew.xsew` | ok, byte-for-byte match |
| `font export` / `import` | BMFont (`--pages`) | `browser_font_win.arc:.../ddo_font_jpn_win.gfd` | ok, byte-for-byte match |
| `gui export` / `import` | JSON | `launcher/ui/l_uGUICapLogo.arc:.../caplogo.gui` | ok, byte-for-byte match |
| `texture --to dds` | DDS (`BC1_UNORM_SRGB`; export-only CLI subcommand) | `EM010100.arc:.../m_cm01_00_00_BM.tex` | ok (`converted 1`) |
| `shader mfx inspect` / `export-json` / `import-json` | `rShader2` V33 (`0x4363cdf4`, 2905/2905 objects matched) | `usershader/DDOShaderPackage.mfx` | ok, byte-for-byte match |
| `shader extract` / `pack` | `rShaderPackage` V36 | `sa/DX9/launcher.arc:sc/DX9/launcher.spkg` | ok, byte-for-byte match |
| `map export` | `rGUIMapSetting` v4 (`--client D:\DDON_01010004\nativePC`) | `field000_m00` | ok (PNG written) |

---

## Wave 4 Live `catalog export` Verification (`01010004`)

Verified using the release `ddon-client-explorer` binary against `D:\DDON_01010004\nativePC` (all temporary output deleted after verification):

- `catalog export D:\DDON_01010004\nativePC -o <tmp> --no-cache`: **`EXIT=0`**, **`39 of 43`** tables exported cleanly.
- `catalog export D:\DDON_01010004\nativePC -o <tmp> --check --no-cache`: **`EXIT=0`**, **`0 differences`**.
- **Absent in Season 1 (3 tables, refused with `no archive holds a ... file`):** `land_info` (`.lai`), `field_area_list` (`.fal`), `map_spot_data` (`.msd`).
- **Season-1-incompatible key shape (1 table, explicitly refused in stdout and `manifest.json`):** `warp_location` (`ui\03_warp\lobbyWarpLocationList.wal: a record has no key field of a number or text` — Season 1 `cWarpLocation` v304 lacks Season 2's `mId` key field).
