# Season 1 PC (`01010004`) Deep Wire Layout Extraction

Read-only deep static extraction from a single private copy of `DDO_v1.1.0_unpacked.exe.i64` (`D:/ddon-client-explorer/target/ida/s1_deep/DDO_v1.1.0_unpacked.exe.i64`, `metapc` 32-bit x86, `image_base = 0x401000` / PE base `0x400000`, Hex-Rays enabled). Original database (`D:/research/DDON-binaries/IDA9.5/PC_DDON_01010004_2015_10_15/DDO_v1.1.0_unpacked.exe.i64`) was never opened or modified. No database renames, retypes, comments, or patches were made. No game files, dumps, binaries, or scratch scripts were written inside the repository or `specs/`.

All `MtDataReader` vtable slots match `specs/052-season1-client-support/research/season1-layouts.md` (`+0x04` `u16`, `+0x08` `u32`, `+0x0c` `u64`, `+0x14` `i16`, `+0x18` `i32`, `+0x24` `f32`, `+0x30` `V3`, `+0x34` `V4`, `+0x38` `readBytes`, inline `sub_FABBA0` `u8`/`bool`, `sub_FAB880` NUL-terminated string up to buffer size).

---

## Executive Summary

Every single live `01010004` verify failure is now explained by an exact binary-verified field delta against Season 2:

| # | Class | Ext | S1 Ver | S2 Ver | Root Cause / S1→S2 Delta | Needs Arch Change? |
| --- | --- | --- | ---: | ---: | --- | --- |
| 1 | `rAreaMasterSpotDetailData` | `amsd` | `3` | `4` | `cSpotItemData` omits `mIsCannotPawnTake: bool` (5 B vs 6 B). | No — add `V3` variant + `CSpotItemDataV3`. |
| 2 | `rHumanEnemyParam` | `hmeparam` | `9` | `10` | **45 fields (90 B)** vs S2 47 fields (92 B): omits `mErosionResist_pri: u8` and `mItemSealResist_pri: u8`. | No — add `V9` variant. |
| 3 | `rJobBaseParam` | `jobbase` | `262` | `263` | **43 fields (93 B)** vs S2 45 fields (95 B): omits `mErosionResist_pri: u8` and `mItemSealResist_pri: u8`. | No — add `V262` variant. |
| 4 | `rOmParam` | `omp` | `54` | `56` | Omits **`mrOmZone: u64`** and **`mrJointInfo: u64`** (16 B shorter per record). | No — add `V54` variant. |
| 5 | `rPawnAIAction` | `paa` | `52` | `68` | Record omits 6 `mUseRateFromStamina*` `f32`s (**24 B shorter**). Also **45 concrete `cPawnActInter*` DTI classes** (5 differ from S2; 7 S2-only classes absent; 1 S1-only `cPawnActInterDisableMgr`). | No — add `V52` variant + `CPawnActInterBaseByDtiV52` (shared structs reused). |
| 6 | `rPriorityThink` | `ptk` | `40` | `47` | Record & header match S2. **71 `cPrioThkCmd*` DTI classes** (2 differ from S2: `AddHiPrioEnemy` omits `u32`, `AddPartyStamina` omits trailing `bool`; 9 S2-only classes absent). | No — add `V40` variant + `CPrioThkCmdV40` (shared structs reused). |
| 7 | `rItemList` | `ipa` | `47` | `58` | **Major structural difference:** no 6 pool-size `u32`s; flat `count × rItemParam` (284 B in mem): **113 scalar fields (217 B)** + `List<(u32, u32, Text)>` sub-records. No `rParam`/`rVsEnemyParam`/`rWeaponParam`/`rProtectorParam`/`rEquipParamS8` pools. | No — add `V47` variant in `item_list.rs` (flat struct). |
| 8 | `rLayout` | `lot` | `82` | `117` | Extra **`0x101` (`257`, `u32`)** header word; **still `22 × u32` `mSetInfoNeedNums`** (`0x58` B); **`SetInfoDtiTable` has 21 classes** (`0..20`, slot 21 = `NULL`; S2's 6 unslotted classes `21..26` absent). `cSetInfoOm`, `cSetInfoEnemy`, `cSetInfoNpc`, `cSetInfoOmGather`, `cSetInfoOmTreasureBox`, `cSetInfoOmDoor` have field diffs (exact below). | No — add `V82` variant + `InfoV82` (`21` kinds). |
| 9 | `rLayoutGroupParamList` | `gpl` | `51` | `64` | Extra **`0x101` (`257`, `u32`)** header word; `NeedAllocCountInfo` is **`11 × u32` (`0x2c` B)** (adds 2 extra pool totals for an optional trailing `bool` + `List<(V3, f32)>` on `cGroupParam`). | No — add `V51` variant + `NeedAllocCountInfoV51` + `GroupParamV51`. |
| 10a | `rEffectProvider` | `epv` | `16` | `20` | 10th 64-byte string (`dword_1C45CB0`) = **`"rDDOProjectionTexture"`**. | — |
| 10b | `rWarpLocation` | `wal` | `304` | `352` | Exact 6-field order (`u32, u32, i32, u32, u16, u16`, 20 B, stride `0x18`). | — |

---

## 1. `rAreaMasterSpotDetailData` v3 (`.amsd`)

- `slot 15` (`0x7ef5c0`):
  1. `mSpotId: u32` (`[esi+0x04]`)
  2. `sub_7EE430(reader, esi+0x08)` — `mItemArray`
  3. `sub_7EE2D0(reader, esi+0x1c)` — `mEnemyArray`
- `slot 20` (`0x7ef3fe`): `count: u32` (`sub_849850`), allocates `count * 48` (`sub_7EEF10`), calls `slot 15` per record.
- **`sub_7EE430` (`cSpotItemData`, vtable `off_17BF558`, alloc size 12 B):**
  1. `count: u32` (`+0x08`)
  2. Per entry: `mItemId: u32` (`+0x04`), `mIsFeature: bool` (`+0x08`, `b != 0`).
  - **Delta vs S2 v4 (`tbl2/classes.rs:844-851`):** **Omits `mIsCannotPawnTake: bool`!** (1 B shorter per item entry.)
- **`sub_7EE2D0` (`cSpotEnemyData`, vtable `off_17BF574`, alloc size 16 B):**
  1. `count: u32` (`+0x08`)
  2. Per entry: `mEnemyGroupId: u32` (`+0x04`), `mEnemyNamedId: u32` (`+0x08`), `mLevel: u16` (`+0x0c`), `mRank: u8` (`+0x0e`).
  - **Delta vs S2 v4 (`tbl2/classes.rs:860-869`):** Identical.
- **Why live `01010004` failed at byte `0x15`:** Header (`ver: u32` = 4 B + `count: u32` = 4 B = 8 B) + `mSpotId: u32` (4 B) + `mItemArray.count: u32` (4 B) + item 0 `mItemId: u32` (4 B) + item 0 `mIsFeature: bool` (1 B) = `21 = 0x15`. S2 tries to read `mIsCannotPawnTake: bool` at `0x15`, which is actually the low byte (`0xa4`) of item 1's `mItemId`.

*(Corrects prior `season1-layouts.md` §2 #2, which missed the omitted `mIsCannotPawnTake: bool`.)*

---

## 2. `rHumanEnemyParam` v9 (`.hmeparam`)

- `slot 20` (`0x820580`): `count: u32` (`sub_849850`), allocates `count * 0x88` (`0x820370`), calls `slot 15` (`0x8205e0`) per record.
- `slot 15` (`0x8205e0`, **45 wire reads, 90 wire bytes = `0x5a`**; obfuscated memory setters `sub_404xxx`/`sub_405xxx` store values into `[this+off]`):

| # | Wire offset | Type | S1 dest | S2 field (`tbl2/classes.rs:4435-4530`) |
| --- | ---: | --- | --- | --- |
| 0 | `+0x00` | `u16` | setter `0x404e60` (`+0x04`) | `mLv_pri` |
| 1 | `+0x02` | `u32` | direct `[edi+0x68]` | `mMaxHp` |
| 2 | `+0x06` | `u32` | setter `0x4042f0` (`+0x10`) | `mAtk_pri` |
| 3 | `+0x0a` | `u32` | direct `[edi+0x70]` | `mWepAtk` |
| 4 | `+0x0e` | `u32` | setter `0x404440` (`+0x14`) | `mDef_pri` |
| 5 | `+0x12` | `u32` | setter `0x404e90` (`+0x18`) | `mMAtk_pri` |
| 6 | `+0x16` | `u32` | direct `[edi+0x74]` | `mWepMAtk` |
| 7 | `+0x1a` | `u32` | setter `0x404ef0` (`+0x1c`) | `mMDef_pri` |
| 8 | `+0x1e` | `u32` | setter `0x4052c0` (`+0x20`) | `mStrength_pri` |
| 9 | `+0x22` | `u32` | setter `0x405260` (`+0x2c`) | `mStanPower_pri` |
| 10 | `+0x26` | `u32` | setter `0x404350` (`+0x30`) | `mConstitution_pri` |
| 11–15 | `+0x2a..+0x32` | `5 × i16` | setters `0x404a50..0x404410` (`+0x40..+0x48`) | `mFireResist_pri..mDarkResist_pri` |
| 16–40 | `+0x34..+0x4c` | **`25 × u8`** | setters `0x405200..0x404f10` (`+0x4a..+0x62`) | `mSpreadResist_pri..mMDefDownResist_pri` |
| 41 | `+0x4d` | `u32` | direct `[edi+0x6c]` | `mGuardDef` |
| 42 | `+0x51` | `f32` | direct `[edi+0x7c]` (`[eax+0x24]`) | `mReturnTerritoryContTime` |
| 43 | `+0x55` | `u8` | direct `[edi+0x80]` | `mBeardownEffective` |
| 44 | `+0x56` | `u32` | direct `[edi+0x78]` | `mGuardCounterCnt` |

- **Delta vs S2 v10 (47 fields, 92 B):** **Omits `mErosionResist_pri: u8` and `mItemSealResist_pri: u8`** (2 B shorter per record).
- **Note:** Setter `0x4050b0` (`+0x4f`) is immediately followed by getter `0x462ce0` (anti-cheat check, no wire read). *(Corrects prior `season1-layouts.md` §2 #7, which miscounted 25 `u8`s as 27.)*

---

## 3. `rJobBaseParam` v262 (`.jobbase`)

- `slot 20` (`0x463920`): `count: u32` (`sub_849850`), allocates `count * 0x68` (`0x45dcc0`), calls `slot 15` (`0x463980`) per record.
- `slot 15` (`0x463980`, **43 wire reads, 93 wire bytes = `0x5d`**; every setter is paired with a getter check `0x461xxx`–`0x463xxx`, no extra wire reads):

| # | Wire offset | Type | S1 setter (`this+off`) | S2 field (`tbl2/classes.rs:4662-4753`) |
| --- | ---: | --- | --- | --- |
| 0 | `+0x00` | `u16` | `0x404e60` (`+0x04`, 2 B) | `mLv_pri` |
| 1 | `+0x02` | `u64` | `0x404990` (`+0x08`, 8 B, `[eax+0x0c]`) | `mExp_pri` |
| 2–11 | `+0x0a..+0x2e` | `10 × u32` | `0x4042f0, 0x404440, 0x404e90, 0x404ef0, 0x4052c0, 0x404960, 0x405110, 0x405260, 0x404350, 0x404c20` (`+0x10..+0x34`) | `mAtk_pri..mGuts_pri` |
| 12 | `+0x32` | `u64` | `0x404d40` (`+0x38`, 8 B, `[eax+0x0c]`) | `mJobPoint_pri` |
| 13–17 | `+0x3a..+0x42` | `5 × i16` | `0x404a50, 0x404d10, 0x405350, 0x404cb0, 0x404410` (`+0x40..+0x48`) | `mFireResist_pri..mDarkResist_pri` |
| 18–42 | `+0x44..+0x5c` | **`25 × u8`** | `0x405200..0x404f10` (`+0x4a..+0x62`) | `mSpreadResist_pri..mMDefDownResist_pri` |

- **Delta vs S2 v263 (45 fields, 95 B):** **Omits `mErosionResist_pri: u8` and `mItemSealResist_pri: u8`** (2 B shorter per record).
- *(Corrects prior `season1-layouts.md` §2 #8, which miscounted 25 `u8`s as 27.)*

---

## 4. `rOmParam` v54 (`.omp`)

- Outer `load` (`0x84aa10` → `0x84aa50`): magic `TBL\0` (`4997716`), version `54` (`u16`), ignored `dmy: u16`, `count: u32`, allocates `count` × 384 B, calls `cOmParam::load` (`0x84ab30`).
- `cOmParam::load` (`0x84ab30`, **335 wire bytes = `0x14f`** vs S2 351 B = `0x15f`):
  - `i32` (`+4`, `mOmID`)
  - `4 × u64` (`+208..+232`: `mrModel, mrObjCollision, mrMotionList, mrSoundMotionSe`)
  - `3 × u32` (`+8, +12, +16`: `mUnitDTIID, mUseComponent, mOmSetType`)
  - `2 × u64` (`+248, +240`: `mrEffectProvider, mrSoundRequest`)
  - `u32` (`+24`: `mReqSeFlag`)
  - `8 × i32` (`+352, +368, +356, +372, +360, +376, +364, +380`: `FxSe[4]`)
  - **`8 × u64`** (`+256, +264, +272, +288, +280, +296, +336, +344`: `mrSwingModel, mrSoftBody, mrRigidBody, mrBrRigidBody, mrBrModel, mrBrSoftBody, mrCaught, mrZone`) — **S2 has `10 × u64` here!**
  - `u32` (`+20`), `u32` (`+64`), `f32` (`+68`), `bool` (`+76`), `V3` (`+80`), `7 × f32` (`+96, +100, +104, +108, +120, +124, +136`), `V3` (`+144`), `bool` (`+172`, `mbNav`), `V3` (`+176`), `V3` (`+192`), `bool` (`+160`, `mbAtk`), `u32` (`+164`), `i32` (`+168`), `f32` (`+112`), `f32` (`+116`), `u32` (`+132`), `i32` (`+40`), `V3` (`+48`), `u32` (`+32`), `u32` (`+128`), `4 × u64` (`+304..+328`), `u32` (`+72`).
- **Delta vs S2 v56 (`crates/ddon-schema/src/om_param.rs:109-112`):** **Omits `mrOmZone: u64` (`0x170`) and `mrJointInfo: u64` (`0x178`)** (16 B shorter per record).
- **Why live `01010004` failed at byte `0x101`:** Header (12 B) + fields up to `mKeyOfs` (245 B) = **`257 = 0x101`**, which is S2's `mbNav: bool`. In S1 v54, `mbNav` is at `0xf1` (`0x101 - 0x10`), so byte `0x101` is byte +3 (the exponent/sign byte `0x42`) of `mNavOBBExtent.x: f32`.

*(Corrects prior `season1-layouts.md` §2 #15.)*

---

## 5. `rPawnAIAction` v52 (`.paa`)

### 5.1 Header & Record (`0x84e000` → `0x84dfa0`, `0x84e030` → `0x84de40`)
- **`slot 20` (`0x84e000`):** reads **2 × `u32`** (both discarded — matches S2 `PawnAIActionHead`), then calls `0x84dfa0` (`count: u32`, allocates `count * 0x80`, calls `slot 15` = `0x84de40`).
- **Record (`0x84de40`):**
  1. `u32` (`+0x04` `mPawnActID`)
  2. `cBitSet` (`+0x08` `mGroup`: `u32` len + `len * 4` B)
  3. `f32` (`+0x18` `mLifeFrame`), `f32` (`+0x1c` `mStandOffFrame`)
  4. `cBitSet` (`+0x34` `mPawnAIActComCtrlFlag`)
  5. `u32` (`+0x38` `mPawnAIActComCtrlOrderID`)
  6. `cBitSet` (`+0x3c` `mPawnAIActCancelFlag`)
  7. `sub_84CCE0` (`+0x20` `mpActInters`: `u32` count × (`u32` id, `u32` dti_id; if `dti_id != dword_1C71124`, `sub_F96DA0(dti_id)->newInstance()->vtable[+0x20](reader)`))
  8. `cBitSet` (`+0x44` `mPawnAIActComEnableFlag`)
  9. `cBitSet` (`+0x48` `mPawnAIActComDisableFlag`)
  10. `u32` (`+0x5c` `mProperTargetType`)
  11. **`4 × f32`** (`+0x60, +0x64, +0x68, +0x6c`: `mStaminaRateMin, mStaminaRateMax, mSupportHpRateMin, mSupportHpRateMax`) — **S2 has `10 × f32` here!**
  12. `cBitSet` (`+0x70` `mSupportPawnActFlag`)
  13. `u32` (`+0x40` `mEnableJobFlag`), `i32` (`+0x4c` `mUseRate`), `f32` (`+0x50` `mUseRangeMin`), `f32` (`+0x54` `mUseRangeMax`), `u32` (`+0x58` `mEnableJobCharge`), `i32` (`+0x78` `mJustRangeActNo`), `i32` (`+0x7c` `mJustRangeJob`), `u32` (`+0x74` `mAIPawnGroupThinkID`).
- **Delta vs S2 v68 (`tbl2/classes.rs:7503-7564`):** **Omits the 6 `mUseRateFromStamina*` `f32`s (`VeryLow, Low, MiddleLow, MiddleHigh, High, VeryHigh` = 24 B shorter)**! This directly caused `a bit set's word count at byte 0x15a runs past the end` when parsing `mSupportPawnActFlag`.

### 5.2 All `cPawnActInter*` DTI Subclasses (`48` DTI strings; `45` concrete, `3` base/mgr)

`DTI ID = (~crc32(name)) & 0x7fffffff`. **40 concrete classes match S2 identically**; **5 differ**; **7 S2-only classes do not exist in S1**:

**Differing `cPawnActInter*` classes (5):**

| DTI ID | Class | S1 `load` EA | S1 Wire Sequence | S2 Delta |
| --- | --- | --- | --- | --- |
| `0x628ed103` | `cPawnActInterActChant` | `0x6cd1d0` | `f32, u32, u32, u32, u32, f32, u32, bytes` | Omits trailing `u32` (shares `0x6cd1d0` with `ActArrow`). |
| `0x683779d5` | `cPawnActInterEnemyClimbAttack` | `0x6cd370` | `f32, u32, u32, u32, u8/b` | Omits trailing `u8/b`. |
| `0x7094d555` | `cPawnActInterEnemyClimbMove` | `0x6cd2e0` | `f32, u32` | Omits trailing `u32, bytes` (`cBitSet`). |
| `0x0d52f543` | `cPawnActInterRecover` | `0x6cd2e0` | `f32, u32` | Omits trailing `u8/b`. |
| `0x5b227e77` | `cPawnActInterSearchCorePoint` | `0x6cd600` | `f32, u32` | Omits trailing `u32, bytes` (`cBitSet`). |

**Matching concrete `cPawnActInter*` classes (40):**
`ActArrow` (`0x3998484a`, `0x6cd1d0`), `ActArrowChange` (`0x02026ce3`, `0x6cd0a0`), `ActBindAnchor` (`0x214d5323`, `0x6cd0d0`), `ActCircleCancel` (`0x1d83ce2b`, `0x6cd1d0`), `ActElementArrow` (`0x3c0ed14c`, `0x6cd1d0`), `ActElementChange` (`0x2cba3882`, `0x6cd160`), `ActEnchant` (`0x06209b03`, `0x6cd180`), `ActLight` (`0x0ab5fa83`, `0x6cd1b0`), `ActNo` (`0x0edfccc3`, `0x6cd1d0`), `ActProvoke` (`0x2fbdde9a`, `0x6cd1d0`), `ActRapid` (`0x0d146f5f`, `0x6cd1d0`), `AtkHerald` (`0x6de0bd58`, `0x6cd240`), `AutoMotion` (`0x065a2d17`, `0x6cd270`), `Base` (`0x7688e560`, `0x6cd2e0`), `Break` (`0x294fb3da`, `0x6cd2e0`), `CliffClimb` (`0x379d0e00`, `0x6cd2e0`), `ClimbBegin` (`0x0927daf3`, `0x6cd2e0`), `Common` (`0x374bac3f`, `0x6cd310`), `Damage` (`0x436f8802`, `0x6cd2e0`), `EnemyClimb` (`0x335da73a`, `0x6cd340`), `Escape` (`0x774f6ce0`, `0x6cd3e0`), `EscapeNotice` (`0x47194da7`, `0x6cd410`), `Free` (`0x7b12dac9`, `0x6cd2e0`), `Guard` (`0x0a21f0cc`, `0x6cd440`), `GuardCancel` (`0x5b7fa2f8`, `0x6cd2e0`), `Hold` (`0x29f61606`, `0x6cd2e0`), `HoldWait` (`0x410cad8e`, `0x6cd2e0`), `IfLen` (`0x227e0ee7`, `0x6cd490` → `0x7dcdd0`: `f32, u32, 5 × f32`), `Lantern` (`0x51488119`, `0x6cd4c0`), `Move` (`0x59022c79`, `0x6cd520`), `MoveEnergySpot` (`0x445ed00c`, `0x6cd2e0`), `MoveJump` (`0x4c9c2e54`, `0x6cd580`), `Reload` (`0x701f123b`, `0x6cd5d0`), `Rot` (`0x2d0220ed`, `0x6cd2e0`), `StandOff` (`0x5746129a`, `0x6cd630`), `StandOffHmEm` (`0x5369572e`, `0x6cd660`), `TalkToPl` (`0x3db4f26e`, `0x6cd2e0`), `Wait` (`0x4bd298e4`, `0x6cd6c0`), `WaitFootwork` (`0x3e9e7cc6`, `0x6cd2e0`), `Warp` (`0x65899767`, `0x6cd2e0`).

**Non-record / S1-only (3):** `cPawnActInterDisableMgr` (`0x4a1ee0c0`, empty `load` `0xf97070`), `cPawnActInterIn` (`0x5efe9b87`), `cPawnActInterface` (`0x131acf58`).
**Absent in S1 (S2-only, 7):** `ActChargeMove`, `ActMedalChange`, `MoveAlchemyTrap`, `MoveLightingAnchor`, `MoveReksElement`, `PhotoAction`, `SearchMaskPoint`.

*(Note: `f32` vs `u64` was only ambiguous in the automated first-pass scan for `[eax+off]; call eax`; `0x6cd1d0`, `0x6cd1b0`, `0x6cd520`, `0x6cd660`, `0x6cd6c0`, `0x6cd490`/`0x7dcdd0` were all individually decompiled and verified as `f32` = `[eax+0x24]`. Note `cPawnActInterActBindAnchor` was matched via `ctor=0x6c3a40 -> vt=0x179973c -> ld=0x6cd0d0`: `<0x6cd1d0>, u32, f32, u32, bytes, u8/b, f32, f32`.)*

---

## 6. `rPriorityThink` v40 (`.ptk`)

- `slot 20` (`0x859530`): reads `magic_act: u32` (`+0x08`, matches `PriorityThinkHead`), calls `0x8594d0` (`count: u32`, calls `slot 15` = `0x859550`).
- `slot 15` (`0x859550`):
  1. `sub_84EE30(reader, a2+1)` — `u32` count × (`u32` dti_id, `sub_F96DA0(dti_id)->newInstance()->vtable[+0x18](reader)`)
  2. `i32` (`a2[6]`), `u32` (`a2[7]`), `cBitSet` (`a2+8`), `cBitSet` (`a2+16`), `u32` (`a2[17]`). **Matches S2 record identically.**
- **All `cPrioThkCmd*` DTI Subclasses (`71` total):**
  - **69 match S2 identically** (verified individually including loop counts: `RetFreeParam` `0x8593f0` = `4 × f32`, `AddPartyOcd` `0x858950` = `bool, u32, f32, u32, u32[16], u32[16]`, `ConFollowArea` `0x858af0` = `u32, u32, 6 × f32, bool`, `AddPartyHp` `0x858780`, `AddPartyHpForShift` `0x858860`, `RetActGroup` `0x859250`, `RetActInter` `0x859300`, `RetGoto` `0x859420`).
  - **2 genuinely differ from S2:**

| DTI ID | Class | S1 `load` EA | S1 Wire Sequence | S2 Delta |
| --- | --- | --- | --- | --- |
| `0x33558939` | `cPrioThkCmdAddHiPrioEnemy` | `0x858430` | `u8/b` | **Omits trailing `u32`.** |
| `0x7456e51e` | `cPrioThkCmdAddPartyStamina` | `0x8589f0` | `bool, u32, f32, u32, f32, f32` | **Omits trailing `u8/b`.** |

  - **Absent in S1 (S2-only, 9):** `AddBreakTarget`, `AddErosionRequest`, `ConSpotExt`, `IsCanErosionRescue`, `IsImpactForce`, `IsPartyJob`, `IsPhotoAct`, `IsReleaseAlchemy`, `RetActGoldBurst`.
- **Why live `01010004` failed (`CPrioThkCmd: the magic is 2 at byte 0xa52`):** Stream desynchronization from `cPrioThkCmdAddHiPrioEnemy` (4 B shorter) and/or `cPrioThkCmdAddPartyStamina` (1 B shorter).

---

## 7. `rItemList` v47 (`.ipa`)

- `rItemList::load` (`0x825410`) and `rItemList::save` (`0x826420`):
  - Magic `ipa\0` (`0x00617069`, `u32`)
  - Version **`47` (`0x2f`, `u32`)**
  - **`count: u32`** — **NO 6 pool-size `u32`s!**
  - `count` × `rItemParam` (284 B = `0x11c` in memory; `vtable = 0x17c6700`, `load` = `0x8254f0`, `save` = `0x824f90`, ctor `0x8218f0`).
- **Complete `rItemParam::load` (`0x8254f0..0x82613c`, flat — NO `rParam`/`rVsEnemyParam`/`rWeaponParam`/`rProtectorParam`/`rEquipParamS8` sub-pools!):**

| Fields | Wire offset | Count × Type | S1 member offsets |
| --- | ---: | --- | --- |
| 0–4 | `+0x00` | `5 × u32` | `+0x04..+0x14` |
| 5–6 | `+0x14` | `2 × bool` | `+0x18..+0x19` (`setnz`) |
| 7–10 | `+0x16` | `4 × u8` | `+0x1a..+0x1d` |
| 11 | `+0x1a` | `u16` | `+0x1e` |
| 12–13 | `+0x1c` | `2 × u8` | `+0x20..+0x21` |
| 14–17 | `+0x1e` | `4 × u32` | `+0x24..+0x30` |
| 18 | `+0x2e` | `bool` | `+0x34` (`setnz`) |
| 19 | `+0x2f` | `u32` | `+0x38` |
| 20–23 | `+0x33` | `4 × u8` | `+0x47..+0x4a` |
| 24 | `+0x37` | `u32` | `+0x4c` |
| 25–26 | `+0x3b` | `2 × u16` | `+0x5a..+0x5c` |
| 27 | `+0x3f` | `bool` | `+0x5e` (`setnz`) |
| 28–31 | `+0x40` | `4 × u8` | `+0x5f..+0x62` |
| 32–36 | `+0x44` | `5 × u32` | `+0x64..+0x74` |
| 37–51 | `+0x58` | **`15 × u16`** | `+0x78..+0x94` |
| 52 | `+0x76` | `u8` | `+0x96` |
| 53–67 | `+0x77` | **`15 × u16`** | `+0x98..+0xb4` |
| 68–72 | `+0x95` | `5 × u8` | `+0xf6..+0xfa` |
| 73–76 | `+0x9a` | `4 × u16` | `+0xc0..+0xc6` |
| 77–80 | `+0xa2` | `4 × u32` | `+0xc8..+0xd4` |
| 81–82 | `+0xb2` | `2 × u16` | `+0xd8..+0xda` |
| 83–87 | `+0xb6` | `5 × i16` | `+0xdc..+0xe4` |
| 88–111 | `+0xc0` | **`24 × u8`** | `+0xe6..+0xfd` |
| 112 | `+0xd8` | `u8` | `+0xfe` |
| 113 | `+0xd9` | `u32` count | `+0x104` (sub-record list!) |

  - **Sub-record (`0x826150`, vtable `0x17c66b8`, stride `0x10`):** `u32` (`+0x04`), `u32` (`+0x08`), NUL-terminated string (`sub_FAB880(buf, 256)`).
  - **Total fixed scalar bytes per item:** `217` (`0xd9`) + `4` (`count`) + `count × (8 + cstr)`.
- **Comparison vs S2 v58 (`crates/ddon-schema/src/item_list.rs`):** Completely different flat representation in S1 v47 (no pool headers, no category-switched weapon/protector/equip_s8 records). Recommend adding a dedicated `ItemList::V47(FlatItems)` variant in `item_list.rs` (note: field names can be kept structural/offset-based unless S1 headers are obtained).

*(Note: `rItemParam::save` `0x824f90` was not decoded past its prologue due to a function boundary jump; `rItemParam::load` `0x8254f0..0x82613c` was decoded completely to `retn 4`.)*

---

## 8. `rLayout` v82 (`.lot`)

- **Header (`0x82d440`):**
  1. Magic `lot\0` (`0x00746f6c`, `u32`)
  2. Version **`82` (`0x52`, `u32`)**
  3. **`0x101` (`257`, `u32`)** — extra word absent in S2 v117!
  4. `mSetInfoNeedNums`: **`0x58` = 88 bytes = `22 × u32`** (`readBytes` into `[ebx+0x170..0x1c8]`) — **same 22 `u32` length as S2 v117!** (22 pool init calls `0x82bb20`..`0x82c160`, `[ebx+0x170]`..`[ebx+0x1c4]` — earlier report counted 23 by including the `memset`.)
  5. `count: u32`, then `count` × `SetInfo::load` (`0x82cfd0`, vtable `0x17c7c2c`, stride `0x14`):
     - `mID: i32` (`+0x08`)
     - `kind: i32` (`+0x18`) → `sub_7D21B0(kind)` (`if (a1 < 0x16) return off_1BA9060[a1]; else return NULL;`)
     - Calls `cSetInfo*::load` at **`vtable+0x18`** (`0x82d42d`).
  6. `sub_82CC40` and `sub_82CD30` are **pure filename/path parsing post-processing** (`sub_FBD7F0`, `_strstr`, `sub_82CEA0`), **NOT wire reads**.

- **All 21 `SetInfoDtiTable` classes (`off_1BA9060[0..22]`; slot `21` is `NULL`):**

| Kind | DTI ID | Class | S1 `load` EA | S1 Wire Layout (own fields, then base) | Delta vs S2 (`stage_layout/set_info.rs`) |
| ---: | --- | --- | --- | --- | --- |
| 0 | `0x7a27f7cb` | `cSetInfoOm` | `0x791790` | `5×bool/u8, 4×u32, 2×bool/u8, 3×u16, u32, Coord` | **Omits `mAreaReleaseNo: u16`, `mAreaReleaseON: bool`, `mAreaReleaseOFF: bool`, `mIsNoSbc: bool`, `mIsMyQuest: bool`** (5 fewer fields; S1 offsets `+0x44..+0x5c` = `mInitMtnNo, mAreaMasterNo, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag`). |
| 1 | `0x0c9ed9bc` | `cSetInfoEnemy` | `0x78bc70` | `i32, i32, u32, i32, Coord` (`0x78aac0`) | **Omits `mReturnPoint2nd: bool`.** |
| 2 | `0x26590a06` | `cSetInfoNpc` | `0x78caf0` | `i32, cstr, V3, 4×bool/u8, 2×u16, 7×bool/u8, Coord` (`0x78aac0`) | **Extra `V3` (`+0x40`) right after `mFilePath: cstr`!** |
| 3 | `0x28a407ee` | `cSetInfoGeneralPoint` | `0x78bf90` | `Coord, f32, i32, i32` | Identical. |
| 4 | `0x369a4533` | `cSetInfoOmGather` | `0x791c70` | `u32, u32, Om` | **Omits `mIsGatherEnemy: bool`.** |
| 5 | `0x055e1b0b` | `cSetInfoOmLadder` | `0x791ce0` | `u32, Om` | Identical. |
| 6 | `0x44a95971` | `cSetInfoOmWarp` | `0x791f10` | `5×cBitSet (u32+bytes), 3×u32, Om` | Identical. |
| 7 | `0x0e6d7163` | `cSetInfoOmTreasureBox` | `0x791e70` | `u32, u32, Om` | **Omits `mIsGatherEnemy: bool`.** |
| 8 | `0x09905dd8` | `cSetInfoOmBoard` | `0x791940` | `u32, Om` | Identical. |
| 9 | `0x153ea46d` | `cSetInfoOmCtrl` | `0x791a90` | `u32, bool, u32, 4×(u16, u16, u16, u32, u32, i32, u64), i32, i32, Om` | Identical (verified `mrFSMCam: u64` at `0x791b32`). |
| 10 | `0x1f054c56` | `cSetInfoOmElfSW` | `0x791c20` | `u32, Om` | Identical. |
| 11 | `0x6c4c0a1b` | `cSetInfoOmFall` | `0x791c40` | `f32, Om` | Identical. |
| 12 | `0x312387ef` | `cSetInfoOmLever` | `0x791d00` | `bool/u8, i32, u64, Om` | Identical. |
| 13 | `0x42412cd6` | `cSetInfoOmRange` | `0x791da0` | `f32, u32, bool/u8, bool/u8, Om` | Identical. |
| 14 | `0x2c9772d0` | `cSetInfoOmText` | `0x791e30` | `3×u32, Om` | Identical. |
| 15 | `0x04e93ae1` | `cSetInfoOmWall` | `0x791ea0` | `u32, 4×V4 (0x792540), V3, Om` | Identical. |
| 16 | `0x72b11fa3` | `cSetInfoOmHakuryuu` | `0x791ca0` | `u32, Om` | Identical. |
| 17 | `0x1df9813a` | `cSetInfoOmDoor` | `0x791b70` | `bool/u8, V3, f32, 3×u32, Om` | **Omits `mQuestID: u32` and trailing duplicate `mQuestFlag: u32`.** |
| 18 | `0x42a406a5` | `cSetInfoOmBowlOfLife` | `0x791960` | `5×bool/u8, u32, 3×u16, Om` | Identical. |
| 19 | `0x5c89956f` | `cSetInfoOmNav` | `0x791d60` | `V3, Om` | Identical. |
| 20 | `0x3e34abb9` | `cSetInfoOmHeal` | `0x791cc0` | `u32, Om` | Identical. |
| 21 | `0x00000000` | `NULL` | — | — | Table terminator (S2's 6 unslotted kinds `21..26` absent). |

- **`cSetInfoCoord::load` (`0x78b4e0`):** `mName: cstr`, `mUnitID: i32`, `mPosition: V3`, `mAngle: V3`, `mScale: V3`, `mAreaHitNo: i32` — **identical** to S2 (`cSetInfoCharacter::load` `0x78aac0` tail-jumps straight to `0x78b4e0`).

*(Note: verify `cSetInfoNpc`'s `V3` at `+0x40` against a live S1 `.lot` file containing an NPC record — `0x78cb45` definitely invokes `[reader+0x30]` `readV3`.)*

---

## 9. `rLayoutGroupParamList` v51 (`.gpl`)

- **Header (`0x831aa0..0x831e90`):**
  1. Magic `gpl\0` (`0x006c7067`, `u32`)
  2. Version **`51` (`0x33`, `u32`)**
  3. **`0x101` (`257`, `u32`)** — extra word absent in S2 v64!
  4. `mGroupList`: `u32` count + `count * 4` bytes (read via `[eax+0x38]` into `[esi+0x68]`) — **identical to S2 v64.**
  5. `groupNum: u32` (`[esi+0x868]`). If `0`, load ends and returns `true`.
  6. **`NeedAllocCountInfo`: `0x2c` = 44 bytes = `11 × u32`** (S2 v64 has `9 × u32` = `0x24` B!).
- **All 12 pools initialized in `0x831bfa..0x831e15`:**

| Pool | Count source | Helper EA | Stride | Class |
| --- | --- | --- | ---: | --- |
| Groups | `groupNum` | `0x82dd10` | `0x150` (336 B) | `cGroupParam` (vt `0x17c7e20`) |
| 0 | `NeedAllocCountInfo[0]` (`+0x00`) | `0x82dfd0` | `0x0c` (12 B) | `cID` (vt `0x1798f78`) |
| 1 | `NeedAllocCountInfo[1]` (`+0x04`) | `0x82e010` | `0x18` (24 B) | `cLifeArea` (vt `0x1798f5c`) |
| 2 | `NeedAllocCountInfo[2]` (`+0x08`) | `0x82da80` | `0x40` (64 B) | `AreaHitShape` (vt `0x175e0b4`) |
| 3 | `NeedAllocCountInfo[3]` (`+0x0c`) | `0x82dbd0` | `0x70` (112 B) | `nZone` Area (type `1`) |
| 4 | `NeedAllocCountInfo[4]` (`+0x10`) | `0x82dcd0` | `0x20` (32 B) | `nZone` Sphere (type `2`) |
| 5 | `NeedAllocCountInfo[5]` (`+0x14`) | `0x82dc50` | `0x40` (64 B) | `nZone` Cylinder (type `3`) |
| 6 | `NeedAllocCountInfo[6]` (`+0x18`) | `0x82dc10` | `0x40` (64 B) | `nZone` Cone (type `6`) |
| 7 | `NeedAllocCountInfo[7]` (`+0x1c`) | `0x82db90` | `0x40` (64 B) | `nZone` AABB (type `8`) |
| 8 | `NeedAllocCountInfo[8]` (`+0x20`) | `0x82dc90` | `0x70` (112 B) | `nZone` OBB (type `9`) |
| **9** | **`NeedAllocCountInfo[9]` (`+0x24`)** | **`0x82dac0`** | **`0x2c` (44 B)** | **Extra optional group sub-obj (vt `0x17c7e0c`, `sub_831110`)** |
| **10** | **`NeedAllocCountInfo[10]` (`+0x28`)** | **`0x82db30`** | **`0x20` (32 B)** | **Extra sub-obj elements (vt `0x17c7ddc`: `V3` + `f32`)** |

- **Group dispatch loop (`0x831e37..0x831e75`):** scans first `0x200` (512) words of `mGroupList`; for each word with sign bit set (`& 0x80000000`), calls `cGroupParam::load` (`vtable+0x24` = `0x831210`).
- **`cGroupParam::load` (`0x831210`):**
  - Identical to S2 `layout_group/group.rs` from `mDataCommon` through `mKillAreaList`:
    - `mDataCommon: u32`, `List<cID>` (`0x831870`: `4 × u32`), `load_lot_flag: Bool32`, `data_lot_flag: u32`, `load_layout_flag: Bool32`, `quest_no: u32` (`sub_6C32B0`), `layout_flag_no: u32` (`sub_6C3270`), `random_only: Bool32`, `stage: Bool32`, `load_stage_no: u32`, `area_hit: Bool32`, `List<AreaHitShape>`, `simple_ev: Bool32`, `set_max: i32`, `delete_lot_flag: Bool32`, `delete_layout_flag: Bool32`, `List<cLifeArea>` (`0x8318d0`: `List<AreaHitShape>`), `kill_area_type: i32`, `List<AreaHitShape>`.
  - **S1 extra trailing optional block (`0x831210` lines 378–405):**
    - Reads **`has_extra: bool` (1 B)**.
    - If non-zero: calls **`sub_831110`**, which reads **`u32` count**, then `count` × **`(V3, f32)`** (16 wire bytes each).
- **`AreaHitShape::load` (`0x4203c0`):** **Identical** to S2 (`mName: cstr`, `mCheckAngle: f32`, `mCheckRange: f32`, `mCheckToward: f32`, `mAngleFlag: bool`, `mTowardFlag: bool`, `shape_type: i32`, `switch` on `{1, 2, 3, 6, 8, 9}` → `mpZone->loadBinary` at `vtable+0x34`).

---

## 10. Bonus Quick Checks

### 10(a) `rEffectProvider` v16 — 10th string class (`dword_1C45CB0`)
Verified directly from static DTI registrations:
- `dword_1C9020C` (`0x172ede0`, size 152) = **`"rEffectList"`** (slots `0..7`)
- `dword_1C90230` (`0x172ee20`, size 160) = **`"rEffect2D"`** (slot `8`)
- **`dword_1C45CB0` (`0x16f39b0`, size 256) = `"rDDOProjectionTexture"`** (slot `9` / 10th 64-byte string)

### 10(b) `rWarpLocation` v304 (`.wal`)
- DTI registered at `0x16fd0f0` (`"rWarpLocation"`, size 112); `cWarpLocation` string at `0x17d0840` (`0x16fd0bd`).
- `slot 19` (`0x87c0e0`): returns `304` (`0x130`).
- `slot 20` (`0x87c170`): reads `count: u32`, allocates `count * 0x18` (24 B/entry, `0x87bf90`), calls `slot 15` (`0x87c1d0`).
- `slot 15` (`0x87c1d0`) exact ordered wire reads (**20 wire bytes** vs S2 v352 29 bytes):
  1. `+0x04`: `u32` (`[edi+0x08]`)
  2. `+0x08`: `u32` (`[edi+0x08]`)
  3. `+0x0c`: `i32` (`[edi+0x18]`)
  4. `+0x10`: `u32` (`[edi+0x08]`)
  5. `+0x14`: `u16` (`[edi+0x04]`)
  6. `+0x16`: `u16` (`[edi+0x04]`)
- **Note on semantics:** `0x87c100` (`slot 10`) and `0x87bf90` were not decompiled, and `"mMapPosX"` does not appear in `.rdata` (stripped reflection names). Compared with S2 `CWarpLocation` (`mId: u32, mSortNo: u32, mAreaId: u32, mSpotId: u32, mStageNo: i32, mPosNo: u32, mMapPosX: u16, mMapPosY: u16, mIconType: u8`), S1 cleanly matches **`(id/area/spot?): u32, (area/spot?): u32, mStageNo: i32, mPosNo: u32, mMapPosX: u16, mMapPosY: u16`** — confirming which two of `{mId, mSortNo, mAreaId, mSpotId}` occupy `+0x04` and `+0x08` requires correlating live `01010004` `.wal` rows against `.ams`/`.sti` data.

---

## Cleanup Verification

- Source database `D:/research/DDON-binaries/IDA9.5/PC_DDON_01010004_2015_10_15/DDO_v1.1.0_unpacked.exe.i64` was never opened or modified.
- Private copy cleanup status: `Remove-Item -Recurse -Force D:/ddon-client-explorer/target/ida/s1_deep` removed `DDO_v1.1.0_unpacked.exe.i64` and all unlocked files, leaving only the 3 active IDA MCP headless worker lock files (`.id0`, `.id1`, `.nam`) held open by `idat` instance `d408cdb4824d` (`close_database` / `save_database` are disabled in this MCP server; remove `D:/ddon-client-explorer/target/ida/s1_deep` once the MCP worker releases it).
