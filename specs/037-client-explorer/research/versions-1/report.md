
Summary (five lines):
1. I read every resource in the client folder: 319,556 archive entries in all 18,918 `.arc` files, plus 317,474 loose files. Every one of them has a single version word except one class, rStageAdjoinList (289 files at version 4, 8 at version 3).
2. All 18,918 archives passed the explorer's header check (`rArchive` version 7). None failed to read or inflate.
3. Each class's season 2 version is cited to a load address or a `getDataVersion` address in a private copy of the 02020005 database. The automatic pass matched 262 classes and I checked 29 more by hand. 7 citations are weak and are listed below.
4. rStageAdjoinList version 3 has a cited source: build 02000004's `rStageAdjoinList::load` at 0x6A7C80 accepts version 3. The field-level layout is below, and it agrees with the reconstructor's `pc32/stage_adjoin.rs` translation. The 02020005 load at 0x6f15aa (`cmp eax, 4`) refuses version 3.
5. Two things stay `Unknown`. rLinkageEnemy (`0x53dec7d3`, 3 entries, `lae` version 1) has no class in the season 2 build, and I did not locate its PC season 3 load in this time box. rQuestList's minor version 117 is set at run time, so no constant can be cited for it.

---

# VERSIONS-1: version words of the season 2 client files (037 B27)

Status: complete within the box. I made no git change. Raw extracts are in `C:/ddon-dwarf-reconstructor-rust/target/scratch/versions-1/`.

## Summary (under 300 words)

Every class with files in `D:/DDON_02030004/nativePC/rom` has exactly one version word, except rStageAdjoinList. That covers 319,556 archive entries from 18,918 archives and 317,474 loose files. rStageAdjoinList has 289 files at version 4, the version the season 2 load accepts (0x6f15aa `cmp eax, 4`). Its other 8 files are at version 3. So the category packages need exactly **one** typed variant beyond season 2: rStageAdjoinList `V3`. Every other class needs only its season 2 variant plus the `Unknown { version, bytes }` fallback.

Version 3 has a cited source. In the older PS4 build 02000004 (2016-06-15), `rStageAdjoinList::load` at 0x6A7C80 compares the version with 3. Its element reader, `nDDOIO::readMtArray<rStageAdjoinList::cAdjoinInfo::cVector3>` at 0x19DD2E0, reads 20-byte positions. Builds 00020004, 01000006 and 01020003 read version 2, which no client file holds. The layouts are in the rStageAdjoinList section below. This source is a lead from IDA 9.3's decompile dump of 02000004, not a 02020005 fact. It agrees field for field with the reconstructor's harness translation (`crates/reconstructor-harness/src/pc32/stage_adjoin.rs`).

Each season 2 version is cited to an address in a private copy of the 02020005 database:
- 155 classes through `getDataVersion` (`mov eax, N`).
- 87 through a `cmp` in the load.
- 20 through the version argument a load passes (19 of them XFS minors passed to `deserializeBinary`, and rTexture's `mov esi, 209Dh`).
- 29 by hand.

Seven automatic citations are weak and need a second look before a package relies on them; they are listed below. rSoundSourceMSADPCM (RIFF WAVE, 90,483 files) has no version word.

These stay `Unknown`:
- rLinkageEnemy (`0x53dec7d3`, 3 entries, magic `lae`, version 1). The season 2 build has no class for it. The PC season 3 executable names `rLinkageEnemy::cEmInfo` and `cEmParamInfo`, but I did not locate its load.
- rQuestList's minor version 117 has no constant: the load passes a global, `version_0`, that is set at run time.

## Method

- **The census:** `specs/037-client-explorer/research/versions-1/census/` is a Rust binary on the explorer's `ddon-container` (path dependency on `D:/ddon-client-explorer` at da0b80b; built into `target/scratch/versions-1/target`). Its command was `versions-census D:/DDON_02030004/nativePC/rom target/scratch/versions-1/entries.tsv`. It writes one line per archive entry (ARC/ARCC through `Archive::read` with the PC key) and per loose file, holding the first 32 inflated bytes. The output is 639,184 lines.
- **Counting:** `census.py <entries.tsv> dti_table.rs <out>` assigns the class by DTI id (archive entries) or by extension (loose files) and reads the version word by header shape:
  - `XFS\0`: u16 at 0x4 and u16 at 0x6;
  - another 4-byte magic: u16 at 0x4 (the u32 there holds other fields in rTexture, rModel, rMotionList, rMsgSet, rScheduler and others);
  - no magic: u32 at 0x0.
  It wrote `final/census.tsv`, `multi.tsv` and `summary.txt`.
- **Full u32 at 0x4:** `wide_words.py` gives the whole u32 for the classes whose version is a u32 (`wide_words.txt`).
- **Citations:** an IDA pass ran on the private copy `target/ida/versions1/DDOORBIS.elf.i64`, which `private_copy.sh` checked against the ELF's SHA-256. I confirmed the copy's path with `idc.get_idb_path()`, a 64-bit database, image base 0. For each class the pass looks for an immediate equal to the census word in `cls::getDataVersion`, or in `cls::load` and its callees two calls deep. Output: `target/scratch/versions-1/ida_cites.tsv`. `table.py` joins it with the hand-checked rows into `final/table2.md`, the table below.
- **Counts:** `summary.txt` reports 319,556 archive entries and 317,474 loose files counted. 1,995 top-level ARCS files (id lists) were set aside. Some files have no class:
  - 57 `.txt`, 12 `.dds` and 2 `.tags` loose files;
  - 84 loose files named by the hex id `5362a636`, which is rPartsCtrlTable;
  - 1 loose file named `2ea55f30`, which is rPlayerExpTable;
  - 3 loose `.lae` files.
  The column sums of the table match the totals.

## rStageAdjoinList, in full

| | v2 (00020004 load 0x?, 01000006, 01020003 load 0x57D180; no client file) | v3 (02000004 load 0x6A7C80, save 0x6A7F00; 8 client files) | v4 (02020005 load 0x6f1550; 289 files) |
|---|---|---|---|
| magic | u32 0x4C4153 `SAL\0` | same | same (0x6f1592) |
| version | u32 == 2 | u32 == 3 | u32 == 4 (0x6f15aa) |
| stage | s32 (reader slot 7) | s32 (slot 7) | u16 (slot 2, `readU16`) |
| adjoin count | u32 | u32 | u32 (in `readMtArray<cAdjoinInfo>`) |
| per adjoin | s32 dest, s32 next, u32 n, n × V3 (12 bytes: `readV3` only, element reader 0x18AEC20) | s32 dest, s32 next, u32 n, n × 20 bytes (`readV3` + u32 at +32 + u32 at +36, element reader 0x19DD2E0), then u32, u32 (stored just before mPriority), then u8 mPriority (one raw byte); in-memory cAdjoinInfo is 64 bytes (`nArray << 6`) | u32 n, n × u16 indices, u16 dest, u16 next, u8 priority |
| after the adjoins | nothing | nothing | u32 n, n × cJumpPosition (3 × f32, u32 quest, u32 flag) |

The reader slot numbers follow 02020005's `MtDataReader` vtable at 0x2461470:

| Slot | Function |
|---|---|
| 2 | readU16 |
| 3 | readU32 |
| 7 | readS32 |
| 13 | readV3 |

Applying them to 02000004 assumes the framework class kept its slot order. The decompile is consistent with that: slot 13 returns a double holding three floats.

The 20-byte v3 position matches the v4 cJumpPosition's file fields (V3, quest, flag). Version 3 also carries an adjoin-level pair of u32s that version 4 has no place for. The harness translation refuses non-zero values there and found them zero in all 8 files. That is its inference, not a fact I re-measured.

**Variant to write:** `V3 { stage: i32, adjoins: Vec<{ dest: i32, next: i32, positions: Vec<{ pos: [f32; 3], quest: u32, flag: u32 }>, quest: u32, flag: u32, priority: u8 }> }`.
- Field names are inferred from the 02000004 decompile and from the v4 DWARF names. Only the order and widths are cited.
- A `V2` variant is citable from 01020003 at 0x57D180, but no client file needs it.
- The 00020004 load is also version 2; I did not record its address in the box.

PC season 3 (`PC_DDON_03040008`): I searched its `.exe.c` dump and found no `SAL\0` load. It has a separate class, `rStageAdjoinList2`, whose save at 0xAF52A0 writes magic `SAL2` (0x324C4153), version 1. That is not this file type.

## Census table, with the season 2 citation

"Word" is the value at the shape's offset:
- XFS: `major.minor`;
- a magic: u16 at 0x4;
- no magic: u32 at 0x0.

Where the version is a u32, the citation gives the u32.

| Class | Shape | Word | Archive entries | Loose files | Season 2 load (address, comparison) |
| --- | --- | --- | --- | --- | --- |
| `?53dec7d3` (rLinkageEnemy) | lae u16@4 | 1 | 3 | 0 | none: no class in the season 2 ELF |
| `rAIFSM` | XFS u16@4.u16@6 | 15.2 | 1826 | 1826 | 0x11e6a80 `mov edx, 2` in rAIFSM::load |
| `rAIPawnActNoSwitch` | u32@0 | 5 | 11 | 11 | 0x1a71540 `mov eax, 5` in getDataVersion |
| `rAIPawnAutoMotionTbl` | u32@0 | 6 | 1 | 1 | load 0x63f460 checks no version |
| `rAIPawnAutoWordTbl` | u32@0 | 4 | 1 | 1 | 0x1a71fb0 `mov eax, 4` getDataVersion |
| `rAIPawnEmParam` | u32@0 | 15 | 357 | 357 | 0x1a72550 `mov eax, 0Fh` getDataVersion |
| `rAIPawnOrder` | u32@0 | 15 | 1 | 1 | 0x1a72bd0 `mov eax, 0Fh` getDataVersion |
| `rAIPawnSkillParamTbl` | u32@0 | 6 | 1 | 1 | 0x1a730b0 `mov eax, 6` getDataVersion |
| `rAISensor` | SNR2 u16@4 | 1 | 373 | 373 | 0x6410c1 `cmp eax, 1` load |
| `rAbilityList` | abl0 u16@4 | 8 | 1 | 1 | 0x63ca03 `cmp eax, 8` load |
| `rAchievement` | u32@0 | 2 | 1 | 1 | 0x1a6e950 `mov eax, 2` getDataVersion |
| `rAchievementHeader` | u32@0 | 3 | 2 | 2 | 0x1a6ecd0 `mov eax, 3` getDataVersion |
| `rAcquirement-rAbilityAddData` | u32@0 | 1 | 3 | 3 | 0x1a703b0 `mov eax, 1` getDataVersion |
| `rAcquirement-rAbilityData` | u32@0 | 3 | 1 | 1 | 0x1a6ffa0 `mov eax, 3` getDataVersion |
| `rAcquirement-rCustomSkillData` | u32@0 | 1 | 10 | 10 | 0x1a6f960 `mov eax, 1` getDataVersion |
| `rAcquirement-rNormalSkillData` | u32@0 | 5 | 10 | 10 | 0x1a6fc20 `mov eax, 5` getDataVersion |
| `rActorLight` | TBL u16@4 | 1 | 2 | 2 | 0x1ac6900 `mov eax, 1` getDataVersion |
| `rAdjLimitParam` | u32@0 | 5 | 1 | 1 | 0x1a789b0 `mov eax, 5` getDataVersion |
| `rAdjustParam` | u32@0 | 256 | 98 | 98 | 0x1a71070 `mov eax, 100h` getDataVersion |
| `rAnimalData` | u32@0 | 0 | 1 | 1 | 0x1a73a50 `xor eax, eax` getDataVersion |
| `rArchive` (nested ARCS entries) | ARCS u16@4 | 7 | 1995 | 0 | 0x11c13df `cmp edx, 7` load |
| `rArchiveListArray` | u32@0 | 11 | 256 | 256 | 0x642d95 `cmp stHeader.Version, 0Bh` load |
| `rAreaInfo` | ARI u16@4 | 2 | 1 | 1 | 0x643e5a `cmp eax, 2` load |
| `rAreaInfoJointArea` | ARJ u16@4 | 2 | 1 | 1 | 0x6447ca `cmp eax, 2` load |
| `rAreaInfoStage` | ARS u16@4 | 2 | 1 | 1 | 0x64506a `cmp eax, 2` load |
| `rAreaMasterRankData` | u32@0 | 4 | 17 | 17 | 0x1a75310 `mov eax, 4` getDataVersion |
| `rAreaMasterSpotData` | u32@0 | 7 | 17 | 17 | 0x1a74f70 `mov eax, 7` getDataVersion |
| `rAreaMasterSpotDetailData` | u32@0 | 4 | 17 | 17 | 0x1a75730 `mov eax, 4` getDataVersion |
| `rAttackParam` | u32@0 | 110 | 1305 | 1305 | 0x1a76650 `mov eax, 6Eh` getDataVersion |
| `rBakeJoint` | u32@0 | 3 | 4 | 4 | 0x1a76b40 `mov eax, 3` getDataVersion |
| `rBitTable` | u32@0 | 2 | 1237 | 1237 | 0x1a76f70 `mov eax, 2` getDataVersion |
| `rBlowSaveEmLvParam` | u32@0 | 2 | 1 | 1 | 0x1a79900 `mov eax, 2` getDataVersion |
| `rBowActParamList` | XFS | 15.20 | 2 | 2 | 0x648a3b `mov edx, 14h` load |
| `rBrowserFont` | u32@0 | 538181632 | 2 | 2 | 0x648dd6 `cmp eax, 20140000h` load |
| `rCalcDamageAtdmAdj` | u32@0 | 1 | 2 | 2 | 0x1a77ba0 `mov eax, 1` getDataVersion |
| `rCalcDamageAtdmAdjRate` | u32@0 | 1 | 1 | 1 | 0x1a77f60 `mov eax, 1` getDataVersion |
| `rCalcDamageLvAdj` | u32@0 | 17 | 1 | 1 | 0x1a777d0 `mov eax, 11h` getDataVersion |
| `rCameraList` | LCM u16@4 | 5 | 37 | 37 | 0x11c22a3 `cmp eax, 5` load |
| `rCameraParamList` | XFS | 15.6 | 326 | 326 | 0x64e6a0 `mov edx, 6` load |
| `rCameraQuakeList` | XFS | 15.1 | 1 | 1 | 0x64ec9b `mov edx, 1` load |
| `rCatchInfoParam` | u32@0 | 18 | 80 | 80 | 0x1a7b0c0 `mov eax, 12h` getDataVersion |
| `rCaughtDamageRateRefTbl` | u32@0 | 1 | 1 | 1 | 0x1a7b5b0 getDataVersion |
| `rCaughtDamageRateTbl` | u32@0 | 1 | 1 | 1 | 0x1a7baf0 getDataVersion |
| `rCaughtInfoParam` | u32@0 | 15 | 197 | 197 | 0x1a7c030 getDataVersion |
| `rCharParamEnemy` | cpe u16@4 | 10 | 318 | 318 | 0x6551b5 `cmp eax, 0Ah` load |
| `rCharacterEdit` | EDT u16@4 | 23 | 610 | 610 | 0x652038 `cmp eax, 17h` load |
| `rCharacterEditCameraParam` | u32@0 | 4 | 1 | 1 | 0x1a7c6e0 getDataVersion |
| `rCharacterEditColorDef` | u32@0 | 34 | 3 | 3 | 0x1a7d510 getDataVersion |
| `rCharacterEditModelPalette` | u32@0 | 34 | 6 | 6 | 0x1a7dab0 getDataVersion |
| `rCharacterEditMuscle` | u32@0 | 256 | 2 | 2 | 0x1a7df60 getDataVersion |
| `rCharacterEditPresetPalette` | u32@0 | 34 | 3 | 3 | 0x1a7e9b0 getDataVersion |
| `rCharacterEditTexturePalette` | u32@0 | 34 | 7 | 7 | 0x1a7f3b0 getDataVersion |
| `rCharacterEditVoicePalette` | u32@0 | 34 | 4 | 4 | 0x1a7f8c0 getDataVersion |
| `rChildRegionStatusParam` | u32@0 | 65 | 57 | 57 | 0x1aafe90 getDataVersion |
| `rChildRegionStatusParamList` | u32@0 | 65 | 317 | 317 | 0x1ab01e0 getDataVersion |
| `rCnsIK` | XFS | 15.4 | 12 | 12 | 0x120d12b `mov edx, 4` load |
| `rCnsTinyChain` | CTC u16@4 | 22 | 47 | 47 | 0x120fc88 `cmp mHeader.version, 16h` load |
| `rCollision` | SBC\xFF (u32@0 0xff434253) | u32@4 2011120600 | 3350 | 3350 | 0x1b95a0a `cmp eax, 77DF43D8h` loadCore |
| `rCraftCapPass` | u32@0 | 2 | 3 | 3 | 0x1a812d0 getDataVersion |
| `rCraftElementExp` | u32@0 | 1 | 9 | 9 | 0x1a817a0 getDataVersion |
| `rCraftQuality` | u32@0 | 1 | 1 | 1 | 0x1a81c60 getDataVersion |
| `rCraftSkillCost` | u32@0 | 2 | 3 | 3 | 0x1a84190 getDataVersion |
| `rCraftSkillSpd` | u32@0 | 3 | 3 | 3 | 0x1a84660 getDataVersion |
| `rCraftUpGradeExp` | u32@0 | 1 | 3 | 3 | 0x1a82130 getDataVersion |
| `rCustimShlLimit` | u32@0 | 1 | 1 | 1 | 0x1aa5ce0 getDataVersion |
| `rCycleQuestInfo` | CQI u16@4 | 2 | 1 | 1 | 0x65a45a `cmp eax, 2` load |
| `rDDOModelMontage` | DMT u16@4 | 10 | 2038 | 2038 | 0x65ee0d `cmp HEADER.version, 0Ah` load |
| `rDDOModelMontageEm` | DME u16@4 | 2 | 336 | 336 | 0x65f78d `cmp HEADER.version, 2` load |
| `rDamageSaveEmLvParam` | u32@0 | 2 | 1 | 1 | 0x1a79530 getDataVersion |
| `rDamageSpecialAdj` | u32@0 | 2 | 1 | 1 | 0x1a79d50 getDataVersion |
| `rDeformWeightMap` | DWM u16@4 | 53 | 759 | 759 | 0x11c5ab5 `cmp eax, 35h` load |
| `rDmJobAdjParam` | u32@0 | 9 | 1 | 1 | 0x1a78320 getDataVersion |
| `rDmJobPawnAdjParam` | u32@0 | 2 | 1 | 1 | 0x1a78da0 getDataVersion |
| `rDmLvPawnAdjParam` | u32@0 | 2 | 1 | 1 | 0x1a79170 getDataVersion |
| `rDmVecWeightParam` | u32@0 | 1 | 1 | 1 | 0x1a84ba0 getDataVersion |
| `rDungeonMarker` | DMI u16@4 | 1 | 2 | 2 | 0x65bada `cmp eax, 1` load |
| `rEditStageParam` | esp u16@4 | 12 | 1 | 1 | 0x661938 `cmp eax, 0Ch` load |
| `rEffect2D` | E2D | u32@4 0x20120306 | 92 | 92 | 0x11f1dd7 `cmp [pTempBuff+4], 20120306h` load |
| `rEffectAnim` | EAN | u32@4 0x20120224 | 11125 | 11125 | 0x11f2a57 `cmp …, 20120224h` load |
| `rEffectList` | EFL | u32@4 0x20120306 | 17181 | 17181 | 0x11f39a6 `cmp …, 20120306h` load |
| `rEffectProvider` | epv u16@4 | 20 | 1882 | 1882 | 0x6636c6 `cmp eax, 14h` load |
| `rEffectStrip` | EFS | u32@4 0x20080912 | 72 | 72 | 0x11f48d7 `cmp …, 20080912h` load |
| `rEmBaseInfoSv` | u32@0 | 8 | 1 | 1 | 0x1a836a0 getDataVersion |
| `rEmDamageDirInfo` | u32@0 | 2 | 2 | 2 | 0x1a86260 getDataVersion |
| `rEmDmgTimerTbl` | u32@0 | 2 | 302 | 302 | 0x1a866e0 getDataVersion |
| `rEmEffectTable` | TBL u16@4 | 258 | 141 | 141 | 0x1a86c70 `mov eax, 102h` getDataVersion |
| `rEmLvUpParam` | u32@0 | 7 | 316 | 316 | 0x1a870c0 getDataVersion |
| `rEmScaleTable` | u32@0 | 257 | 95 | 95 | 0x1a88110 getDataVersion |
| `rEmScrAdjust` | u32@0 | 4 | 1 | 1 | 0x1a885a0 getDataVersion |
| `rEmSoundTable` | u32@0 | 261 | 126 | 126 | 0x1a88ac0 getDataVersion |
| `rEmStatusAdj` | u32@0 | 1 | 96 | 96 | 0x1a88f60 getDataVersion |
| `rEmWarpParam` | u32@0 | 3 | 5 | 5 | 0x1a89430 getDataVersion |
| `rEmWeakSafe` | u32@0 | 1 | 127 | 127 | 0x1a89900 getDataVersion |
| `rEmWorkRateTable` | u32@0 | 258 | 165 | 165 | 0x1a89e40 getDataVersion |
| `rEmblemColorTable` | u32@0 | 3 | 1 | 1 | 0x1a83b60 getDataVersion |
| `rEmoteGroup` | peg u16@4 | 1 | 1 | 1 | 0x6682e8 `cmp eax, 1` load |
| `rEnemyBloodStain` | u32@0 | 1 | 4 | 4 | 0x1a8a360 getDataVersion |
| `rEnemyGroup` | u32@0 | 1 | 1 | 1 | 0x1a8a880 getDataVersion |
| `rEnemyLocalEst` | u32@0 | 259 | 224 | 224 | 0x1a8ae30 getDataVersion |
| `rEnemyLocalShelTable` | u32@0 | 260 | 1 | 1 | 0x1a8b320 getDataVersion |
| `rEnemyMaterialTable` | u32@0 | 260 | 203 | 203 | 0x1a8b7f0 getDataVersion |
| `rEnemyReactResEx` | u32@0 | 6 | 69 | 69 | 0x1a8bd20 getDataVersion |
| `rEnemyStatusChange` | u32@0 | 9 | 295 | 295 | 0x1a8c1c0 getDataVersion |
| `rEquipPartsInfo` | EPI u16@4 | 1 | 1 | 1 | 0x670d2b `cmp HEADER.version, 1` load |
| `rEquipPreset` | u32@0 | 7 | 21 | 21 | 0x1a8cc30 getDataVersion |
| `rEquipPresetPalette` | u32@0 | 34 | 3 | 3 | 0x1a8d110 getDataVersion |
| `rErosionInfoRes` | u32@0 | 2 | 8 | 8 | 0x1a8d6a0 getDataVersion |
| `rErosionRegion` | u32@0 | 6 | 8 | 8 | 0x1a8da30 getDataVersion |
| `rErosionRegionScaleChange` | u32@0 | 1 | 1 | 1 | 0x1a8e9a0 getDataVersion |
| `rErosionShakeConvert` | u32@0 | 1 | 1 | 1 | 0x1a7a190 getDataVersion |
| `rErosionSmallInfoRes` | u32@0 | 4 | 14 | 14 | 0x1a8dcf0 getDataVersion |
| `rErosionSuperInfoRes` | u32@0 | 4 | 3 | 3 | 0x1a8e070 getDataVersion |
| `rEvaluationTable` | u32@0 | 4 | 1 | 1 | 0x1a8eee0 getDataVersion |
| `rEventParam` | u32@0 | 18 | 1 | 1 | 0x1a8f520 getDataVersion |
| `rFacialEditJointPreset` | u32@0 | 256 | 625 | 625 | 0x1a8fa70 getDataVersion |
| `rFatAdjust` | u32@0 | 4 | 3 | 3 | 0x1a8ff90 getDataVersion |
| `rFieldAreaAdjoinList` | FAA u16@4 | 2 | 5 | 5 | 0x6756b2 `cmp eax, 2` load |
| `rFieldAreaList` | FAl u16@4 | 2 | 1 | 1 | 0x676a92 `cmp eax, 2` load |
| `rFieldAreaMarkerInfo` | FMI u16@4 | 1 | 191 | 191 | 0x677c8a `cmp eax, 1` load |
| `rFieldMapData` | fmd u16@4 | 18 | 77 | 77 | 0x679028 `cmp eax, 12h` load |
| `rFreeF32Tbl` | u32@0 | 2 | 2 | 2 | 0x67983d `cmp stHeader.Version, 2` load |
| `rFullbodyIKHuman2` | XFS | 15.0 | 2 | 2 | load 0xe43ef0 passes 0 to deserializeBinary |
| `rFurnitureData` | u32@0 | 4 | 1 | 1 | 0x1a91540 getDataVersion |
| `rFurnitureGroup` | u32@0 | 1 | 1 | 1 | 0x1a91b20 getDataVersion |
| `rFurnitureItem` | u32@0 | 1 | 1 | 1 | 0x1a92220 getDataVersion |
| `rFurnitureLayout` | u32@0 | 1 | 1 | 1 | 0x1a91ea0 getDataVersion |
| `rGUI` | GUI | u32@4 0x21f13 | 484 | 484 | 0x1211972 `cmp [rsi+4], 21F13h` load |
| `rGUIDogmaOrb` | u32@0 | 1 | 40 | 40 | 0x1a92ce0 getDataVersion |
| `rGUIFont` | GFD | u32@4 0x10c06 | 88 | 88 | 0x1215e7e `cmp eax, 10C06h` load |
| `rGUIIconInfo` | GII | u32@4 0x10000 | 3 | 3 | weak: auto match `cmp byte ptr [rcx], 0` at 0x1377bd0; class page VERSION 0x10000 |
| `rGUIMapSetting` | GMP u16@4 | 6 | 232 | 232 | 0x67cb91 `cmp eax, 6` load |
| `rGUIMessage` | GMD | u32@4 0x10302 | 6840 | 6840 | 0x1217a38 `cmp eax, 10302h` load |
| `rGatheringItem` | u32@0 | 1 | 1 | 1 | 0x1a92870 getDataVersion |
| `rGrass` | GRS u16@4 | 4048 | 429 | 429 | load 0x11c7fe0 compares with mHeader.version (0x11c8071), which the constructor sets to 0FD0h at 0x11c7816 |
| `rGrassWind` | GRW u16@4 | 3396 | 179 | 179 | 0x11d1641 `cmp ecx, 0D44h` load |
| `rHeadCtrl` | u32@0 | 1 | 266 | 266 | 0x1a93ab0 getDataVersion |
| `rHumanEnemyCustomSkill` | u32@0 | 3 | 1 | 1 | 0x1a93f20 getDataVersion |
| `rHumanEnemyEquip` | u32@0 | 3 | 1 | 1 | 0x1a94400 getDataVersion |
| `rHumanEnemyParam` | u32@0 | 10 | 76 | 76 | 0x1a948e0 getDataVersion |
| `rHumanEnemyPreset` | u32@0 | 7 | 1 | 1 | 0x1a94e40 getDataVersion |
| `rIKCtrl` | u32@0 | 2 | 260 | 260 | 0x1a953c0 getDataVersion |
| `rItemList` | ipa u16@4 | 58 | 1 | 1 | 0x68ca68 `cmp eax, 3Ah` load |
| `rJobBaseParam` | u32@0 | 263 | 1 | 1 | 0x1962e10 getDataVersion |
| `rJobLevelUpTbl2` | u32@0 | 1 | 9 | 9 | 0x1a95cb0 getDataVersion |
| `rJobMasterCtrl` | u32@0 | 256 | 1 | 1 | 0x1a960a0 getDataVersion |
| `rJobTutorialQuestList` | JTQ u16@4 | 1 | 1 | 1 | 0x68ed2d `cmp eax, 1` load |
| `rJointEx2` | u32@0 | 3 | 120 | 120 | 0x1a968c0 getDataVersion |
| `rJointInfo` | u32@0 | 259 | 326 | 326 | 0x1a96d90 getDataVersion |
| `rJointOrder` | u32@0 | 3 | 243 | 243 | 0x1a973c0 getDataVersion |
| `rJumpParamTbl` | u32@0 | 3 | 14 | 14 | 0x1a97c70 getDataVersion |
| `rKeyConfigTextTable` | u32@0 | 1 | 1 | 1 | 0x1a98270 getDataVersion |
| `rKeyCustomParam` | u32@0 | 21 | 12 | 12 | 0x1a98760 getDataVersion |
| `rLandInfo` | LAI u16@4 | 2 | 1 | 1 | 0x69240a `cmp eax, 2` load |
| `rLanguageResIDConverter` | u32@0 | 1 | 1 | 1 | 0x64329f `cmp stHeader.version, 1` load |
| `rLargeCameraParam` | u32@0 | 3 | 1 | 1 | 0x1a996d0 getDataVersion |
| `rLayout` | lot u16@4 | 117 | 13648 | 13648 | 0x693ed0 `cmp eax, 75h` load |
| `rLayoutGroupParamList` | gpl u16@4 | 64 | 2054 | 2054 | 0x69bd58 `cmp eax, 40h` load |
| `rLayoutPreset` | u32@0 | 5 | 1 | 1 | 0x1a9ad20 getDataVersion |
| `rLegCtrl` | u32@0 | 12 | 246 | 246 | 0x1a9b410 getDataVersion |
| `rLoadingParam` | XFS | 15.4 | 1 | 1 | 0x69e5cb `mov edx, 4` load |
| `rLocationData` | lcd u16@4 | 16 | 33 | 33 | 0x69fd08 `cmp eax, 10h` load |
| `rMagicChantParam` | u32@0 | 17 | 23 | 23 | 0x1a9bd00 getDataVersion |
| `rMagicCommandList` | u32@0 | 27 | 1 | 1 | load 0x6a17e0 checks no version; the u32 at 0x0 is data |
| `rMagicCommandWord` | u32@0 | 1 | 1 | 1 | 0x1a9c6a0 getDataVersion |
| `rMapSpotData` | msd u16@4 | 0 | 13 | 13 | weak: 0x6a4346 `cmp byte ptr [rcx+rdx], 0` load |
| `rMapSpotStageList` | msl u16@4 | 0 | 1 | 1 | weak: 0x6a4b24 is a store; class page DATA_VERSION 0 |
| `rMaterial` | MRL u16@4 | 34 | 14122 | 14122 | 0x11d3a2f `cmp HEADER.version, 22h` load |
| `rModel` | MOD u16@4 | 210 | 14048 | 14048 | 0x11d7b1a `mov rcx, 0D200444F4Dh` (magic and u16 version compared as one 48-bit word) |
| `rMotionFilter` | u32@0 | 2 | 1 | 1 | 0x1a9cd50 getDataVersion |
| `rMotionList` | LMT u16@4 | 67 | 1818 | 1818 | 0x11d8b6c `cmp ecx, 43h` load |
| `rMotionParam` | u32@0 | 21 | 1183 | 1183 | 0x1a9d210 getDataVersion |
| `rMsgSet` | mgst u16@4 | 3 | 4655 | 4655 | 0x6a55f8 `cmp eax, 3` load |
| `rMyRoomActParam` | u32@0 | 14 | 1 | 1 | 0x1a9d830 getDataVersion |
| `rNPCEmoMyRoom` | nem u16@4 | 2 | 1 | 1 | 0x6aadd8 `cmp eax, 2` load |
| `rNPCMotMyRoom` | nmm u16@4 | 4 | 1 | 1 | 0x6b01b8 `cmp eax, 4` load |
| `rNPCMotionSet` | nms u16@4 | 14 | 1 | 1 | 0x6aed6c `cmp eax, 0Eh` load |
| `rNamedParam` | u32@0 | 5 | 1 | 1 | 0x1a9e0a0 getDataVersion |
| `rNavigationMesh` | NAV u16@4 | 33 | 438 | 438 | 0x11da72a `cmp mCoreHeader.version, 21h` load |
| `rNpcConstItem` | u32@0 | 2 | 1 | 1 | 0x1a9e560 getDataVersion |
| `rNpcCustomSkill` | u32@0 | 5 | 1 | 1 | 0x1a9ea20 getDataVersion |
| `rNpcEditData` | NED u16@4 | 3 | 585 | 585 | 0x6aa5fd `cmp eax, 3` load |
| `rNpcIsNoSetPS3` | u32@0 | 1 | 1 | 1 | 0x1a9f090 getDataVersion |
| `rNpcIsUseJobParamEx` | u32@0 | 1 | 1 | 1 | 0x1a9f560 getDataVersion |
| `rNpcLedgerList` | nll u16@4 | 6 | 1 | 1 | 0x6ac56e `cmp eax, 6` load |
| `rNpcMeetingPlace` | u32@0 | 0 | 1 | 1 | 0x1aa0090 `xor eax, eax` getDataVersion |
| `rObjCollision` | COL u16@4 | 110 | 1383 | 1383 | 0x6b1104 `cmp eax, 6Eh` load |
| `rOccluder` | OCC u16@4 | 3411 | 46 | 46 | 0x11dd479 `cmp eax, 0D53h` load |
| `rOccluderEx` | XFS | 15.1 | 17 | 17 | 0x6b16eb `mov edx, 1` load |
| `rOcdElectricParam` | u32@0 | 1 | 191 | 191 | 0x1aa07c0 getDataVersion |
| `rOcdImmuneParamRes` | u32@0 | 23 | 315 | 315 | 0x1aaa0b0 getDataVersion |
| `rOcdIrAdj` | u32@0 | 1 | 1 | 1 | 0x1aa0d90 getDataVersion |
| `rOcdIrAdjPL` | u32@0 | 1 | 1 | 1 | 0x1aa11e0 getDataVersion |
| `rOcdPriorityParam` | u32@0 | 23 | 1 | 1 | 0x1aaa520 getDataVersion |
| `rOcdStatusParamRes` | u32@0 | 23 | 376 | 376 | 0x1aa9da0 getDataVersion |
| `rOmKey` | XFS | 15.0 | 1 | 1 | load 0x6b2f50 passes the minor to deserializeBinary (DATA_VERSION 0, class page) |
| `rOmParam` | TBL u16@4 | 56 | 2 | 2 | 0x1aaaa30 getDataVersion |
| `rOutlineParamList` | XFS | 15.1 | 1 | 1 | 0x6c905b `mov edx, 1` load |
| `rParentRegionStatusParam` | u32@0 | 65 | 374 | 374 | 0x1aafbd0 getDataVersion |
| `rPartnerPawnTalk` | ppt u16@4 | 1 | 1 | 1 | 0x6b4218 `cmp eax, 1` load |
| `rPartnerReactParam` | u32@0 | 4 | 1 | 1 | 0x1aa1f50 getDataVersion |
| `rPartsCtrlTable` | u32@0 | 256 | 85 | 1 | 0x1aab150 getDataVersion |
| `rPawnAIAction` | u32@0 | 68 | 1 | 1 | 0x1aab8f0 getDataVersion |
| `rPawnQuestTalk` | PQT u16@4 | 1 | 58 | 58 | 0x6b540a `cmp eax, 1` load |
| `rPlPartsInfo` | PSI u16@4 | 1 | 2 | 2 | 0x6cc2db `cmp HEADER.version, 1` load |
| `rPlantTree` | plt u16@4 | 2 | 34 | 34 | 0x6cb968 `cmp eax, 2` load |
| `rPlayerExpTable` | u32@0 | 2 | 1 | 1 | 0x1aa2720 getDataVersion |
| `rPriorityThink` | u32@0 | 47 | 1 | 1 | 0x1aac970 getDataVersion |
| `rPrologueHmStatus` | u32@0 | 0 | 1 | 1 | 0x1aa2b90 `xor eax, eax` getDataVersion |
| `rPushRate` | u32@0 | 256 | 3 | 3 | 0x1aaed20 getDataVersion |
| `rQuestHistoryData` | u32@0 | 1 | 1 | 1 | 0x1aa3070 getDataVersion |
| `rQuestList` | XFS | 15.117 | 479 | 479 | load 0x6b7c60 passes `version_0` (0x2595920, read at 0x6b7ca2); set at run time, no constant |
| `rQuestMarkerInfo` | QMI u16@4 | 1 | 1086 | 1086 | 0x6e26fa `cmp eax, 1` load |
| `rQuestSequenceList` | u32@0 | 256 | 1 | 1 | 0x1aa3600 getDataVersion |
| `rQuestTextData` | QTD u16@4 | 2 | 1355 | 1355 | 0x6b89ca `cmp eax, 2` load |
| `rRageTable` | u32@0 | 257 | 105 | 105 | 0x1a594f0 getDataVersion |
| `rReaction` | u32@0 | 13 | 25 | 25 | 0x1aa3db0 getDataVersion |
| `rRenderTargetTexture` | RTX u16@4 | 158 | 1773 | 1773 | 0x11ddbb0 `xor rsi, 9Eh` load |
| `rReplaceWardGmdList` | u32@0 | 1 | 1 | 1 | 0x1aa4a30 getDataVersion |
| `rRigidBody` | RBD | u32@4 0x77de39d8 | 83 | 83 | 0x1206e0a `cmp mHeader.Version, 77DE39D8h` loadCore |
| `rRoomWearParam` | u32@0 | 1 | 1 | 1 | 0x1aa4f60 getDataVersion |
| `rScenario` | XFS | 15.6 | 232 | 232 | 0x6f7f7b `mov edx, 6` load |
| `rScheduler` | SDL u16@4 | 22 | 2476 | 2476 | 0x11def21 `cmp eax, 16h` load |
| `rShakeCtrl` | u32@0 | 15 | 405 | 405 | 0x1aa54a0 getDataVersion |
| `rShlLimit` | u32@0 | 2 | 1 | 1 | 0x1aa5960 getDataVersion |
| `rShlParamList` | XFS | 15.31 | 329 | 329 | 0x6e57f0 `mov edx, 1Fh` load |
| `rShopGoods` | TBL u16@4 | 259 | 7 | 7 | 0x1ab10b0 getDataVersion |
| `rShotReqInfo` | u32@0 | 9 | 138 | 138 | 0x1ab15a0 getDataVersion |
| `rShotReqInfo2` | u32@0 | 9 | 27 | 27 | 0x1aa6310 getDataVersion |
| `rShrinkBlowValue` | u32@0 | 2 | 1 | 1 | 0x1a78630 getDataVersion |
| `rSituationMsgCtrl` | SMC u16@4 | 2 | 577 | 577 | 0x6bc2fa `cmp eax, 2` load |
| `rSky` | u32@0 | 542722899 | 64 | 64 | 0x11e07f1 `cmp r12d, 20594B53h` load (a magic, `SKY `; the version word is unmeasured) |
| `rSndPitchLimit` | u32@0 | 1 | 2 | 2 | 0x1aa6dd0 getDataVersion |
| `rSoundAreaInfo` | sar u16@4 | 15 | 596 | 596 | 0x6eb6b5 `cmp eax, 0Fh` load |
| `rSoundAttributeSe` | XFS | 15.3 | 2 | 2 | 0x6f8b4b `mov edx, 3` load |
| `rSoundBank` | SBKR u16@4 | 4 | 7175 | 7175 | 0xe45ad0 `cmp [rbp+var_10B4], 4` load |
| `rSoundBossBgm` | SBB u16@4 | 1 | 1 | 1 | 0x6ecb94 `cmp eax, 1` load |
| `rSoundCurveSet` | SCSR u16@4 | 2 | 1 | 1 | weak: 0x1370951 compares a List member with 2; class page NativeFileVersion 2 |
| `rSoundDirectionalSet` | SDSR u16@4 | 2 | 1 | 1 | weak: 0x11faa32 compares List.mPadding with 2; class page NativeFileVersion 2 |
| `rSoundEQ` | EQUR u16@4 | 1 | 1 | 1 | 0x1371337 `cmp eax, 1` load (a u8 version) |
| `rSoundHitInfo` | SHI u16@4 | 5 | 17 | 17 | 0x6ee3bb `cmp eax, 5` load |
| `rSoundMotionSe` | XFS | 15.9 | 483 | 483 | 0x6fb054 `mov edx, 9` load |
| `rSoundOptData` | u32@0 | 1 | 1 | 1 | 0x1aa72a0 getDataVersion |
| `rSoundParamOfs` | u32@0 | 2 | 1 | 1 | 0x1ab1c20 getDataVersion |
| `rSoundRequest` | SRQR u16@4 | 3 | 5811 | 5811 | 0x12008b0 `cmp dword ptr [rax+4], 3` load |
| `rSoundReverb` | REVR u16@4 | 1 | 354 | 354 | 0x1201a98 `cmp eax, 1` load |
| `rSoundSequenceSe` | XFS | 15.1 | 670 | 670 | 0x6fc340 `mov edx, 1` load |
| `rSoundStreamRequest` | STQR u16@4 | 2 | 1323 | 1323 | 0x12037d8 `cmp dword ptr [rcx+4], 2` load |
| `rSoundSubMixer` | SMXR u16@4 | 1 | 28 | 28 | 0x6ff0a6 `cmp [rbp+var_105C], 1` load |
| `rSoundSubMixerSet` | XFS | 15.1 | 1 | 1 | 0x6f0410 `mov edx, 1` load |
| **`rStageAdjoinList`** | SAL u16@4 | **3** | **8** | **8** | refused by 0x6f15aa `cmp eax, 4` (after `cmp eax, 4C4153h` at 0x6f1592); read by 02000004's load at 0x6A7C80 |
| `rStageAdjoinList` | SAL u16@4 | 4 | 289 | 289 | 0x6f15aa `cmp eax, 4` load: accepted |
| `rStageConnect` | scc u16@4 | 1 | 46 | 46 | 0x6be488 `cmp eax, 1` load |
| `rStageCustom` | sca u16@4 | 9 | 159 | 159 | 0x6f29b8 `cmp eax, 9` load |
| `rStageCustomParts` | scp u16@4 | 17 | 5 | 5 | 0x6f4d78 `cmp eax, 11h` load |
| `rStageCustomPartsEx` | scpx u16@4 | 5 | 154 | 154 | 0x6c13e8 `cmp eax, 5` load |
| `rStageInfo` | sti u16@4 | 81 | 293 | 293 | 0x7045e8 `cmp eax, 51h` load |
| `rStageJoint` | sja u16@4 | 19 | 8 | 8 | 0x6f7868 `cmp eax, 13h` load |
| `rStageList` | slt u16@4 | 34 | 1 | 1 | 0x6c2998 `cmp eax, 22h` load |
| `rStageMap` | u32@0 | 1 | 1 | 1 | 0x1aa89a0 getDataVersion |
| `rStageToSpot` | u32@0 | 0 | 1 | 1 | 0x1aa8f30 `xor eax, eax` getDataVersion |
| `rStaminaDecTbl` | sdt u16@4 | 5 | 11 | 11 | 0x707275 `cmp eax, 5` load |
| `rStarCatalog` | STAR u16@4 | 0 | 64 | 64 | 0x11e1043 `cmp [rbp+var_105C], 0` load |
| `rStartPos` | XFS | 15.2 | 289 | 289 | 0x707d0b `mov edx, 2` load |
| `rStartPosArea` | u32@0 | 0 | 1 | 1 | 0x1aa9400 `xor eax, eax` getDataVersion |
| `rStatusCheck` | u32@0 | 4 | 41 | 41 | 0x1aa98c0 getDataVersion |
| `rStatusGainTable` | u32@0 | 257 | 4 | 4 | 0x1ab4130 getDataVersion |
| `rSwingModel` | SWM u16@4 | 3805 | 206 | 206 | 0x11e1969 `cmp eax, 0EDDh` load |
| `rTargetCursorOffset` | u32@0 | 272 | 1 | 1 | 0x1ab9400 getDataVersion |
| `rTbl2ChatMacro` | u32@0 | 256 | 1 | 1 | 0x1ab4760 getDataVersion |
| `rTblMenuComm` | XFS | 15.3 | 3 | 3 | 0x70a44b `mov edx, 3` load |
| `rTblMenuOption` | XFS | 15.4 | 3 | 3 | 0x70b59b `mov edx, 4` load |
| `rTexDetailEdit` | XFS | 15.6 | 1 | 1 | 0x70d69b `mov edx, 6` load |
| `rTexture` | TEX u16@4 | 8349 (0x209d) | 81927 | 81927 | 0x11e1f7a `mov esi, 209Dh` load (the u32's high bits are attr/prebias/type: 4 values) |
| `rTutorialDialogMessage` | TDM u16@4 | 2 | 174 | 174 | 0x70df4a `cmp eax, 2` load |
| `rTutorialList` | TLT u16@4 | 5 | 1 | 1 | 0x70e83a `cmp eax, 5` load |
| `rTutorialQuestGroup` | TQG u16@4 | 1 | 1 | 1 | 0x70f3ad `cmp eax, 1` load |
| `rVfxLightInfluence` | u32@0 | 3 | 1 | 1 | 0x1ac39d0 getDataVersion |
| `rVibration` | VIB | u32@4 0x20110824 | 165 | 165 | 0x1205b97 `cmp …, 20110824h` load |
| `rWarpLocation` | u32@0 | 352 | 2 | 2 | 0x1ab7950 getDataVersion |
| `rWaypoint` | WPT u16@4 | 2 | 1 | 1 | 0x710b6a `cmp eax, 2` load |
| `rWaypoint2` | WP2 u16@4 | 1 | 1 | 1 | 0x71196a `cmp eax, 1` load |
| `rWeaponOffset` | u32@0 | 3 | 3 | 3 | 0x1ab8760 getDataVersion |
| `rWeaponResTable` | u32@0 | 9 | 2 | 2 | 0x1ab8ec0 getDataVersion |
| `rWeatherEffectParam` | wep u16@4 | 3 | 412 | 412 | 0x713631 `cmp eax, 3` load |
| `rWeatherFogInfo` | u32@0 | 3 | 182 | 182 | 0x1abae00 getDataVersion |
| `rWeatherInfoTbl` | u32@0 | 16 | 1 | 1 | 0x1aba170 getDataVersion |
| `rWeatherParamEfcInfo` | u32@0 | 1 | 65 | 65 | 0x1abab40 getDataVersion |
| `rWeatherParamInfoTbl` | u32@0 | 12 | 64 | 64 | 0x1aba550 getDataVersion |
| `rWeatherStageInfo` | WSI_ u16@4 | 7 | 299 | 299 | 0x715d73 `cmp eax, 7` load |
| `rWepCateResTbl` | u32@0 | 1 | 2 | 2 | 0x1abc320 getDataVersion |
| `rZone` | zon | u32@4 0x782a0684 | 3141 | 3141 | 0x1220099 `cmp eax, 782A0684h` load |
| `rkThinkData` | pen u16@4 | 20 | 381 | 381 | 0x691a47 `cmp eax, 14h` load |
| `rSoundSourceMSADPCM` | RIFF | none (1707 distinct RIFF sizes) | 90483 | 90483 | RIFF WAVE: no version word |

The `getDataVersion` rows are all `mov eax, N` with N equal to the word. The full instruction text is in `final/table2.md`.

## Per-version layout differences

- **rStageAdjoinList v3:** see the section above. This is the only (class, version) pair that is not season 2's.
- No other class has a second version in this client, so no other per-version layout is needed. The other PS4/PC differences in `resources/format-census.txt` are 32-bit layouts (pointer widths, record strides) under the same version word. They are not version variants.

## What stays `Unknown` (or is not cited)

1. **rLinkageEnemy** (`0x53dec7d3`, 3 entries in EM022000.arc, EM080400.arc and one more, magic `lae`, u32 at 0x4 = 1):
   - The season 2 ELF has no class for it (class page `rLinkageEnemy.md`).
   - The PC season 3 `.exe.c` names `rLinkageEnemy`, `rLinkageEnemyXml`, `rLinkageEnemy::cEmInfo` and `cEmParamInfo` (lines 174067 and 1394152). I did not locate its load in the box, so there is no layout source yet.
   - It is also absent from the explorer's `dti_table.rs`.
2. **rQuestList 15.117:** the files agree, but the 02020005 load passes the run-time global `version_0`, so no compare constant can be cited.
3. **Weak citations** (the automatic match is not clearly the version check, so check them by hand before relying on them): rGUIIconInfo, rMapSpotData, rMapSpotStageList, rSoundCurveSet, rSoundDirectionalSet, rStarCatalog (`cmp [rbp+var_105C], 0`: plausible) and rSky. For rSky, the match is its magic `SKY ` and the version word after it was not measured. Every one of these classes has a single word value in the census.

## Unverified

- The `MtDataReader` slot order in 02000004 and 01020003 is taken from 02020005's vtable, not read from those builds.
- The v3 adjoin's two u32s sit just before mPriority. Their names, and whether they are always zero, come from the harness (`stage_adjoin.rs`), not from this census.
- The 00020004 load address for rStageAdjoinList was not recorded. Its version compare (2) is at `.elf.c` line 3118651.
- The older builds' facts come from IDA 9.3's `.elf.c` dumps, which are leads. I did not open those databases.

## Files

- Scripts: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/census/` (Cargo.toml, Cargo.lock copied from the explorer, src/main.rs), `census.py`, `wide_words.py`, `table.py`.
- Raw outputs: `C:/ddon-dwarf-reconstructor-rust/target/scratch/versions-1/entries.tsv`, `final/census.tsv`, `final/multi.tsv`, `final/summary.txt`, `final/table2.md`, `ida_cites.tsv`, `wide_words.txt`.
- IDA private copy: `C:/ddon-dwarf-reconstructor-rust/target/ida/versions1/DDOORBIS.elf.i64` (read only; nothing renamed or saved by hand).
