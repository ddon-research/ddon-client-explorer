# Season 1 (`01010004`) vs Season 2 (`02030004`) Read-Only IDA Comparison

Read-only static comparison of every `cResource`-derived DTI class, `rArchive` container handling, normalized `load()` / `rTbl2::loadData` instruction hashes, and version words between:

- **Season 1 PC (`s1_pc`)**: `DDO_v1.1.0_unpacked.exe.i64` (input `final.exe`, `metapc`, 32-bit x86, image base `0x400000`, 101,352 functions).
- **Season 2 PC (`s2_pc`)**: `02030004.expanded.pe.i64` (input `02030004.expanded.pe`, `metapc`, 32-bit x86, image base `0x400000`, 127,870 functions).

Both databases were accessed exclusively via fresh private copies under `D:/ddon-client-explorer/target/ida/<name>/`, opened one at a time via headless `idalib` (`run_auto_analysis=False`, closed with `save=False`), never modified, and deleted immediately after extraction.

---

## 1. `rArchive` Container Check

| Field / Method | Season 1 (`01010004`) | Season 2 (`02030004`) | Status |
| --- | --- | --- | --- |
| `rArchive` `MtDTI` EA | `0x1c8eb08` (size `0x80`) | `0x1fb58e0` (size `0x80`) | Identical size |
| `rArchive` vtable EA | `0x1b384d8` | `0x1e69fe8` | — |
| `rArchive::load` (slot 10 / `+0x28`) | `0x10f9280` (448 insns, 80 blocks) | `0x128ffa0` (448 insns, 80 blocks) | **MATCH** (`mnem` hash eq, `sim=1.000`) |
| `rArchive::save` (slot 11 / `+0x2c`) | `0x464930` (stub `return 0`) | `0x46bb90` (stub `return 0`) | Identical |
| Accepted magics | `0x00435241` (`ARC\0`), `0x43435241` (`ARCC`), `0x53435241` (`ARCS`) | `0x00435241` (`ARC\0`), `0x43435241` (`ARCC`), `0x53435241` (`ARCS`) | **IDENTICAL** |
| `rArchive::DATA_VERSION` | `7` (`(_WORD)v51 != 7`) | `7` (`(_WORD)v51 != 7`) | **IDENTICAL** |
| `RESOURCE_INFO` record stride | `80` bytes (`0x50`), size mask `0x1FFFFFFF` | `80` bytes (`0x50`), size mask `0x1FFFFFFF` | **IDENTICAL** |
| `mpGetCipherKey` global callback | `dword_1C8EAE0` (setter `0x10f9d10`) | `dword_1FB58BC` (setter `0x1290a30`) | **IDENTICAL mechanism** |
| `CipherKey` property get/set | `0x1057d20` / `0x105e500` (`+17724`) | `0x11f13f0` / `0x11f7bd0` (`+17724`) | **IDENTICAL offset** |

Note: Both clients obtain the ARCC Blowfish key from the host callback registered via `mpGetCipherKey` (matching `Cipher::pc()` in `ddon-client`). No key string literal is embedded inside `final.exe`. `rArchive::load` instruction normalization differed only in operand encoding/relocated global references while mnemonic sequence, instruction count (448), basic block count (80), magic checks, `DATA_VERSION` (`7`), and `RESOURCE_INFO` stride (`0x50`) are identical.

---

## 2. `cResource` Derivative Enumeration Method

Both PC executables are 32-bit x86 MSVC binaries using identical MT Framework static registration:

- **DTI constructor (`MtDTI::MtDTI`):** `0xf96ca0` in S1 (5,557 `E8` call sites scanned; **5,551 parsed**, 6 failed, **0** failed calls referencing `cResource`), `0x112f000` in S2 (6,639 call sites scanned; **6,634 parsed**, 5 failed, **0** failed calls referencing `cResource`).
- **`cResource` root `MtDTI`:** `0x1c8dd64` in S1 (`sizeof = 0x68`), `0x1fb49a8` in S2 (`sizeof = 0x68`).
- **DTI ID hash:** `(~crc32(class_name)) & 0x7FFFFFFF` (JAMCRC 31-bit; verified against `rAreaInfo = 0x6ff78212`, `rNPCMotionSet = 0x0e0b53b4`).
- **Class vtable resolution:** Followed `MtDTI` vtable slot 1 (`newInstance`) and any constructor tailcall/call to locate `mov [this], offset class_vtable`.
- **`cResource` vtable slots (both builds):**
  - Slot 4 (`+0x10`): `getDTI()`
  - Slot 6 (`+0x18`): `getExt()` (returns `const char*`)
  - Slot 10 (`+0x28`): `load(MtStream*)`
  - Slot 11 (`+0x2c`): `save(MtStream*)`
  - Slot 14 (`+0x38`): `release()` / `clear()`
- **`rTbl2Base` extra vtable slots (both builds):**
  - Slot 15 (`+0x3c`): `loadData(MtDataReader&, T*)` (actual per-record deserialization)
  - Slot 19 (`+0x4c`): `getDataVersion()` (returns `u32` version word)
  - Slot 20 (`+0x50`): `loadCore(MtDataReader&)` (reads count, allocates array, loops calling slot 15)

Extraction coverage:
- **Season 1:** **349** `cResource`-derived classes (345 with class vtable, 342 with extension). Missing vtable: 4 abstract bases (`cResource`, `rConstraint`, `rMovie`, `rSoundSource`). Missing ext: `rSoundSourcePC`, `rTable`, `rTbl2Base`.
- **Season 2:** **387** `cResource`-derived classes (383 with class vtable, 379 with extension). Missing vtable: same 4 abstract bases. Missing ext: `rCraftRecipe` (stubbed in S2), `rSoundSourcePC`, `rTable`, `rTbl2Base`.

---

## 3. Normalized `load()` Comparison Methodology

Because some functions in unpacked `s1_pc` are not marked as IDA function chunks, instructions were decoded directly from raw executable bytes using `ida_ua.decode_insn` over a bounded CFG BFS (up to 600 instructions / 80 basic blocks) starting from each target entry EA:

1. **Primary unit:**
   - For `rTbl2Base` subclasses: compared **slot 15 (`loadData`)**, **slot 19 (`getDataVersion`)**, and **slot 20 (`loadCore`)** — because slot 10 (`rTbl2<T>::load`) is an identical 41-instruction generic wrapper across all `rTbl2Base` subclasses except `rEventParam`.
   - For all other classes: compared **slot 10 (`load`)**, plus any single primary helper when `load()` is `<= 20` instructions, plus a **1-hop callee sweep (`load_callees_info`)** for all non-`rTbl2Base` classes with `load() <= 60` instructions (which caught `rAreaInfo`'s helper change!).
2. **Relocation-normalized hash (`h_norm`):** SHA-256 over canonical mnemonic + register index + normalized operand kind (raw PE addresses zeroed to `ADDR`/`MEM`, relative branches to `BRANCH`, unnamed direct calls to `call:REL`, named calls kept, small displacements `[-0x1000, 0x1000]` and non-address immediate constants preserved).
3. **Mnemonic-only hash (`h_mnem`) & similarity ratio:** SHA-256 over canonical mnemonic sequence plus `difflib.SequenceMatcher` ratio over the first 120 mnemonics, plus instruction/block count deltas (`S1 -> S2`). This cleanly separates harmless MSVC codegen/operand shifts (`mnem` MATCH, `insns`/`bb` equal) from real layout changes.

**Note on `0x10` alignment pushes & `0x400000` overlap:** S2's `.text` segment overlaps the integer values of 3-character NUL-terminated ASCII magics (`ARI\0 = 0x495241`, `MFX\0 = 0x58464d`, `SPK\0 = 0x4b5053`, `nms\0 = 0x736d6e`), so those constants were verified directly via Hex-Rays decompilation. Similarly, S2 `cmp_imms` often includes `16` (`0x10` allocator alignment `push 16`), which is excluded when checking non-`rTbl2` version-word equality to avoid false positives.

---

## 4. Full Classification Matrix

### 4.1 Global Counts (Mutually Exclusive Over 341 Shared Classes)

| Category | Count | Meaning |
| --- | ---: | --- |
| Season 1 total `cResource`-derived classes | **349** | 345 concrete + 4 abstract bases |
| Season 2 total `cResource`-derived classes | **387** | 383 concrete + 4 abstract bases |
| **S1-only classes** | **8** | Removed in S2 (includes 5 of the 6 unregistered `rCraft*` classes) |
| **S2-only classes** | **46** | Added in S2 |
| **Shared classes** | **341** | Present in both S1 and S2 |
| &nbsp;&nbsp;• **Exact `h_norm` + version MATCH** | **125** | Proven byte-for-byte identical loader & version word |
| &nbsp;&nbsp;• **Same version, `h_mnem` MATCH (minor codegen/offset shift)** | **70** | Same insn count, same basic blocks, identical mnemonics (e.g., `rArchive`, `rShader2`, `rShaderPackage`, `rSound*`, `rTexture*`) |
| &nbsp;&nbsp;• **Different version, identical `h_norm` or `h_mnem` loader** | **106** | 28 exact `h_norm` + 78 `h_mnem` eq — version bump only (e.g., `rAreaMasterRankData`, `rCaughtInfoParam`, `rCollGeom`, `rOmParam`) |
| &nbsp;&nbsp;• **Different version + structural `load()`/`loadData()` diff** | **31** | Genuine version bump + layout change (mostly the 48 `carried` classes + `rEmResTable`, `rRegionBreakInfo`) |
| &nbsp;&nbsp;• **SAME version word, SILENT structural layout diff** | **2** | **`rAreaInfo` (v2)** and **`rNPCMotionSet` (v14)** — the exact 2 failing classes! |
| &nbsp;&nbsp;• **SAME version word, flagged structural diff (verify!)** | **2** | **`rMagicChantParam` (v17)** & **`rQuestList`** (details in §4.5) |
| &nbsp;&nbsp;• **Stubbed out in S2** | **1** | **`rCraftRecipe`** (`load()` returns `0` in S2) |
| &nbsp;&nbsp;• **Abstract base classes (no vtable / 0 insns)** | **4** | `cResource`, `rConstraint`, `rMovie`, `rSoundSource` |

**Summary:** **125** classes match exactly on both `h_norm` and version word, and another **70** have identical mnemonic sequences, instruction counts, basic-block counts, and version words (**195** total loaders unchanged in structure across S1→S2). Crucially, **across all 341 shared classes, the ONLY confirmed silent same-version-word layout breaks are `rAreaInfo` (v2) and `rNPCMotionSet` (v14)** — matching the live `01010004` `verify --entries` run 100% (`153,739 / 153,741` passed!).

---

### 4.2 The 2 Failing Classes (`rAreaInfo`, `rNPCMotionSet`) — Exact Layout Diffs

| Class | Ext | Magic | Version (S1 → S2) | `sizeof` (S1 → S2) | `load()` EAs (S1 / S2) | Exact Layout Diff |
| --- | --- | --- | --- | --- | --- | --- |
| `rAreaInfo` | `ari` | `ARI\0` (`0x00495241`) | **`2 → 2` (SAME!)** | `0x80 → 0x80` | `0x7ed440` / `0x906200` (helpers `0x7ed070` / `0x905d10`) | In S1, `rAreaInfo::cAreaInfo` is 8 bytes (vtable + `mAreaId: u32`) and `sub_7ED070` reads **only `mAreaId: u32`** per entry (4 B/entry). In S2, `cAreaInfo` is 16 bytes and `sub_905D10` reads **`mAreaId: u32`, `mPosX: i32`, `mPosY: i32`** (12 B/entry). Confirmed by S1 `rAreaInfo::save` (`0x7ed570`). |
| `rNPCMotionSet` | `nms` | `nms\0` (`0x00736d6e`) | **`14 → 14` (SAME!)** | **`0xA0 → 0xA8`** (+8 B) | `0x83f620` / `0x95de80` (saves `0x83fad0` / `0x95e330`) | In S1, `rNPCMotionSet` has **7 types** (`while ( v3 < 7 )`, 7 `mpArray` ptrs at `+0x68..+0x80`, 7 counts at `+0x84..+0x9c`). In S2, it has **8 types** (`while ( v3 < 8 )`). `InfoBinary` (20 B) and `MotDataBinary` (20 B) record formats and fields are **identical** in both S1 and S2! |

---

### 4.3 The 6 Unregistered `rCraft*` Classes

Five of the six were removed before Season 2 (`02030004`); the sixth (`rCraftRecipe`) still exists as an empty stub in S2 (`getExt() = nullptr`, `load() = return 0`).

| DTI ID | Class | Ext | Parent | Version / Magic | S1 `load` / `slot 15` EA | S1 Field Layout (verified from `loadData` / `save`) |
| --- | --- | --- | --- | --- | --- | --- |
| `767645be` | `rCraftArmQualityParam` | `cqa` | `rTbl2Base` | `ver = 3` | `0x801fa0` / `0x802070` (46i) | 5 × `u32` (`+4..+20`) + 1 × `u8` (`+24`) = 21 B/record (struct size `28` B) |
| `5810d1f1` | `rCraftRecipe` | `rcp` | `cResource` | `RCP\0` (`0x00504352`), `ver = 6` | `0x8079b0` (save `0x807c10`) | Stubbed in S2 (`0x91d890`: `return 0`). In S1: magic `u32`, version `6` (`u32`), `count: u32`, per record (struct `64` B): `u32 (+4)`, `u32 (+8)`, `u32 (+12)`, `u8 (+16)`, `u32 (+20)`, `f32/u32 (+24)`, `u32 (+28)`, `u32 (+32)`, `sub_count: u32 (+40)`, then `sub_count` × (`u32 (+4)`, `u32 (+8)`, `u8 (+12)`). |
| `4bb8a7c5` | `rCraftSkillBurst` | `ckb` | `rTbl2Base` | `ver = 2` | `0x8082c0` / `0x808390` (32i) | 1 × `u32` (`+4`) + 4 × `f32` (`+8..+20`) = 20 B/record |
| `3fd51519` | `rCraftSkillGain` | `ckg` | `rTbl2Base` | `ver = 2` | `0x808fa0` / `0x809070` (20i) | 3 × `u32` (`+4..+12`) = 12 B/record |
| `46ece09c` | `rCraftSkillStr` | `ckst` | `rTbl2Base` | `ver = 4` | `0x809b30` / `0x809c00` (24i) | 4 × `u32` (`+4..+16`) = 16 B/record |
| `60ba5e0b` | `rCraftWepQualityParam` | `cqw` | `rTbl2Base` | `ver = 2` | `0x804100` / `0x8041d0` (66i) | 10 × `u32` (`+4..+40`) + 1 × `u8` (`+44`) = 41 B/record |

Note: In `rCraftRecipe::save` (`0x807c10`), writer vtable `+8` is `writeU32`/`writeF32`, `+20` is `writeU32` (used for magic `5260114`, version `6`, and `+32`). Verify exact field signedness/float types from `0x8079b0` when adding the Wave 2 schema.

---

### 4.4 All 48 `carried` Classes

| Class | DTI ID | Ext | Kind | Version (S1 → S2) | Insns (S1 → S2) | Blocks (S1 → S2) | Sim | Status | Notes |
| --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | --- |
| `rAIPawnAutoWordTbl` | `17cc6507` | `paw` | rTbl2 | `3 → 4` | 35 → 46 | 3 → 5 | 0.864 | **VER+LAYOUT_DIFF** |  |
| `rAIPawnEmParam` | `7eec78aa` | `pep` | rTbl2 | `12 → 15` | 100 → 106 | 8 → 9 | 0.903 | **VER+LAYOUT_DIFF** |  |
| `rAIPawnOrder` | `3edae6e3` | `pao` | rTbl2 | `13 → 15` | 51 → 55 | 1 → 1 | 0.962 | **VER+LAYOUT_DIFF** |  |
| `rAreaMasterRankData` | `6fce0d46` | `amr` | rTbl2 | `2 → 4` | 34 → 34 | 4 → 4 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rAreaMasterSpotData` | `4b214954` | `ams` | rTbl2 | `6 → 7` | 96 → 111 | 12 → 16 | 0.928 | **VER+LAYOUT_DIFF** |  |
| `rAreaMasterSpotDetailData` | `24edcc30` | `amsd` | rTbl2 | `3 → 4` | 21 → 21 | 1 → 1 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rAttackParam` | `6e45fabb` | `atk` | rTbl2 | `105 → 110` | 573 → 600 | 17 → 75 | 0.675 | **VER+LAYOUT_DIFF** |  |
| `rCatchInfoParam` | `418c2ff7` | `cip` | rTbl2 | `17 → 18` | 102 → 102 | 17 → 17 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rCaughtInfoParam` | `6aff2211` | `caip` | custom | `13 → 15` | 41 → 41 | 3 → 3 | 1.000 | **VER_ONLY (h_norm eq)** | `cResource` direct `rTbl2`-style loader: `slot 19` (`getDataVersion()`) `13 -> 15`; `slot 15` (`loadData`) `42 -> 42` insns (`norm` MATCH). |
| `rCharParamEnemy` | `03c9db4e` | `cpe` | custom | `1,3,80 → 1,10,16,80` | 491 → 540 | 63 → 67 | 1.000 | **VER+LAYOUT_DIFF** |  |
| `rChildRegionStatusParam` | `4083fa81` | `crs` | rTbl2 | `50 → 65` | 208 → 279 | 27 → 39 | 0.817 | **VER+LAYOUT_DIFF** |  |
| `rChildRegionStatusParamList` | `4e7a257a` | `rsl` | rTbl2 | `50 → 65` | 56 → 51 | 6 → 6 | 0.916 | **VER+LAYOUT_DIFF** |  |
| `rDmJobAdjParam` | `18aaf296` | `dja` | rTbl2 | `7 → 9` | 82 → 87 | 1 → 1 | 0.970 | **VER+LAYOUT_DIFF** |  |
| `rDmLvPawnAdjParam` | `0e17edeb` | `cdl_pawn` | rTbl2 | `1 → 2` | 17 → 22 | 1 → 1 | 0.872 | **VER+LAYOUT_DIFF** |  |
| `rEffectProvider` | `12191ba1` | `epv` | custom | `1,8,16,68 → 1,8,16,20` | 590 → 600 | 80 → 80 | 0.933 | **VER+LAYOUT_DIFF** |  |
| `rEmBaseInfoSv` | `48c6b0f2` | `ebi_sv` | rTbl2 | `3 → 8` | 16 → 16 | 1 → 1 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rEmLvUpParam` | `44121bd3` | `lup` | rTbl2 | `6 → 7` | 107 → 107 | 3 → 3 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rEmWorkRateTable` | `599e3aea` | `ewk` | rTbl2 | `257 → 258` | 17 → 17 | 1 → 1 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rEventParam` | `3934a1ba` | `evp` | rTbl2 | `9 → 18` | 136 → 150 | 19 → 19 | 0.883 | **VER+LAYOUT_DIFF** | Only `rTbl2Base` subclass overriding `load()` (`77 -> 68` insns); `getDataVersion()` `9 -> 18`. |
| `rFieldMapData` | `34ff7212` | `fmd` | custom | `9 → 16,18` | 77 → 72 | 12 → 11 | 0.966 | **VER+LAYOUT_DIFF** |  |
| `rGUIMapSetting` | `2dcfba48` | `gmp` | custom | `4 → 6` | 82 → 112 | 4 → 8 | 0.845 | **VER+LAYOUT_DIFF** |  |
| `rHumanEnemyParam` | `49da82ca` | `hmeparam` | rTbl2 | `9 → 10` | 479 → 479 | 80 → 80 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rItemList` | `157388d3` | `ipa` | custom | `47 → 16,58` | 74 → 209 | 11 → 22 | 0.402 | **VER+LAYOUT_DIFF** |  |
| `rJobBaseParam` | `2ccce2fb` | `jobbase` | rTbl2 | `262 → 263` | 569 → 569 | 80 → 80 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rJumpParamTbl` | `00d156c3` | `jmp` | rTbl2 | `1 → 3` | 38 → 8 | 3 → 3 | 0.348 | **VER+LAYOUT_DIFF** |  |
| `rKeyCustomParam` | `763b5c41` | `kcp` | rTbl2 | `11 → 21` | 154 → 48 | 33 → 1 | 0.405 | **VER+LAYOUT_DIFF** |  |
| `rLayout` | `15302ef4` | `lot` | custom | `82 → 16,88,117,180` | 320 → 314 | 19 → 18 | 0.792 | **VER+LAYOUT_DIFF** |  |
| `rLayoutGroupParamList` | `2a37242d` | `gpl` | custom | `51 → 16,36,64,108` | 293 → 259 | 46 → 39 | 0.900 | **VER+LAYOUT_DIFF** |  |
| `rLocationData` | `68bfa317` | `lcd` | custom | `5 → 16` | 88 → 84 | 11 → 10 | 0.977 | **VER+LAYOUT_DIFF** |  |
| `rNpcLedgerList` | `19054795` | `nll` | custom | `1,4 → 1,3,6,16` | 139 → 139 | 23 → 23 | 1.000 | **VER_ONLY (h_mnem eq)** |  |
| `rObjCollision` | `199c56c0` | `col` | custom | `105 → 16,110,112,144` | 152 → 152 | 28 → 28 | 1.000 | **VER_ONLY (h_mnem eq)** |  |
| `rOcdImmuneParamRes` | `3c987d87` | `oIp` | rTbl2 | `18 → 23` | 21 → 21 | 1 → 1 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rOcdPriorityParam` | `2c526da6` | `opp` | rTbl2 | `18 → 23` | 145 → 167 | 33 → 39 | 1.000 | **VER+LAYOUT_DIFF** |  |
| `rOcdStatusParamRes` | `7f9fe4e7` | `osp` | rTbl2 | `18 → 23` | 76 → 101 | 9 → 9 | 0.859 | **VER+LAYOUT_DIFF** |  |
| `rOmParam` | `51980bff` | `omp` | rTable | `54 → 56` | 87 → 87 | 13 → 13 | 1.000 | **VER_ONLY (h_mnem eq)** | `rTable` subclass: `slot 19` (`getDataVersion()`) `54 -> 56`; `load()` `87 -> 87` insns (`mnem` MATCH). |
| `rParentRegionStatusParam` | `25f75acf` | `prs` | rTbl2 | `50 → 65` | 164 → 194 | 9 → 13 | 0.792 | **VER+LAYOUT_DIFF** |  |
| `rPawnAIAction` | `42307d4f` | `paa` | rTbl2 | `52 → 68` | 5 → 5 | 1 → 1 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rPriorityThink` | `1f296ec9` | `ptk` | rTbl2 | `40 → 47` | 45 → 45 | 1 → 1 | 1.000 | **VER_ONLY (h_norm eq)** |  |
| `rSoundAreaInfo` | `2243c1dc` | `sar` | custom | `11,32 → 1,15,32,64` | 296 → 334 | 34 → 41 | 0.775 | **VER+LAYOUT_DIFF** |  |
| `rStageAdjoinList` | `09ec0f2e` | `sal` | custom | `2 → 4` | 92 → 49 | 10 → 4 | 0.582 | **VER+LAYOUT_DIFF** | Also showed hidden helper callee diff (`0 -> 4` callees); version `2 -> 4`. |
| `rStageCustom` | `59f75535` | `sca` | custom | `7 → 9,16` | 119 → 87 | 21 → 14 | 0.757 | **VER+LAYOUT_DIFF** |  |
| `rStageCustomParts` | `204334c9` | `scp` | custom | `16 → 16,17,64` | 122 → 122 | 17 → 17 | 1.000 | **VER_ONLY (h_mnem eq)** | Version `16 -> 17` (`16` in S2 `cmp_imms` includes `0x10` alignment push); `122 -> 122` insns (`mnem` MATCH). |
| `rStageInfo` | `2e11e10e` | `sti` | custom | `74 → 1,64,81` | 600 → 600 | 48 → 48 | 1.000 | **VER_ONLY (h_mnem eq)** |  |
| `rStageJoint` | `5d25e20a` | `sja` | custom | `13 → 16,19` | 81 → 83 | 12 → 11 | 0.939 | **VER+LAYOUT_DIFF** |  |
| `rStageList` | `21502841` | `slt` | custom | `26 → 16,34` | 80 → 101 | 12 → 15 | 0.785 | **VER+LAYOUT_DIFF** |  |
| `rTutorialList` | `4cdcd5b5` | `tlt` | custom | `3 → 5` | 40 → 40 | 4 → 4 | 1.000 | **VER_ONLY (h_mnem eq)** |  |
| `rWarpLocation` | `334f284d` | `wal` | rTbl2 | `304 → 352` | 32 → 58 | 1 → 4 | 0.689 | **VER+LAYOUT_DIFF** |  |
| `rZone` | `1b520b68` | `zon` | custom | `- → 4,12,200` | 211 → 211 | 32 → 32 | 1.000 | **VER_ONLY (h_mnem eq)** | Load `211 -> 211` insns (`mnem` MATCH); `4,12,200` in S2 `cmp_imms` includes alignment/flag constants (check live file version). |

All 48 `carried` classes have genuine version-word bumps between S1 and S2 (zero silent same-version breaks among them!). Notice **19** of them (`rAreaMasterRankData`, `rAreaMasterSpotDetailData`, `rCatchInfoParam`, `rCaughtInfoParam`, `rEmBaseInfoSv`, `rEmLvUpParam`, `rEmWorkRateTable`, `rHumanEnemyParam`, `rJobBaseParam`, `rNpcLedgerList`, `rObjCollision`, `rOcdImmuneParamRes`, `rOmParam`, `rPawnAIAction`, `rPriorityThink`, `rStageCustomParts`, `rStageInfo`, `rTutorialList`, `rZone`) have identical `h_norm` or `h_mnem` loader code despite the bumped version word.

---

### 4.5 Other Non-`carried` Shared Classes With Version Mismatch or Hash Diff

> **Reading note:** For non-`rTbl2` classes without an explicit `getDataVersion()` virtual (`slot 19`), `- → N` with `insns`/`blocks` identical and `sim = 1.000` reflects a small immediate operand (`push` / `cmp` constant) detected on one side only rather than a version bump. **Genuine non-`carried` version/layout differences** are: `rCollGeom`/`rCollIndex`/`rCollNode` (`105 → 110`, identical `slot 15`), `rEmCategory` (`5 → 10`, identical `slot 15`), `rEmResTable` (`149 → 275`, `24 → 92` insns), `rRegionBreakInfo` (`1 → 2`, `7 → 20` insns), `rMagicChantParam` (`17 → 17`, flagged `348 → 361` insns), `rAchievement`/`rAchievementHeader` (S1 `slot 19` not scanned; identical `slot 15`), and `rQuestList` (`22 → 23` insns, generic XML loader).

| Class | DTI ID | Ext | Kind | Version (S1 → S2) | Insns (S1 → S2) | Blocks (S1 → S2) | Sim | Category | Notes |
| --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | --- |
| `rAI` | `31a91da3` | `ais` | custom | `- → 1` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAIConditionTree` | `785e6622` | `cdt` | custom | `- → 2` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAIDynamicLayout` | `7bbf5cb0` | `dpth` | custom | `1 → 1,3,16,80` | 120 → 120 | 16 → 16 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAIFSM` | `66b45610` | `fsm` | custom | `- → 2` | 28 → 28 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAIFSMList` | `59ee2276` | `fsl` | custom | `- → 2` | 28 → 28 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAIWayPoint` | `5f36b659` | `way` | custom | `1,2,37 → 1,2,3,16` | 543 → 543 | 80 → 80 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAIWayPointGraph` | `25fa21cb` | `gway` | custom | `16 → 1,16,60,144` | 213 → 213 | 39 → 39 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAbilityList` | `46eafaf7` | `abl` | custom | `8 → 4,8` | 94 → 94 | 10 → 10 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rAchievement` | `37336731` | `acv` | rTbl2 | `? → 2` | 53 → 53 | 8 → 8 | 1.000 | `diff_ver_same_load` | S1 `slot 19` not extracted by `extra_slots` scan; S2 `getDataVersion() = 2`; `slot 15` `53 -> 53` insns (`h_norm` MATCH). |
| `rAchievementHeader` | `7f92d75b` | `ach` | rTbl2 | `? → 3` | 7 → 7 | 1 → 1 | 1.000 | `diff_ver_same_load` | S1 `slot 19` not extracted by `extra_slots` scan; S2 `getDataVersion() = 3`; `slot 15` `7 -> 7` insns (`h_norm` MATCH). |
| `rAreaHitShape` | `754b82b4` | `ahs` | custom | `- → 3` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rBowActParamList` | `5b334013` | `bap` | custom | `- → 20` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rCameraParamList` | `12c3bfa7` | `cpl` | custom | `- → 1,6` | 55 → 55 | 13 → 13 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rCameraQuakeList` | `3a947ac1` | `cql` | custom | `- → 1` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rCloud` | `3d683c5b` | `cld` | custom | `2 → 1,2,4,32` | 202 → 202 | 20 → 20 | 1.000 | `diff_ver_same_load` |  |
| `rCnsIK` | `5a7fea62` | `ik` | custom | `- → 4` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rCnsLookAt` | `6b02a7af` | `lat` | custom | `- → 8,16` | 48 → 48 | 4 → 4 | 1.000 | `diff_ver_same_load` |  |
| `rCnsLookAtEyeball` | `70fe7e25` | `eye` | custom | `- → 4,8,12` | 83 → 83 | 4 → 4 | 1.000 | `diff_ver_same_load` |  |
| `rCnsParent` | `1ad7410b` | `par` | custom | `- → 4,8` | 48 → 48 | 4 → 4 | 1.000 | `diff_ver_same_load` |  |
| `rCnsParentN` | `062c625e` | `pan` | custom | `- → 8,16` | 65 → 65 | 6 → 6 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rCnsRotateLimit` | `15b493a9` | `lim` | custom | `- → 8,28` | 48 → 48 | 4 → 4 | 1.000 | `diff_ver_same_load` |  |
| `rCnsScaleNormalize` | `4868dccc` | `scl` | custom | `- → 4,8` | 48 → 48 | 4 → 4 | 1.000 | `diff_ver_same_load` |  |
| `rCnsTinyChain` | `535d969f` | `ctc` | custom | `22 → 4,8,16,22` | 96 → 96 | 11 → 11 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rCnsTinyIK` | `526665b7` | `tik` | custom | `- → 1` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rCollGeom` | `2702afaf` | `coll_geom` | rTbl2 | `105 → 110` | 205 → 205 | 28 → 28 | 1.000 | `diff_ver_same_load` | `rTbl2Base` version `105 -> 110`, identical `slot 15` (`205 -> 205` insns, `h_norm` MATCH). |
| `rCollIndex` | `34ad1951` | `coll_idx` | rTbl2 | `105 → 110` | 43 → 43 | 4 → 4 | 1.000 | `diff_ver_same_load` | `rTbl2Base` version `105 -> 110`, identical `slot 15` (`43 -> 43` insns, `h_norm` MATCH). |
| `rCollNode` | `3ab2340a` | `coll_node` | rTbl2 | `105 → 110` | 75 → 75 | 10 → 10 | 1.000 | `diff_ver_same_load` | `rTbl2Base` version `105 -> 110`, identical `slot 15` (`75 -> 75` insns, `h_norm` MATCH). |
| `rCollisionHeightField` | `6158a4a8` | `sbch` | custom | `- → 4,16` | 127 → 127 | 17 → 17 | 1.000 | `diff_ver_same_load` |  |
| `rDDOBenchmark` | `4392148e` | `bmk` | custom | `- → 1,16,64` | 93 → 93 | 12 → 12 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rDeformWeightMap` | `69a5c538` | `dwm` | custom | `53 → 1,2,3,4` | 600 → 600 | 41 → 41 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rDynamicSbc` | `75967ad6` | `dsc` | custom | `- → 4,16` | 225 → 225 | 7 → 7 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rEmCategory` | `7d91abc8` | `ecg` | rTbl2 | `5 → 10` | 37 → 37 | 7 → 7 | 1.000 | `diff_ver_mnem_eq_load` | `rTbl2Base` version `5 -> 10`, identical `slot 15` (`37 -> 37` insns, `h_mnem` MATCH). |
| `rEmMsgTable` | `6caa7a01` | `emt` | custom | `- → 12,16` | 79 → 79 | 12 → 12 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rEmResTable` | `5578b0ff` | `ert` | rTbl2 | `149 → 275` | 24 → 92 | 1 → 16 | 0.397 | `diff_ver_struct_diff` | `rTbl2Base` genuine bump `149 -> 275`, `slot 15` expanded `24 -> 92` insns (`1 -> 16` blocks). |
| `rFacialAnimation` | `07b8bcde` | `fca` | custom | `- → 12,16,60` | 160 → 160 | 26 → 26 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGUIFont` | `2d462600` | `gfd` | custom | `1,8,24,43 → 1,8,16,24` | 427 → 427 | 41 → 41 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGUIIconInfo` | `07f768af` | `gii` | custom | `- → 8,16` | 159 → 159 | 21 → 21 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGeometry2` | `5175c242` | `geo2` | custom | `- → 4` | 54 → 54 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGeometry2Group` | `5e4def9d` | `geog` | custom | `- → 4` | 68 → 68 | 11 → 11 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGeometry3` | `2672f2d4` | `geo3` | custom | `- → 4` | 46 → 46 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGrass` | `2739b57c` | `grs` | custom | `- → 1,3,4,8` | 260 → 260 | 28 → 28 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGrass2` | `11c35522` | `gr2` | custom | `- → 1,16,64` | 247 → 247 | 27 → 27 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rGrass2Setting` | `628dfb41` | `gr2s` | custom | `8,10 → 4,8,10` | 51 → 51 | 6 → 6 | 1.000 | `diff_ver_same_load` |  |
| `rGrassWind` | `0437bcf2` | `grw` | custom | `- → 1,4,8,16` | 110 → 110 | 12 → 12 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rISC` | `1e85e006` | `isc` | custom | `1 → 1,64,80` | 62 → 62 | 4 → 4 | 1.000 | `diff_ver_same_load` |  |
| `rImplicitSurface` | `7c832b6a` | `is` | custom | `- → 3,16,36` | 171 → 171 | 14 → 14 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rIniLocal` | `0936e01f` | `ini` | custom | `9,10,13,32 → 9,10,13,16` | 275 → 275 | 80 → 80 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rLayoutGroupParam` | `563a6c74` | `lgp` | custom | `- → 1,64` | 28 → 28 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rLineBuilder` | `35a73f2b` | `mlb` | custom | `- → 1` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rLoadingParam` | `41094081` | `ldp` | custom | `- → 4` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rMagicChantParam` | `05bcdc9d` | `chant` | rTbl2 | `17 → 17` | 348 → 361 | 43 → 43 | 0.908 | `same_ver_struct_diff` | **FLAGGED (same ver 17):** `slot 15` `348 -> 361` insns (`43 -> 43` blocks, `sim=0.908`). S2 has two extra `movss/push/mov/movss/call` setter sequences (`sub_9536C0`, `sub_953690`) instead of inline/different helper — verify against live S1 `.chant` bytes before widening. |
| `rMagicCommandList` | `5a64b2bf` | `mgcc` | custom | `- → 1,16,64` | 113 → 113 | 12 → 12 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rMaterial` | `2749c8a8` | `mrl` | custom | `34 → 1,16,34,80` | 149 → 149 | 22 → 22 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rModel` | `58a15856` | `mod` | custom | `63 → 3,16,36,63` | 516 → 516 | 43 → 43 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rMotionList` | `76820d81` | `lmt` | custom | `1,2,9,67 → 1,2,9,16` | 158 → 158 | 37 → 37 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rNulls` | `727c7279` | `nls` | custom | `5 → 5,12,16` | 49 → 49 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rOccluder` | `6a5cdd23` | `occ` | custom | `- → 1,3,4,8` | 114 → 114 | 18 → 18 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rOccluderEx` | `151b711a` | `oce` | custom | `- → 1` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rOutlineParamList` | `069a1911` | `olp` | custom | `- → 1` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rQuestList` | `7284daf5` | `qst` | custom | `- → -` | 22 → 23 | 1 → 1 | 0.933 | `same_ver_struct_diff` | XML resource calling generic `sub_11BCA60(a2, dword_1F68938, this, 0)` (version global `0` in S2); `22 -> 23` insns. |
| `rRegionBreakInfo` | `0fb04f6d` | `erb` | rTbl2 | `1 → 2` | 7 → 20 | 1 → 1 | 0.519 | `diff_ver_struct_diff` | `rTbl2Base` genuine bump `1 -> 2`, `slot 15` expanded `7 -> 20` insns. |
| `rScenario` | `65b275e5` | `sce` | custom | `- → 6` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSceneTexture` | `4323d83a` | `stex` | custom | `- → 1` | 74 → 74 | 6 → 6 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rScheduler` | `4c0db839` | `sdl` | custom | `13,14,15,22 → 1,13,14,15` | 148 → 148 | 29 → 29 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rShlParamList` | `325aaca5` | `shl` | custom | `- → 31` | 27 → 27 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSky` | `5ea7a3e9` | `sky` | custom | `6 → 1,6,16,64` | 160 → 160 | 7 → 7 | 1.000 | `diff_ver_same_load` |  |
| `rSoundAttributeSe` | `07437cce` | `aser` | custom | `- → 3` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundBank` | `15d782fb` | `sbkr` | custom | `4 → 1,4,12,16` | 148 → 148 | 17 → 17 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundEQ` | `2b40ae8f` | `equr` | custom | `1 → 1,16,72` | 136 → 136 | 19 → 19 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundMotionSe` | `4ca26828` | `mser` | custom | `- → 9` | 28 → 28 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundPhysicsJoint` | `31edc625` | `spjr` | custom | `- → 1` | 27 → 27 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundPhysicsList` | `6fe1ea15` | `splr` | custom | `- → 1,16` | 71 → 71 | 10 → 10 | 1.000 | `diff_ver_same_load` |  |
| `rSoundPhysicsRigidBody` | `1eb3767c` | `sprr` | custom | `- → 1` | 27 → 27 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundPhysicsSoftBody` | `7bec319a` | `spsr` | custom | `- → 1` | 39 → 39 | 7 → 7 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundReverb` | `232e228c` | `revr` | custom | `1 → 1,16,68` | 126 → 126 | 17 → 17 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundSimpleCurve` | `49b5a885` | `sscr` | custom | `- → 1` | 27 → 27 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundSourceMSADPCM` | `724df879` | `xsew` | custom | `- → 1,16` | 144 → 144 | 19 → 19 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundSourceOggVorbis` | `255d51cd` | `sngw` | custom | `- → 1,16` | 144 → 144 | 19 → 19 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundSourcePC` | `465cb860` | `-` | custom | `- → 1,16` | 144 → 144 | 19 → 19 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundStreamRequest` | `167dbbff` | `stqr` | custom | `2 → 2,16,52` | 323 → 323 | 63 → 63 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundSubMixer` | `30fc745f` | `smxr` | custom | `1 → 1,4,8,16` | 210 → 210 | 35 → 35 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSoundSubMixerSet` | `39a0d1d6` | `sms` | custom | `- → 1` | 26 → 26 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rStaminaDecTbl` | `0f985e6b` | `sdt` | custom | `5 → 1,5,16,40` | 92 → 92 | 14 → 14 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rStarCatalog` | `3e356f93` | `stc` | custom | `- → 12,16` | 57 → 57 | 4 → 4 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rStartPos` | `671f21da` | `stp` | custom | `- → 2` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rSwingModel` | `257d2f7c` | `swm` | custom | `- → 1,3,4,8` | 160 → 160 | 15 → 15 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rTblMenuComm` | `2ad9e88a` | `tmc` | custom | `- → 3` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rTblMenuOption` | `18b8fb84` | `tmo` | custom | `- → 4` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rTexDetailEdit` | `6f62d575` | `tde` | custom | `- → 6` | 22 → 22 | 1 → 1 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `rWeatherEffectParam` | `6186627d` | `wep` | custom | `3 → 1,3,16` | 179 → 179 | 21 → 21 | 1.000 | `diff_ver_mnem_eq_load` |  |
| `uSoundSubMixer::CurrentSubMixer` | `5a11b83a` | `smxr` | custom | `1 → 1,4,8,16` | 210 → 210 | 35 → 35 | 1.000 | `diff_ver_mnem_eq_load` |  |

#### Hidden 1-Hop Callee Sweep (`load_callees_info`, non-`rTbl2Base` with `load() <= 60` insns)
Only 4 classes across the entire binary had a differing direct callee inside `load()`:
- `rAreaInfo` (`.ari`): **Real format diff** (`sub_7ED070` 98i → `sub_905D10` 106i, `sim=0.912`).
- `rStageAdjoinList` (`.sal`): **Real version/format diff** (`2 → 4`, in `carried` list).
- `rCameraParamList` (`.cpl`): Both call generic XML loader `sub_11BCA60(..., 6, ...)`; callee delta is in `sResourceManager::get` (`0x9b1430`), **not** wire layout.
- `rLayoutGroupParam` (`.lgp`): Both call generic XML loader `sub_11BCA60(..., 64, ...)`; callee delta is in post-load flag setter (`0x94e520`), **not** wire layout.

---

### 4.6 Spotlight: `rShader2`, `rShaderPackage`, and `rTbl2`

| Class | Ext | Header Check (S1) | Header Check (S2) | `load()` Insns / Blocks | Status |
| --- | --- | --- | --- | --- | --- |
| `rShader2` | `mfx` | magic `0x0058464D` (`MFX\0`), word `+4 == 16437` (`0x4035`), ver `+6 == 33` (`0x21`) | **IDENTICAL** | `122 / 27` → `122 / 27` | **`mnem` MATCH (`sim=1.000`)** |
| `rShaderPackage` | `spkg` | 36-byte header, magic `0x004B5053` (`SPK\0`), platform word, ver `+12 == 36` (`0x24`) | **IDENTICAL** | `330 / 55` → `330 / 55` | **`mnem` MATCH (`sim=1.000`)** |
| `rTbl2<T>::load` | — | Generic 41-insn wrapper (reads `u32` ver, compares `vtable[19]()`, calls `vtable[20]()`) | **IDENTICAL** (`h_mnem = 7676e5ef9b980026`) | `41` → `41` (149/150 shared subclasses; only `rEventParam` overrides: `77 → 68`) | **IDENTICAL** |

All **150 shared `rTbl2Base` subclasses**:
- **101** exact `h_norm` + `getDataVersion()` match
- **13** same `getDataVersion()` + `h_mnem` match (minor offset/codegen shift)
- **35** different `getDataVersion()` (includes `rEmResTable`, `rRegionBreakInfo`, `rCollGeom`/`rCollIndex`/`rCollNode`, `rEmCategory`, `rAchievement`/`rAchievementHeader`, and `rTbl2Base` entries in the 48 `carried` list)
- **1** same `getDataVersion()` with structural diff (`rMagicChantParam` v17, flagged above)

---

### 4.7 S1-Only Classes (8 Total)

| DTI ID | Class | Ext | Parent | `sizeof` | `load()` EA | Version |
| --- | --- | --- | --- | ---: | --- | --- |
| `767645be` | `rCraftArmQualityParam` | `cqa` | `rTbl2Base` | `0x70` | `0x801fa0` | `3` |
| `4bb8a7c5` | `rCraftSkillBurst` | `ckb` | `rTbl2Base` | `0x70` | `0x8082c0` | `2` |
| `3fd51519` | `rCraftSkillGain` | `ckg` | `rTbl2Base` | `0x70` | `0x808fa0` | `2` |
| `46ece09c` | `rCraftSkillStr` | `ckst` | `rTbl2Base` | `0x70` | `0x809b30` | `4` |
| `60ba5e0b` | `rCraftWepQualityParam` | `cqw` | `rTbl2Base` | `0x70` | `0x804100` | `2` |
| `02ed486c` | `rDDOProjectionTexture` | `dpt` | `cResource` | `0x100` | `0x8060f0` | `-` |
| `0d2c023b` | `rLandmark` | `lnd` | `cResource` | `0x70` | `0x82b0c0` | `-` |
| `6e402c69` | `rSoundSubMixerXml` | `smxr.xml` | `rSoundSubMixer` | `0x150` | `0x871350` | `-` |

### 4.8 S2-Only Classes (46 Total)

`rAnimalData`, `rArchiveImport`, `rBlowSaveEmLvParam`, `rDamageSaveEmLvParam`, `rDamageSpecialAdj`, `rDungeonMarker`, `rEmWarpParam`, `rEmWeakSafe`, `rEmoteGroup`, `rEnemyBloodStain`, `rErosionInfoRes`, `rErosionRegion`, `rErosionRegionScaleChange`, `rErosionShakeConvert`, `rErosionSmallInfoRes`, `rErosionSuperInfoRes`, `rFieldAreaAdjoinList`, `rFieldAreaList`, `rFieldAreaMarkerInfo`, `rFurnitureData`, `rFurnitureGroup`, `rFurnitureItem`, `rFurnitureLayout`, `rKeyConfigTextTable`, `rLandInfo`, `rLinkageEnemy`, `rLinkageEnemyXml`, `rMapSpotData`, `rMapSpotStageList`, `rMyRoomActParam`, `rNPCEmoMyRoom`, `rNPCMotMyRoom`, `rNpcIsNoSetPS3`, `rNpcIsUseJobParamEx`, `rOcdIrAdjPL`, `rOmKey`, `rPCSimpleDebuggerTarget`, `rPartnerPawnTalk`, `rPartnerReactParam`, `rPawnQuestTalk`, `rReaction`, `rRoomWearParam`, `rShotReqInfo2`, `rStageConnect`, `rStageCustomPartsEx`, `rWaypoint2`

---

## 5. Ambiguous / Incomplete Items & Cleanup Verification

### Ambiguous / Needs Live-File Verification in Waves 2–3
1. **`rMagicChantParam` (`.chant`, v17):** Same version word (`17`) in both builds; `slot 15` (`loadData`) has `348 -> 361` insns (`43 -> 43` blocks, `sim=0.908`) due to two `movss/push/mov/movss/call` setter sequences in S2 (`sub_9536C0`, `sub_953690`). Check a live S1 `.chant` file (or compare against `s1_pc` decompilation if needed) before widening `#[builds(...)]`.
2. **`rAchievement` (`.acv`) & `rAchievementHeader` (`.ach`):** S1 `extra_slots` scan stopped before slot 19, so S1 `getDataVersion()` wasn't read directly (though `slot 15` `h_norm` matches 100% — `53/53` and `7/7` insns).
3. **`rCraftRecipe` (`.rcp`):** Present in S2 as a stub (`return 0`). Verify exact field types (signedness / `f32` vs `u32` at `+24`) from `0x8079b0` before landing the Wave 2 schema.
4. **`rQuestList` (`.qst`):** Uses generic XML loader `sub_11BCA60` with global version `0` (`22 -> 23` insns).
5. **`rDDOProjectionTexture` (`.dpt`), `rLandmark` (`.lnd`), `rSoundSubMixerXml` (`.smxr.xml`):** S1-only classes outside the 6 `rCraft*` entries.
6. **4 abstract bases:** `cResource`, `rConstraint`, `rMovie`, `rSoundSource` (no concrete class vtable / `load()`).

### Cleanup Verification
- `D:/ddon-client-explorer/target/ida/s1_pc` — deleted (`Remove-Item -Recurse -Force`).
- `D:/ddon-client-explorer/target/ida/s2_pc` — deleted (`Remove-Item -Recurse -Force`).
- Temporary JSON dumps (`s1_dump.json`, `s2_dump.json`, `diff_result.json`, `s2_spotlights.json`, `s2_final_check.json`) and empty `target/ida/` — deleted after writing this report.
- Original `.i64` databases were never opened by IDA or modified.
- Zero game files, extracted dumps, binaries, or scratch `.rs` files were written under `specs/`.
