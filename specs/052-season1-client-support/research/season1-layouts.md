# Season 1 PC (`01010004`) Wire Layout Extraction

Read-only static layout extraction from a single private copy of `DDO_v1.1.0_unpacked.exe.i64` (`D:/ddon-client-explorer/target/ida/s1_layouts/DDO_v1.1.0_unpacked.exe.i64`, `metapc` 32-bit x86, image base `0x400000`, Hex-Rays enabled, opened with `run_auto_analysis=False`, closed with `save=False`). No game files, dumps, binaries, or scratch scripts were written inside the repository or `specs/`.

## `MtDataReader` / `MtDataWriter` Vtable Reference (Verified)

Confirmed directly from `MtDataReader::ctor` (`0xfab590`, vtable `0x1b2d884`) and `MtDataWriter::ctor` (`0xfaa650`, vtable `0x1b2d7d8`):

| `MtDataReader` offset | Impl EA | Wire type | `MtDataWriter` offset | Impl EA | Wire type |
| --- | --- | --- | --- | --- | --- |
| inline (`sub_FABBA0`) | — | `u8` / `i8` / `bool` (1 B) | inline | — | `u8` / `i8` / `bool` (1 B) |
| `+0x04` (4) | `0xfab970` | `u16` (2 B) | `+0x04` (4) | — | `u16` (2 B) |
| `+0x08` (8) | `0xfab9a0` | `u32` (4 B) | `+0x08` (8) | — | `u32` (4 B) |
| `+0x0c` (12) | `0xfab9d0` | `u64` (8 B) | `+0x0c` (12) | — | `u64` (8 B) |
| `+0x10` (16) | `0xfaba10` | `u32` wrapper (`+0x08`) | `+0x10` (16) | `0xfab100` | `i16` (2 B) |
| `+0x14` (20) | `0xfab7d0` | `i16` (2 B) | `+0x14` (20) | `0xfab170` | `i32` (4 B) |
| `+0x18` (24) | `0xfab800` | `i32` (4 B) | `+0x18` (24) | `0xfab1f0` | `i64` (8 B) |
| `+0x1c` (28) | `0xfab830` | `i64` (8 B) | `+0x1c` (28) | `0xfaabe0` | `f32` (4 B) |
| `+0x20` (32) | `0xfab870` | `i32` wrapper (`+0x18`) | `+0x20` (32) | `0xfaac70` | `f64` (8 B) |
| `+0x24` (36) | `0xfab740` | `f32` (4 B, ST0) | `+0x24` (36) | `0xfab4e0` | `u32` wrapper (`+0x08`) |
| `+0x28` (40) | `0xfab780` | `f64` (8 B, ST0) | `+0x28` (40) | `0xfab2d0` | `i32` wrapper (`+0x14`) |
| `+0x2c` (44) | `0xfaba20` | `V2` / 8 B (`f32[2]`) | `+0x2c` (44) | `0xfaab90` | `writeBytes(src, size)` |
| `+0x30` (48) | `0xfaba80` | `V3` (12 B, `f32[3]`) | `+0x30` (48) | `0xfaad60` | `writeFormat` / string |
| `+0x34` (52) | `0xfabb00` | `V4` (16 B, `f32[4]`) | `+0x34` (52) | `0xfaaa30` | `flush()` |
| `+0x38` (56) | `0xfab6b0` | `readBytes(buf, size)` | | | |

---

## Section 1: Spot Checks

### 1.1 `rMagicChantParam` (`.chant`, v17) — **IDENTICAL WIRE LAYOUT**
- S1 `slot 19` (`0x837160`): returns **`17`** (same as S2 `17`).
- S1 `slot 20` (`0x8371f0`): reads `count: u32`, allocates `count * 0x1a0`, calls `slot 15` (`0x837250`) per entry.
- S1 `slot 15` (`0x837250`) ordered reads (struct stride `0x1a0`, PC offsets = PS4 offsets − 4):
  1. `u32` (`+0x04`), `f32` (`+0x08`), `u32` (`+0x0c`), `bool` (`+0x10`), `u32` (`+0x14`), `f32` (`+0x18`)
  2. `u32` (`+0x48`), `bool` (`+0x4c`), `i32` (`+0x50`), `u32` (`+0x120`)
  3. 3 × `sub_792540` (`MtMatrix`: 4 × `V4` = 16 × `f32` = 64 B each → `+0x60`, `+0xa0`, `+0xe0`)
  4. `u32` (`+0x124`), `bool` (`+0x128`), `f32` (`+0x12c`), `bool` (`+0x130`), `f32` (`+0x134`)
  5. 4 × `u32` (`+0x138..+0x144`), `f32` (`+0x148`), 4 × `u32` (`+0x14c..+0x158`)
  6. `bool` (`+0x15c`), `u32` (`+0x160`), `bool` (`+0x164`), `i32` (`+0x168`), `i32` (`+0x16c`)
  7. `bool` (`+0x170`), `f32` (`+0x174`), `f32` (`+0x178`), `i32` (`+0x17c`), `i32` (`+0x180`), `f32` (`+0x184`), `f32` (`+0x188`)
  8. `bool` (`+0x1c`), loop 10 × `f32` (`+0x20..+0x44`)
  9. `bool` (`+0x18c`), `f32` (`+0x190`), `f32` (`+0x194`), `bool` (`+0x198`), `f32` (`+0x19c`)
- **Comparison vs S2 `CMagicChantParam` (`crates/ddon-schema/src/tbl2/classes.rs:5190-5404`):** Exact 1:1 match across every field, type, and order (358 wire bytes/record).
- **Why S2 had `sub_9536C0` / `sub_953690`:** Purely compiler/helper difference — S1 emits inline `fstp [ebx+0x08]` / `[ebx+0x18]` and `[ebx+esi*4+0x20]` directly for `mChantMot` / `mChant2Mot` / `mCustomChantTime[i]` timers instead of calling out-of-line setter helpers. **Zero wire diff.**

### 1.2 `rAchievement` (`.acv`) & `rAchievementHeader` (`.ach`) — **SAME VERSION AS S2**
| Class | Ext | S1 `slot 19` EA | S1 `getDataVersion()` | S2 `getDataVersion()` | `slot 15` EA (S1) | Verdict |
| --- | --- | --- | ---: | ---: | --- | --- |
| `rAchievement` | `acv` | `0x7e7410` | **`2`** | `2` | `0x7e75ee` | **IDENTICAL** (`h_norm` match + same version) |
| `rAchievementHeader` | `ach` | `0x7e7420` | **`3`** | `3` | `0x7e7680` | **IDENTICAL** (`h_norm` match + same version) |

### 1.3 `rCraftRecipe` (`.rcp`) — **EXACT MATCH WITH `craft_s1.rs`**
- `rCraftRecipe::load` (`0x8079b0`): reads magic (`+0x18`, must equal `0x00504352` = `"RCP\0"`), version (`+0x18`, must equal `6`), `count: u32` (`+0x08`). Allocates `count * 0x40` (64 B/entry), constructs (`0x807090`), and calls `cCraftRecipe::load` (`0x807860`).
- `rCraftRecipe::save` (`0x807c10`): writes magic (`+0x14` `writeS32`, `5260114`), version (`+0x14` `writeS32`, `6`), `count` (`+0x08` `writeU32`).
- Record fields (`0x807860` / `0x807c10`) vs `crates/ddon-schema/src/craft_s1.rs`:

| Offset | Field | `load` slot | `save` slot | Verified Type | `craft_s1.rs` |
| --- | --- | --- | --- | --- | --- |
| `+0x04` | `mRecipeId` | `+0x08` (`readU32`) | `+0x08` (`writeU32`) | `u32` | `u32` (match) |
| `+0x08` | `mItemId` | `+0x08` (`readU32`) | `+0x08` (`writeU32`) | `u32` | `u32` (match) |
| `+0x0c` | `mCreateTime` | `+0x08` (`readU32`) | `+0x08` (`writeU32`) | `u32` | `u32` (match) |
| `+0x10` | `mCreateNum` | inline 1 B | inline 1 B | `u8` | `u8` (match) |
| `+0x14` | `mGold` | `+0x08` (`readU32`) | `+0x08` (`writeU32`) | `u32` | `u32` (match) |
| **`+0x18` (+24)** | **`mExp`** | **`+0x08` (`readU32`)** | **`+0x08` (`writeU32`)** | **`u32` (NOT `f32`, NOT `i32`)** | **`u32` (match)** |
| `+0x1c` | `mRank` | `+0x08` (`readU32`) | `+0x08` (`writeU32`) | `u32` | `u32` (match) |
| `+0x20` | `mNpcAction` | `+0x08` (`readU32`) | **`+0x14` (`writeS32`)** | `i32` | `i32` (match) |
| `+0x28` | `mMaterialDataList` count | `+0x08` (`readU32`) | `+0x08` (`writeU32`) | `u32` | `List<CraftMaterialData>` (match) |
| sub `+0x04` | `mItemId` | `+0x08` | `+0x08` | `u32` | `u32` (match) |
| sub `+0x08` | `mNum` | `+0x08` | `+0x08` | `u32` | `u32` (match) |
| sub `+0x0c` | `mIsSp` | inline 1 B (`!= 0`) | inline 1 B | `bool` | `t::Bool` (match) |

- **Verdict for `+24` (`mExp`):** Strictly **`u32`** — both `load` (`+0x08`) and `save` (`+0x08`) use the unsigned 32-bit integer slots, never `readF32` (`+0x24`) or `writeF32` (`+0x1c`) or `writeS32` (`+0x14`). `craft_s1.rs` is exact.

---

## Section 2: Callee & Version Verification of All 19 `VER_ONLY` `carried` Classes

**Result: 18 `CONFIRMED_VER_ONLY`, 1 `RECLASSIFIED_LAYOUT_DIFF` (`rStageInfo`!).**

### `rTbl2` (11 Classes)

| # | Class | Ext | S1 Ver | S2 Ver | S1 `slot 15` / `slot 20` EAs | Callee Check Notes | Verdict |
| --- | --- | --- | ---: | ---: | --- | --- | --- |
| 1 | `rAreaMasterRankData` | `amr` | `2` | `4` | `0x7ef460` / `0x7ef340` | `u32`, `u32`, `u8` (stride `0x10`). Exact match to S2. | `CONFIRMED_VER_ONLY` |
| 2 | `rAreaMasterSpotDetailData` | `amsd` | `3` | `4` | `0x7ef5c0` / `0x7ef3fe` | `u32`, `sub_7EE430` (`u32` count × (`u32`, `bool`)), `sub_7EE2D0` (`u32` count × (`u32`, `u32`, `u16`, `u8`)). Stride `0x30`. Exact match. | `CONFIRMED_VER_ONLY` |
| 3 | `rCatchInfoParam` | `cip` | `17` | `18` | `0x7f9d20` / `0x7f9cc0` | `u32`, `u32`, `bool`, `bool`, `bool`, `u32`, `f32`, `i32`, `bool`, `f32` (stride `0x20`). Exact match. | `CONFIRMED_VER_ONLY` |
| 4 | `rEmBaseInfoSv` | `ebi_sv` | `3` | `8` | `0x806ab0` / `0x806a50` | `u32`, `u32`. Exact match. | `CONFIRMED_VER_ONLY` |
| 5 | `rEmLvUpParam` | `lup` | `6` | `7` | `0x811d20` / `0x811cc0` | `u32`, 10 × (`f32`, `f32`, `f32`) interleaved, 14 × `f32` (`+128..+180`). Stride `184`. Exact match. | `CONFIRMED_VER_ONLY` |
| 6 | `rEmWorkRateTable` | `ewk` | `257` | `258` | `0x814790` / `0x814730` | `f32`, `u32`. Exact match. | `CONFIRMED_VER_ONLY` |
| 7 | `rHumanEnemyParam` | `hmeparam` | `9` | `10` | `0x8205e0` / `0x820580` | `u16`, 9 × `u32`, 5 × `i16`, 27 × `u8`/`bool` (via `0x404xxx` member setters + `0x462ce0`), `u32`, `f32`, `bool`, `u32` (stride `0x88`). Exact match to S2's 47 fields. | `CONFIRMED_VER_ONLY` |
| 8 | `rJobBaseParam` | `jobbase` | `262` | `263` | `0x463980` / `0x463920` | `u16`, `u64`, 9 × `u32`, `u64`, 5 × `i16`, 27 × `u8`/`bool` (via `0x404xxx` / `0x46xxxx` setters; stride `0x68`). Exact match to S2's 45 fields. | `CONFIRMED_VER_ONLY` |
| 9 | `rOcdImmuneParamRes` | `oIp` | `18` | `23` | `0x849f00` / `0x849e40` | `u32`, `f32`, `u32` (stride `0x10`). Exact match. | `CONFIRMED_VER_ONLY` |
| 10 | `rPawnAIAction` | `paa` | `52` | `68` | `0x84e030` → `0x84de40` / `0x84e000` → `0x84dfa0` | Followed thunk to `0x84de40`: `u32`, `cBitSet` (`u32` len + `len*4` B), `f32`, `f32`, `cBitSet`, `u32`, `cBitSet`, `sub_84CCE0` (`mpActInters`), `cBitSet`, `cBitSet`, `u32`, 4 × `f32`, `cBitSet`, `u32`, `i32`, `f32`, `f32`, `u32`, `i32`, `i32`, `u32`. Matches `rPawnAIAction-pattern.cpp` 100%. Note: `slot 20` (`0x84e000`) reads **2 × `u32`** before calling `0x84dfa0`. | `CONFIRMED_VER_ONLY` |
| 11 | `rPriorityThink` | `ptk` | `40` | `47` | `0x859550` / `0x859530` | `sub_84EE30` (DTI-dispatched array), `i32`, `u32`, `cBitSet`, `cBitSet`, `u32`. Matches S2. | `CONFIRMED_VER_ONLY` |

### `custom` / `rTable` (8 Classes)

| # | Class | Ext | S1 Magic / Ver | S2 Ver | S1 `load()` EA | Callee Check Notes | Verdict |
| --- | --- | --- | --- | ---: | --- | --- | --- |
| 12 | `rCaughtInfoParam` | `caip` | ver `13` (`rTbl2`-style) | `15` | `0x7fae80` (`slot 15` `0x7faf50`, `slot 20` `0x7faef0`) | `u32`, `u32`, `V3`, `V3` (stride `0x30`). Exact match to S2. | `CONFIRMED_VER_ONLY` |
| 13 | `rNpcLedgerList` | `nll` | `nll\0`, ver `4` | `6` | `0x83e710` (`0x83e5f0`, `0x83d4c0`, `0x83d600`) | `count: u32`, `cItem` (`u32`, `u8`, `u32`, `u32`, 4 × `u8`, `u32`, `cInstitution` list), `cInstitution` (`u32`, `u32`, `cInstitutionOpenData` list), `cInstitutionOpenData` (`u32`, `u32`). Exact match to `npc_ledger_list.rs`. | `CONFIRMED_VER_ONLY` |
| 14 | `rObjCollision` | `col` | `COL\0`, ver `105` (`u16`) + `dmy: u16` | `110` | `0x8400c0` | Embeds `rCollIndex` (v105), `rCollNode` (v105, embeds `rCollGeom` v105), `rAttackParam` (v105). Outer framing identical to `obj_collision.rs`. (**Note:** embedded `rAttackParam` v105 itself has a layout diff — see §3 #5!) | `CONFIRMED_VER_ONLY` (outer framing; embedded `rAttackParam` differs) |
| 15 | `rOmParam` | `omp` | `TBL\0`, ver `54` (`u16`) + `dmy: u16` | `56` | `0x84aa10` → `0x84aa50` (`0x84ab30`) | `cOmParam::load` (`0x84ab30`) reads exact same field sequence, types, and order as `om_param.rs` (4 × `u64`, 3 × `u32`, 2 × `u64`, `u32`, 8 × `i32`, 8 × `u64`, `u32`, `u32`, `f32`, `bool`, `V3`, 7 × `f32`, `V3`, `bool`, `V3`, `V3`, `bool`, `u32`, `i32`, `f32`, `f32`, `u32`, `i32`, `V3`, `u32`, `u32`, 4 × `u64`, `u32`). | `CONFIRMED_VER_ONLY` |
| 16 | `rStageCustomParts` | `scp` | `scp\0`, ver `16` | `17` | `0x869160` (`0x868ee0`) | `mParam` (`f32`, `f32`), `Info[]` (stride `824`), `Filter[]` (`char[64]`). `0x868ee0` matches `stage_custom.rs` and `rStageCustomParts-pattern.cpp` 100% (`mModel`, 3 × (`mScrSbc`, `mEffSbc`), `mLight`, `mNaviMesh`, `mEpv`, `mOccluder`, `u16`, `u16`, `u32`, `f32`, 3 × `i32`, `u32` color, 10 × `u64` res paths, `mComment[256]`). | `CONFIRMED_VER_ONLY` |
| **17** | **`rStageInfo`** | **`sti`** | **`sti\0`, ver `74` (`0x4a`)** | **`81`** | **`0x872e90` (save `0x873ab0`)** | **S1 DOES NOT read or write `mAnotherMapName`!** Both `load` and `save` stop immediately after `mPerformanceFlag: u16`. See §3 #30. | **`RECLASSIFIED_LAYOUT_DIFF`** |
| 18 | `rTutorialList` | `tlt` | `TLT\0` (`0x544c54`), ver `3` | `5` | `0x87a9e0` (`0x87a400`) | `count: u32`, entries of 5 × `u32` (`+4..+20`, struct `24` B). Exact match. | `CONFIRMED_VER_ONLY` |
| 19 | `rZone` | `zon` | `zon\0` (`7237498`), ver **`2012031200`** | `2016020100` | `0x14084d0` (`0x1408320`, `0x1408770`, `0x1108f70`, `0x11097c0`) | Exact same `mBroadPhaseMode`, category name (512 B buf), `mCategoryDtiID`, `mCategoryAttribute`, `cMemoryHeader::load` (`0x1408320`), `cContentsPool::load` (`0x1108f70`), `LayoutElement::load` (`0x11097c0`), `cGroupManager::loadBinary` (`0x1408770`), whole grid (`mode == 2`), `global_layout_indices`, `unique_ids`. | `CONFIRMED_VER_ONLY` |

---

## Section 3: Ordered Wire Field Layouts (29 `VER+LAYOUT_DIFF` + `rStageInfo` = 30 Classes)

### 3.1 `rTbl2` Classes (16)

All use generic `rTbl2<T>::load` (`ver: u32` checked against `slot 19`, then `count: u32` and `count` records) **except `rEventParam` (#10)** and **`rAIPawnEmParam` (#2)** (header before count).

1. **`rAIPawnAutoWordTbl` (`paw`, S1 v`3` → S2 v`4`)** — `0x7ea350` (stride `0x34`)
   - S1: `u32` (`+0x04`), `u32` (`+0x08`), `u32` (`+0x0c`), `u32[9]` (`+0x10..+0x30`).
   - **Delta vs S2:** **Removed** `mPersonalitySndNos: u32[9]` (36 B shorter per record).

2. **`rAIPawnEmParam` (`pep`, S1 v`12` → S2 v`15`)** — `0x7ea9e0` (`slot 20` `0x7ea9a0`)
   - S1 header (`slot 20`): `mDistance: f32` (`+0x70`), `mRangeSize: f32` (`+0x74`), `mRootPoint: u32` (`+0x78`), then `count: u32`.
   - S1 record: `u32` (`+0x04`), `cBitSet` (`+0x08`), `cBitSet` (`+0x18`), `cBitSet` (`+0x28`), `i32` (`+0x30`), `i32` (`+0x34`), `cBitSet` (`+0x38`), `bool` (`+0x3c`), `bool` (`+0x3d`).
   - **Delta vs S2:** **Removed** trailing 3 × `i32` (`mLayer`, `mActiveMaskEffectResionNo`, `mEmSpStatus`).

3. **`rAIPawnOrder` (`pao`, S1 v`13` → S2 v`15`)** — `0x7eb050` (stride `0x34`)
   - S1: `u32` (`+0x04`), `u32` (`+0x08`), `u32` (`+0x0c`), `u32` (`+0x10`), `f32` (`+0x14`), `u32` (`+0x1c`), `u32` (`+0x18`), `u32` (`+0x20`), `cBitSet` (`+0x24`: `u32` len + `len * 4` B).
   - **Delta vs S2:** **Removed** trailing `mActionCancelFlag: u32`.

4. **`rAreaMasterSpotData` (`ams`, S1 v`6` → S2 v`7`)** — `0x7ef4c0` (stride `0x28`)
   - S1: `u32` (`+0x04`), `u32` (`+0x08`), `u32` (`+0x0c`), `i32` (`+0x10`), `f32` (`+0x14`), `f32` (`+0x18`), `f32` (`+0x1c`), `u16` (`+0x20`), `u8` (`+0x22`), `u8` (`+0x23`), `bool` (`+0x24`).
   - **Delta vs S2:** **Removed** `mMaskType: u8` (1 B shorter — `mPosHide: bool` immediately follows `mKeyType: u8`).

5. **`rAttackParam` (`atk`, S1 v`105` → S2 v`110`)** — `0x7f30b0` (struct `0x1b8` / 440 B, **111 wire reads**)
   - S1 is unpacked (`u32`/`f32` instead of S2's packed `u8`/`u16`/`u64` fields, 94 fields in S2):
     `[0] u16 (+4), [1..2] f32 (+8,+12), [3] u32 (+16), [4] f32 (+20), [5] bool (+24), [6..7] f32 (+28,+32), [8] u32 (+36), [9..11] f32 (+40..+48), [12] u32 (+52), [13..14] f32 (+56,+60), [15] u32 (+64), [16..19] f32 (+68..+80), [20] u32 (+84), [21..29] f32 (+88..+120), [30..32] u32 (+124..+132), [33..36] f32 (+136..+148), [37..38] u16 (+152,+154), [39] u32 (+156), [40..41] f32 (+160,+164), [42] u32 (+168), [43] f32 (+172), [44..45] u32 (+176,+180), [46..49] f32 (+184..+196), [50] u32 (+200), [51..54] f32 (+204..+216), [55] u32 (+220), [56..59] f32 (+224..+236), [60] u32 (+240), [61..84] 24×f32 (+244..+336), [85..88] 4×u32 (+340..+352), [89..90] 2×f32 (+356,+360), [91] u32 (+364), [92] bool (+368), [93..94] 2×f32 (+372,+376), [95] u32 (+380), [96..97] 2×u16 (+384,+386), [98..103] 6×u32 (+388..+408), [104] u8 (+412), [105] u32 (+416), [106..107] 2×f32 (+420,+424), [108] u32 (+428), [109] u8 (+432), [110] f32 (+436)`.
   - **Delta vs S2:** Major packing/widening refactor (111 unpacked fields in S1 v105 vs 94 packed fields in S2 v110). Exact field-name mapping requires S1 headers or live-file correlation if needed beyond round-trip fidelity.

6. **`rChildRegionStatusParam` (`crs`, S1 v`50` → S2 v`65`)** — `0x85fa40` (stride `0xe0` / 224 B)
   - S1: `u32` (`+0x04`), `u32[2]`, `f32[4]`, `f32[6]`, `f32` (`+0x3c`), `f32` (`+0x40`), `f32` (`+0x44`), `f32` (`+0x48`), `f32[4]`, `f32[7]`, `f32` (`+0x78`), `f32` (`+0x7c`), `f32` (`+0x80`), `u32` (`+0x84`), `u32` (`+0xb8`), `bool` (`+0xbc`), `bool` (`+0xbd`), `u32` (`+0x88`), `i32` (`+0x8c`), `i32` (`+0x90`), `V3` (`+0xa0`), `i32` (`+0xb0`), `i32` (`+0xb4`), `u32[4]`, `bool[7]` (`+0xd0..+0xd6`).
   - **Delta vs S2:** **Removed** `mBlowDamageRatePhys[4]`, `mBlowDamageRateMagic[7]`, `mDownDamageRatePhys[4]`, `mDownDamageRateMagic[7]` (22 `f32`s replaced by 1 `f32[4]` + 1 `f32[7]` instead of 3 pairs), and `is_element_weak_region` is **`bool[7]`** (not `bool[6]`).

7. **`rChildRegionStatusParamList` (`rsl`, S1 v`50` → S2 v`65`)** — `0x85fc90` (stride `0x18`)
   - S1: embedded `rChildRegionStatusParam` (v`50`), `u32` (`mStatusNo`), `i32` (`mStatusType`), `i32` (`mStatusPrio`), **`bool`** (`sub_420890`).
   - **Delta vs S2:** Embedded child table is **v50**, `mStatusType` uses `readS32` (`+0x18`), and S1 has an **extra trailing `bool`** (`sub_420890`).

8. **`rDmJobAdjParam` (`dja`, S1 v`7` → S2 v`9`)** — `0x7f7e40` (stride `0x40`)
   - S1: `u32` (`+0x04`) + **14 × `f32`** (`+0x08..+0x3c`).
   - **Delta vs S2:** **Removed** trailing `mShrinkBlowSaveAdj: f32` (15 `f32`s in S2).

9. **`rDmLvPawnAdjParam` (`cdl_pawn`, S1 v`1` → S2 v`2`)** — `0x7f7f50`
   - S1: `u32` (`+0x04`), `f32` (`+0x08`).
   - **Delta vs S2:** **Removed** trailing `mLvAdjRateWep: f32`.

10. **`rEventParam` (`evp`, S1 v`9` → S2 v`18`)** — `load()` `0x81ae90`, `slot 15` `0x81afc0` (stride `0x34`)
    - **S1 `load()` override:** Reads `ver: u32` (`== 9`), **`u32 == 0x101` (`257`)**, `count: u32`, then `count` × `slot 15`. (S2 `load()` no longer checks the `0x101` word.)
    - S1 record: `u16` (`+4`), `u16` (`+6`), `u16` (`+8`), `u16` (`+10`), `fname` (`sub_420820`: `readString` 256 B buf to NUL), `u32` (`+16`), `u32` (`+20`), `u8` (`+24`), `u8` (`+25`), `om_list` (`u32` count × (`u32`, `u16`, `u16`, `i16`, `i16`)).
    - **Delta vs S2:** Extra **`u32 == 257` header word**; **removed** `mSubMixerBefore: i16`, `mSubMixerAfter: i16`, `mOmAqcScale: f32`.

11. **`rJumpParamTbl` (`jmp`, S1 v`1` → S2 v`3`)** — `0x829dd0` (stride `0x1c`)
    - S1: **5 × `f32`** (`+0x04..+0x14`).
    - **Delta vs S2:** **Removed** `mIsAwakening: bool` and `mAwakeJumpAdd: f32`.

12. **`rKeyCustomParam` (`kcp`, S1 v`11` → S2 v`21`)** — `0x82a2b0` (stride `0x14`)
    - S1: **`u8` (`+0x04`), 7 × `bool` (`+0x05..+0x0b`), 3 × `u16` (`+0x0c`, `+0x0e`, `+0x10`)** (14 wire bytes).
    - **Delta vs S2:** Completely different layout from S2 (`u16, u16, u32, u16, u16, u16, u16, u32, u16, u32` — 24 wire bytes).

13. **`rOcdPriorityParam` (`opp`, S1 v`18` → S2 v`23`)** — `0x84a3d0` (stride `0x58` / 88 B)
    - S1: `u32` (`+0x04`), `bool` (`+0x10`), `bool` (`+0x11`), `u32` (`+0x14`), `u32` (`+0x08`), `u32` (`+0x0c`), **`bool[25]`** (`+0x18`), **`bool[25]`** (`+0x31`), **`bool[5]`** (`+0x4a`), **`bool[8]`** (`+0x4f`).
    - **Delta vs S2:** Array lengths shrunk from S2 `[27, 31, 5, 9, 3]` to S1 **`[25, 25, 5, 8]`** (no 5th `is_annihilate_enemy_ocd` array).

14. **`rOcdStatusParamRes` (`osp`, S1 v`18` → S2 v`23`)** — `0x849f40` (stride `0x28`)
    - S1: `u32` (`+0x04`), `bool` (`+0x08`), `f32` (`+0x0c`), `bool` (`+0x10`), `f32` (`+0x14`), `f32` (`+0x18`), `f32` (`+0x1c`), `f32` (`+0x20`), `f32` (`+0x24`).
    - **Delta vs S2:** Same 9 field types & order in S1 v18 as S2 v23! (Hash diff in S1→S2 was codegen/inlining only; keep separate `V18` variant because `getDataVersion()` differs `18 != 23`.)

15. **`rParentRegionStatusParam` (`prs`, S1 v`50` → S2 v`65`)** — `0x85fd10` (stride `0x60`)
    - S1: `u32` (`+0x04`), **5 × `u32`** (`+0x4c..+0x5c`, computed via `_allmul` into `+0x08` u64), **12 × `f32`** (`+0x10..+0x3c`), `bool` (`+0x40`), `u32` (`+0x44`), embedded `rRegionBreakInfo` (v**`1`**, 1 × `i32`).
    - **Delta vs S2:** **Removed** `mRegionCategory: u32`, `mIsReGenerate: bool`, `mRegenerateProprirty: u32`, and `mRageShrinkMax: f32`; embedded `rRegionBreakInfo` is **v1** (1 × `i32` instead of 3 × `i32`).

16. **`rWarpLocation` (`wal`, S1 v`304` → S2 v`352`)** — `0x87c1d0` (stride `0x18`)
    - S1: `u32` (`+0x04`), `u32` (`+0x08`), `i32` (`+0x0c`), `u32` (`+0x10`), `u16` (`+0x14`), `u16` (`+0x16`).
    - **Delta vs S2:** Completely fewer/reordered fields vs S2 (`u32, u32, u32, u32, i32, u32, u16, u16, u8` — **3 fewer fields**: 1 `u32` and trailing `mIconType: u8`, plus `i32` at position 2 instead of 4).

### 3.2 `custom` Classes (13 + `rStageInfo` = 14)

17. **`rCharParamEnemy` (`cpe`, S1 v`3` → S2 v`10`)** — `0x7fed10` (cross-checked with `rCharParamEnemy-pattern.cpp`)
    - Header: magic `cpe\0` (`0x00657063`), version **`3`** (`u32`), `mFlgEnemyFly: bool`.
    - `cCharParamEnemy`: matches `rCharParamEnemy-pattern.cpp` 100% — `13 × f32`, `5 × u32`, `f32`, `4 × (bool, f32, f32, f32)`, `f32`, `u32`, `bool`, `u32`, `f32`, `u8`, `10 × (u8, u8)`, `u32`, `f32`, `f32`, `bool`, `u32`, `f32`, `f32`, `bool`, `f32`, `mEvaluationPLJobs` (`u32` count + `f32[]`), `mEvaluationPLSex` (`u32` count + `f32[]`), `bool`, `bool`, `bool`.
    - If `mFlgEnemyFly`: `f32` (`mHoverSpeed`), `u32` count + `f32[]` (`mHoverAltitude`), `i32`, `i32`, `f32`, `f32`.
    - **Delta vs S2:** **Removed** `mIsUseEnchant`, `mEnchantType`, `mDamageSpecialAdjType`, `mDamageBounisFlag`, `mShrinkBounisShakeRate`, `mShakeRateSequence`, and trailing `mScaleDispGui`.

18. **`rEffectProvider` (`epv`, S1 v`16` → S2 v`20`)** — `0x80dc60`
    - Note: Actual S1 version word is **`16`** (`0x10`), NOT `68` (that was an offset constant in the prior sweep).
    - Header: magic `epv\0` (`0x00767065`), version **`16`** (`u32`).
    - Lists: `effect_indices` (`u32` count × `EffectElement[]`), `mot_syncs` (`u32` count × `EffectMotSyncParam`), `events` (`u32` count × `EffectEventParam`).
    - `EffectElement` delta vs S2 v20:
      - Reads **10** 64-byte strings (`8 × rEffectList` + `1 × dword_1C90230` + `1 × dword_1C45CB0`) vs **9** (`8 + 1`) in S2 v20.
      - After `mCreateCost: u32`, reads **`3 × 8 u32` bitfield words** (24 × `u32` = 96 B), with **no** `mFinishFadeOutFrame: f32`.
    - `EffectMotSyncParam` (9 fields: `u32, u32, f32, f32, f32, bool32, bool32, u32, u32`) and `EffectEventParam` (3 × `u32`) match S2.

19. **`rFieldMapData` (`fmd`, S1 v`9` → S2 v`18`)** — `0x81c5c0`, `0x81c500`
    - Header: magic `fmd\0` (`0x00646d66`), version **`9`** (`u32`), **`0x101` (`257`, `u32`)**, `count: u32`.
    - Record (`0x81c500`, stride `0x40`): `u32`, `i32`, `u32`, `i32`, `f32`, `f32`, `V3`, `bool`.
    - **Delta vs S2:** Extra **`u32 == 257` header word**; **removed** trailing `mQuestId: u32`.

20. **`rGUIMapSetting` (`gmp`, S1 v`4` → S2 v`6`)** — `0x81e660`, `0x81dd00`
    - Header: magic `GMP\0` (`0x00504d47`), version **`4`** (`u32`).
    - Fields: `f32[2]` (`mCenter`), `i32` (`mFloorBaseId`), `u32`, `u32`, `u32` (`mFloorBaseSizeId`, `mTextureNumX`, `mTextureNumY`), `i32[4]` (`mRect`), `mArray` (`0x81dd00`, `u32` count × `cData::load`).
    - **Delta vs S2:** **Removed** `mFoundationScale: f32`, `mOffsetPosX: f32`, `mOffsetPosY: f32`, `mUseIdTex: bool`.

21. **`rItemList` (`ipa`, S1 v`47` → S2 v`58`)** — `0x825410`, save `0x826420`, `rItemParam::load` `0x8254f0`
    - Header: magic `ipa\0` (`0x00617069`), version **`47`** (`u32`), `count: u32`.
    - **Delta vs S2:** **No 6 pool-size `u32`s** in header! Flat `count` × `rItemParam` (`284` B/struct in memory). First fields of `rItemParam::load` (`0x8254f0`): `5 × u32, 6 × u8, u16, 2 × u8, 4 × u32, u8, u32, 4 × u8, u32, u16` (remaining body in `0x8254f0` past instruction 260 not expanded in this pass — mark for Wave 2 completion if writing a full S1 `rItemList` parser).

22. **`rLayout` (`lot`, S1 v`82` → S2 v`117`)** — `0x82d440`
    - Header: magic `lot\0` (`0x00746f6c`), version **`82`** (`u32`), **`0x101` (`257`, `u32`)**.
    - Alloc table (`mSetInfoNeedNums`): **23** allocator slots (note S1 calls 23 ctor helpers `0x82bad0..0x82c160` vs 22/27 in S2!), read via `readBytes` (`sub_FAB6B0`).
    - `count: u32`, then `count` × `SetInfo::load` (stride `0x14`), followed by `0x82cc40`, `0x82cd30`.
    - **Delta vs S2:** Extra **`u32 == 257` header word**; **23** `SetInfo` classes (individual subclass bodies not expanded in this pass).

23. **`rLayoutGroupParamList` (`gpl`, S1 v`51` → S2 v`64`)** — `0x831aa0`
    - Header: magic `gpl\0` (`0x006c7067`), version **`51`** (`u32`), **`0x101` (`257`, `u32`)**.
    - Reads fixed `mGroupList` bytes + `u32` count (`shl 2` bytes) + `groupNum: u32`; if non-zero, `NeedAllocCountInfo` (`sub_FAB6B0`), initializes 12 pools (`0x82dd10`..`0x82dfd0`), loops up to `0x200` (512) calling `GroupParam::load` (`vtable+0x24`).
    - **Delta vs S2:** Extra **`u32 == 257` header word**; `NeedAllocCountInfo` / `GroupParam` exact field deltas not expanded in this pass (needs one focused pass if implementing typed S1 `.gpl`).

24. **`rLocationData` (`lcd`, S1 v`5` → S2 v`16`)** — `0x835520`, `0x835460`
    - Header: magic `lcd\0` (`0x0064636c`), version **`5`** (`u32`), **`0x101` (`257`, `u32`)**, `count: u32`.
    - Record (`0x835460`, stride `0x40`): `V3`, `f32`, `f32`, `f32`, `u16`, `u16`, `u32`, `bool`.
    - **Delta vs S2:** **Only the extra `u32 == 257` header word** — record layout is **identical** to `location.rs`!

25. **`rSoundAreaInfo` (`sar`, S1 v`11` → S2 v`15`)** — `0x863dd0`
    - Header: magic `sar\0` (`0x00726173`), version **`11`** (`u32`).
    - Fields: `i32` (`+0x68`), `i32` (`+0x6c`), `bool` (`+0x70`), `3 × u32` (`+0x74..+0x7c`), `bool` (`+0x8c`), `3 × u32` (`+0x80..+0x88`), `4 × f32`, `3 × res_ptr`, `32 × (bool, res_ptr)`, `4 × res_ptr` (`+0x14c..+0x158`).
    - (No S2 Rust schema currently exists in `crates/ddon-schema/src/` for comparison.)

26. **`rStageAdjoinList` (`sal`, S1 v`2` → S2 v`4`)** — `0x867780`, `0x8671a0`
    - Header: magic `SAL\0` (`0x004c4153`), version **`2`** (`u32`), `mStageNo: i32`, `count: u32`.
    - Record (stride `0x20`): `mDestinationStageNo: i32`, `mNextStageNo: i32`, `mJumpPosition` (`sub_8671A0`: `u32` count × **`V3` only** — 12 B/entry!).
    - **Delta vs S2 (vs v3 in `stage_adjoin.rs`):** **Removed** `mQuestId: u32`, `mFlagId: u32` inside `cJumpPosition` AND **removed** `mQuestId: u32`, `mFlagId: u32`, `mPriority: u8` at end of `cAdjoinInfo`.

27. **`rStageCustom` (`sca`, S1 v`7` → S2 v`9`)** — `0x867e80`, save `0x868100`
    - Header: magic `sca\0` (`0x00616373`), version **`7`** (`u32`), `mprParts: res_ptr`, **`+0x70: f32`**, `count: u32`.
    - Record: `mAreaNo: i8`, `mFilterNo: u8` (**no `mGroupNo: i32`!**).
    - **Delta vs S2:** **Added** `f32` (`+0x70`) after `mprParts`; **removed** `mGroupNo: i32` per area. (`0xfbd7f0`/`0xfbd8c0` are path-normalization post-processing, not wire reads.)

28. **`rStageJoint` (`sja`, S1 v`13` → S2 v`19`)** — `0x86a96d`, `0x86a7f0`, `0x86a640`
    - Header: magic `sja\0` (`0x00616a73`), version **`13`** (`u32`), **`0x101` (`257`, `u32`)**.
    - `mParam` (`0x86a7f0`): `4 × f32`, `mAreaNumX: u32`, `mAreaNumZ: u32`, `s8[mAreaNumZ][mAreaNumX]` (note: guard checks `mAreaNumX * mAreaNumX != 0` in S1).
    - `infos` (`u32` count × `0x86a640`, stride `872`): `mModel`, `3 × (mScrSbc, mEffSbc)`, `mLight`, `mNaviMesh`, `mPlantTree`, `mSndInfo`, **`s8[4]`** (NOT `s8[16]`!), `mColor: u32`, `mEpv`, `3 × i32`, `8 × u64` (`mEfcColorZone`, `mEfcCtrlZone`, `mIndoorZoneScr`, `mIndoorZoneEfc`, `mLightAndFogZone`, `mZoneUnitCtrl[3]`), `mZoneStatus: u64` (no `mComment`!).
    - **Delta vs S2:** Extra **`u32 == 257` header word**; **`mJoint` is `s8[4]`** (vs `s8[16]`); **no `mComment`**; **no `mPersistentInfo`** at EOF.

29. **`rStageList` (`slt`, S1 v`26` → S2 v`34`)** — `0x8738bf`, `0x872e20`
    - Header: magic `slt\0` (`0x00746c73`), version **`26`** (`u32`), **`0x101` (`257`, `u32`)**, `count: u32`.
    - Record (`0x872e20`, stride `20`): `mStageNo: u32`, `mType: u32`, `mRecommendLevel: u8`, `mMessageId: u32`.
    - **Delta vs S2:** Extra **`u32 == 257` header word**; **removed** trailing `mVersion: u32`.

30. **`rStageInfo` (`sti`, S1 v`74` → S2 v`81`, RECLASSIFIED from `VER_ONLY`)** — `0x872e90`, save `0x873ab0`
    - Header: magic `sti\0` (`0x00697473`), version **`74` (`0x4a`)** (`u32`).
    - Fields: identical to `crates/ddon-schema/src/stage_info.rs` `Info` lines 45–129 (loop counts verified: `sbc[3]`, `zone_list[4]`, `zone_unit_ctrl[3]`, `sound_zone[3]`, `eq_length[4]`), ending at **`mPerformanceFlag: u16`**.
    - **Delta vs S2:** **Removed** trailing `mAnotherMapName` (NUL-terminated string). Verified in both `load` (`0x8738a9`) and `save` (`0x8741b6` → `0xfaa710`).

### 3.3 Section 4.5 Non-`carried` Genuine Bumps (Brief Note)

| Class | Ext | S1 Ver | S2 Ver | S1 `slot 15` Findings |
| --- | --- | ---: | ---: | --- |
| `rCollGeom` | `coll_geom` | `105` | `110` | 6 × `u8`, `u16`, `i16`, `i16`, `u16`, `i16`, 5 × `f32`, 3 × `V3`, `bool` (stride `112`). Same layout as S2 v110. |
| `rCollIndex` | `coll_idx` | `105` | `110` | `i16`, `i16`, `i16`, `bool` (stride `12`). Same layout as S2 v110. |
| `rCollNode` | `coll_node` | `105` | `110` | Embedded `rCollGeom` (v105), `u32`, `u16`, `u16`, `u32`, `u32` (stride `0x18`). Same layout as S2 v110. |
| `rEmCategory` | `ecg` | `5` | `10` | `u32`, `bool[0x166]` (358 bools; stride `0x170`). |
| `rEmResTable` | `ert` | `149` | `275` | `4 × u32` (stride `0x14`) — much smaller than S2 (92 insns). |
| `rRegionBreakInfo` | `erb` | `1` | `2` | `1 × i32` (stride `8`) — S2 added 2 more `i32`s. |

---

## Section 4: Cleanup Verification & Summary Table

| Category | Count | Details |
| --- | ---: | --- |
| **Spot checks** | **4/4** | `rMagicChantParam` v17 (**identical wire**, setter codegen diff only); `rAchievement` (**v2** = S2); `rAchievementHeader` (**v3** = S2); `rCraftRecipe` v6 (**exact match** with `craft_s1.rs`, `+24` `mExp` is **`u32`**). |
| **`CONFIRMED_VER_ONLY`** | **18** | `rAreaMasterRankData`, `rAreaMasterSpotDetailData`, `rCatchInfoParam`, `rCaughtInfoParam`, `rEmBaseInfoSv`, `rEmLvUpParam`, `rEmWorkRateTable`, `rHumanEnemyParam`, `rJobBaseParam`, `rNpcLedgerList`, `rObjCollision` (outer framing), `rOcdImmuneParamRes`, `rOmParam`, `rPawnAIAction`, `rPriorityThink`, `rStageCustomParts`, `rTutorialList`, `rZone` (`2012031200`). |
| **`RECLASSIFIED_LAYOUT_DIFF`** | **1** | **`rStageInfo`** (v74: no trailing `mAnotherMapName` string in either `load` or `save`). |
| **`VER+LAYOUT_DIFF` documented** | **29/29** (+ `rStageInfo` = **30**) | Complete for all 16 `rTbl2` classes and 10/13 custom classes; **3 custom classes need deeper inner-record expansion** if typed S1 schemas are added: `rItemList` (`rItemParam` tail past field 26), `rLayout` (23 `SetInfo` subclass bodies), `rLayoutGroupParamList` (`NeedAllocCountInfo`/`GroupParam` details). `rEffectProvider` v16 exact string 10th-slot name (`dword_1C45CB0`) and `rAttackParam` v105 field names can be matched against live S1 files/headers. |
| **Section 4.5 non-`carried` bumps** | **6/6** | All 6 (`rCollGeom`, `rCollIndex`, `rCollNode`, `rEmCategory`, `rEmResTable`, `rRegionBreakInfo`) inspected and summarized in §3.3. |

### Cleanup Verification
- `D:/ddon-client-explorer/target/ida/s1_layouts` — deleted (`Remove-Item -Recurse -Force`), along with empty `D:/ddon-client-explorer/target/ida`.
- Original `.i64` database (`D:/research/DDON-binaries/IDA9.5/PC_DDON_01010004_2015_10_15/DDO_v1.1.0_unpacked.exe.i64`) was never opened or modified.
- All helper scripts and JSON/text dumps lived strictly in the agent scratch directory (never under the repo or `specs/`).
