# Season 1 Binary Audit: `rItemList::rItemParam` v47 and `rWarpLocation` v304

Read-only audit against `DDO_v1.1.0_unpacked.exe.i64` (reused existing open private copy `D:\ddon-client-explorer\target\ida\s1_deep\DDO_v1.1.0_unpacked.exe.i64`, `metapc` 32-bit x86, image base `0x400000`, `min_ea=0x401000`, `max_ea=0x255f000`). No database modifications were made. `target/ida/s1_deep` was pre-existing and left intact; no new private copy was created.

---

## 1. `rItemList` / `rItemList::rItemParam` v47 (`ItemParamV47`)

### Key functions and tables

| Symbol / Role | Address | Notes |
| --- | --- | --- |
| `rItemList` DTI init | `0x16f67b0` | Size `120` (`0x78`), DTI global `dword_1C46D38` |
| `rItemList::rItemParam` DTI init | `0x16f67f0` | Size `284` (`0x11c`), DTI vtbl `0x17c66f8`, global `dword_1C46D84` |
| `rItemList::rParam` DTI init | `0x16f6830` | Size `16` (`0x10`), DTI vtbl `0x17c66b0`, global `dword_1C46D5C` |
| `rItemList::rVsEnemyParam` DTI init | `0x16f6870` | Size `12` (`0x0c`), DTI vtbl `0x17c66d4`, global `dword_1C46DA8` |
| `rItemList::load` | `0x825410` | Reads magic `0x00617069` (`"ipa\0"`), version `47`, `u32` count (`+0x6c`), allocates `284 * count` (`+0x68`), calls `rItemParam` ctor (`0x8218f0`) and vtbl `+0x14` (`0x8254f0`) per item. No separate pools. |
| `rItemList::createIndexTable` | `0x821dd0` | Scans items, finds max `mItemId` (`+0x04`) into `+0x74`, allocates `4 * max_id` `u32` index table at `+0x70` initialized to `0xffffffff`, stores `table[item.mItemId] = idx`. (Called from `0x900611` after loading `RES_ID_ITEM_PARAM`.) |
| `rItemList::getItemList(id)` | `0x825070` | vtbl `0x17c6770`: returns `0` if `table == 0`, `id > max_id`, or `idx >= count`; else `mpItemList + 284 * idx`. Wrapped by `sub_8FE6D0` (`sItemManager + 0x88`). |
| `rItemList::getItemByIndex(idx)` | `0x8250f0` | vtbl `0x17c6774`: bounds-checked `mpItemList + 284 * idx`. |
| `rItemList::getItemNum()` | `0x8251b0` | vtbl `0x17c676c`: returns `this + 0x6c`. |
| `rItemParam` ctor | `0x8218f0` | Object vtbl `off_17C6714`. Defaults: `+0x19=0, +0x1a=1` (`mStackMax`), `+0x1b=1` (`mRank`), `+0x2c=1` (`mUseType`), `+0x5a=1` (`mIsUseLv`), `+0x5f=0, +0x60=1` (`mSex`), `+0x114=1`. |
| `rItemParam::createProperty` | `0x821ed0..0x824d9f` | Registers all 135 properties via `sub_409E70` with exact names, member offsets, and `MtProperty` type IDs. |
| `rItemParam::load` | `0x8254f0..0x82613c` | vtbl `+0x14`. Exact wire-order reader. |
| `rItemParam::save` | `0x8264b0..0x826ed2` | vtbl `+0x18`. Exact mirror of `load`. |
| `rItemParam::getEquipCategory` | `0x825000` | See exact logic below. |
| `rItemParam::isWeaponElement` | `0x8253c0` | Calls `sub_9004E0` on `getEquipCategory()`: matches `[1, 2]` (`dword_17DEFB4`). |
| `rItemParam::isProtectorElement` | `0x8252f0` | Calls `sub_8FF950` on `getEquipCategory()`: matches `[3, 4, 5, 6, 7, 8, 9, 10, 11]` (`dword_17DEFBC`). |
| `rItemParam::isSpecialEquip12` | `0x825370` | Returns `isProtectorElement && *(u8*)(this + 0x47) == 12`. |
| `rItemParam::isUseJob(job)` | `0x8251e0` | Returns `((1 << job) & *(u32*)(this + 0x4c)) != 0`. |
| `rItemParam::getPhysicalType` | `0x8251c0` | Reads `*(u8*)(this + 0x48)` (`mPhysicalType`); if `< 4`, maps through `byte_17C6F04[v]`, else returns `3`. |
| `rItemParam::getVsEm(kind)` | `0x825200` | Switch `1..=15` returning `mVsEm00..mVsEm0e` (`+0x78..+0x94`). |
| `rItemParam::checkEquipSubTable` | `0x825340` | Checks membership of `a2` in 5-`u32` row indexed by `mEquip` (`+0x47`) at `24931840`. |
| `rItemList::rParam::createProperty` | `0x824db0` | `+0x04`: `mKindType` (type 10, enum/s32), `+0x08`: `mParam` (type 6, u32), `+0x0c`: `mInfo` (type 14, string). |
| `rItemList::rParam::load` / `save` | `0x826150` / `0x826ee0` | Reads/writes `u32` `+0x04`, `u32` `+0x08`, then 256-byte max NUL-terminated string `+0x0c`. |

### `MtProperty` type IDs in `rItemParam::createProperty`

| Type ID | Meaning | Count |
| --- | --- | --- |
| `1` | Object/array pointer (`mItemParamList`) | 1 |
| `3` | `bool` (1 byte) | 24 |
| `4` | `u8` | 15 |
| `5` | `u16` | 44 |
| `6` | `u32` | 17 |
| `8` | `s8` (`i8`) — **currently typed `u8` in `ItemParamV47`** | 25 |
| `9` | `s16` (`i16`) | 5 |
| `10` | enum / `s32` (4 bytes) | 4 |

### Critical discrepancies found in current `crates/ddon-schema/src/item_list/season1.rs`

1. **First five fields do NOT match Season 2's order/names after `+0x08`:**
   - Current comment in `season1.rs` claims the first five members match Season 2's `rItemParam`. In fact:
     - `+0x04`: `mItemId` (`u32`) — matches
     - `+0x08`: `mNameId` (`u32`) — matches
     - `+0x0c`: **`mCategory`** (`s32`/enum, type 10) — currently mislabeled `mCategory2`
     - `+0x10`: **`mMaterialCategory`** (`s32`/enum, type 10) — currently mislabeled `mPrice`
     - `+0x14`: **`mPrice`** (`u32`) — currently mislabeled `mSortNo`
     - `mSortNo` in v47 is at **`+0x24`** (`u32`).
2. **Duplicate 5-byte serialization bug in Capcom's own `load`/`save` (`bytes_after_u16_runs`):**
   - `rItemParam::load` (`0x825a6d..0x825b4a`) and `rItemParam::save` (`0x8264b0`) **never serialize `mFallFireSav..mFallBlindSav` (`+0xb6..+0xbe`, 5 `u16`s)**.
   - Immediately after `mStanSav` (`+0xb4`, `u16`), both `load` and `save` serialize **5 `s8` bytes from `+0xf6..+0xfa` (`mFallFireDef..mFallBlindDef`)**.
   - Later (`0x825f04..0x825fb4`), the 25-byte `mPoisonDef..mFallMagicDefenceDef` (`+0xe6..+0xfe`) block reads into `+0xe6..+0xfe`, **overwriting `+0xf6..+0xfa`** on load.
   - Therefore `bytes_after_u16_runs: [u8; 5]` is a real on-wire duplicate copy of `mFallFireDef..mFallBlindDef` (type 8 / `i8`), preserved verbatim by `save` (on round-trip, save writes the post-overwrite `+0xf6..+0xfa` values in both slots).
3. **`mPoisonDef..mFallMagicDefenceDef` signedness:**
   - All 25 bytes at `+0xe6..+0xfe` are `MtProperty` type `8` (`i8`/`s8`), not `u8`. (Currently `field_e6: [u8; 24]` and `field_fe: u8`.)

### Complete wire-order layout of `rItemParam` v47 (`0x8254f0` & `0x8264b0`)

| Wire order | Mem offset | Width / Type | `createProperty` Name | `ItemParamV47` current field |
| --- | --- | --- | --- | --- |
| 1 | `+0x04` | `u32` (t=6) | `mItemId` | `item_id` (`mItemId`) |
| 2 | `+0x08` | `u32` (t=6) | `mNameId` | `name_id` (`mNameId`) |
| 3 | `+0x0c` | `u32`/enum (t=10) | `mCategory` | `category2` (**mislabeled `mCategory2`**) |
| 4 | `+0x10` | `u32`/enum (t=10) | `mMaterialCategory` | `price` (**mislabeled `mPrice`**) |
| 5 | `+0x14` | `u32` (t=6) | `mPrice` | `sort_no` (**mislabeled `mSortNo`**) |
| 6 | `+0x18` | `bool` (t=3) | `mIsSell` | `field_18` |
| 7 | `+0x19` | `bool` (t=3) | `mIsBazaar` | `field_19` |
| 8 | `+0x1a` | `u8` (t=4) | `mStackMax` | `field_1a[0]` |
| 9 | `+0x1b` | `u8` (t=4) | `mRank` | `field_1a[1]` |
| 10 | `+0x1c` | `u8` (t=4) | `mGrade` | `field_1a[2]` |
| 11 | `+0x1d` | `u8` (t=4) | `mIconColNo` | `field_1a[3]` |
| 12 | `+0x1e` | `u16` (t=5) | `mIconNo` | `field_1e` |
| 13 | `+0x20` | `u8` (t=4) | `mArrowNum` | `field_20[0]` |
| 14 | `+0x21` | `u8` (t=4) | `mTShieldStorage` | `field_20[1]` |
| 15 | `+0x24` | `u32` (t=6) | `mSortNo` | `field_24[0]` |
| 16 | `+0x28` | `u32` (t=6) | `mNameSortNo` | `field_24[1]` |
| 17 | `+0x2c` | `u32`/enum (t=10) | `mUseType` | `field_24[2]` |
| 18 | `+0x30` | `u32` (t=6) | `mAttackStatus` | `field_24[3]` |
| 19 | `+0x34` | `bool` (t=3) | `mIsUnUseLobby` | `field_34` |
| 20 | `+0x38` | `u32`/enum (t=10) | `mWepCategory` | `field_38` |
| 21 | `+0x47` | `u8` (t=4) | `mEquip` | `field_47[0]` |
| 22 | `+0x48` | `u8` (t=4) | `mPhysicalType` | `field_47[1]` |
| 23 | `+0x49` | `u8` (t=4) | `mElementType` | `field_47[2]` |
| 24 | `+0x4a` | `u8` (t=4) | `mEleSlot` | `field_47[3]` |
| 25 | `+0x4c` | `u32` (t=6) | `mIsUseJob` | `field_4c` |
| 26 | `+0x5a` | `u16` (t=5) | `mIsUseLv` | `field_5a[0]` |
| 27 | `+0x5c` | `u16` (t=5) | `mWeight` | `field_5a[1]` |
| 28 | `+0x5e` | `bool` (t=3) | `mIsUseNpc` | `field_5e` |
| 29 | `+0x5f` | `u8` (t=4) | `mColorNo` | `field_5f[0]` |
| 30 | `+0x60` | `u8` (t=4) | `mSex` | `field_5f[1]` |
| 31 | `+0x61` | `u8` (t=4) | `mModelParts` | `field_5f[2]` |
| 32 | `+0x62` | `u8` (t=4) | `mShieldStamina` | `field_5f[3]` |
| 33 | `+0x64` | `u32` (t=6) | `mModelTagId` | `field_64[0]` |
| 34 | `+0x68` | `u32` (t=6) | `mAttack` | `field_64[1]` |
| 35 | `+0x6c` | `u32` (t=6) | `mMagicAttack` | `field_64[2]` |
| 36 | `+0x70` | `u32` (t=6) | `mPowerRev` | `field_64[3]` |
| 37 | `+0x74` | `u32` (t=6) | `mShieldStagger` | `field_64[4]` |
| 38–52 | `+0x78..+0x94` | `u16[15]` (t=5) | `mVsEm00..mVsEm0e` | `field_78` |
| 53 | `+0x96` | `u8` (t=4) | `mSpirit` | `field_96` |
| 54–68 | `+0x98..+0xb4` | `u16[15]` (t=5) | `mPoisonSav..mStanSav` | `field_98` |
| 69–73 | `+0xf6..+0xfa` | `i8[5]` (t=8) | `mFallFireDef..mFallBlindDef` (buggy duplicate) | `bytes_after_u16_runs` |
| 74–77 | `+0xc0..+0xc6` | `u16[4]` (t=5) | `mFallAttackSav..mFallMagicDefSav` | `field_c0` |
| 78–81 | `+0xc8..+0xd4` | `u32[4]` (t=6) | `mChance, mDefense, mMagicDefense, mDurability` | `field_c8` |
| 82–83 | `+0xd8..+0xda` | `u16[2]` (t=5) | `mMaxHpRev, mMaxStRev` | `field_d8` |
| 84–88 | `+0xdc..+0xe4` | `i16[5]` (t=9) | `mFireEleDef..mDarkEleDef` | `field_dc` |
| 89–112 | `+0xe6..+0xfd` | `i8[24]` (t=8) | `mPoisonDef..mFallMagicAttackDef` | `field_e6` |
| 113 | `+0xfe` | `i8` (t=8) | `mFallMagicDefenceDef` | `field_fe` |
| 114 | `+0x104` | `u32` (t=6) + `rParam[n]` | `mParamNum`, `mItemParamList` | `field_104` |

Memory-only (derived / not serialized directly):
- `+0x3c..+0x46` (`bool[11]`): `mIsWepMain`, `mIsWepSub`, `mIsBodyWear`, `mIsLegWear`, `mIsHelmArmor`, `mIsBodyArmor`, `mIsArmArmor`, `mIsLegArmor`, `mIsAccesory`, `mIsJewelry1`, `mIsJewelry2`
- `+0x50..+0x58` (`bool[9]`): `mIsJob01..mIsJob09` — packed into `+0x4c` (`mIsUseJob`) on `save` as bits `1..=9` (`1 << job_id`, matching `sub_8251E0`)
- `+0xb6..+0xbe` (`u16[5]`): `mFallFireSav`, `mFallIceSav`, `mFallThunderSav`, `mFallSaintSav`, `mFallBlindSav` — never serialized

### Proven semantics for `Equipment` conversion and `ddon-gui`

- **Weapon vs protector vs non-equipment (`sub_825000`, `sub_8253C0`, `sub_8252F0`, `sub_9004E0`, `sub_8FF950`):**
  ```c
  // rItemParam::getEquipCategory (0x825000)
  if (mCategory != 3) return 13;       // not equipment (ITEM_CATEGORY_EQUIP == 3)
  if (mEquip >= 13)   return 13;       // not equipment
  if (mEquip == 12)   return 4;        // remapped to equip category 4 (sub_825370 detects this)
  return mEquip;
  ```
  - **Weapon** (`sub_8253C0` / `sub_9004E0`, `dword_17DEFB4`): effective equip category is `1` or `2`.
  - **Protector** (`sub_8252F0` / `sub_8FF950`, `dword_17DEFBC`): effective equip category is `3..=11` (note `mEquip == 12` remaps to `4`).
  - **Non-equipment**: `mCategory != 3 || mEquip >= 13` (also `mEquip == 0` is neither in `[1,2]` nor `[3..=11]` in v47!).
  - **Armour slot mapping (`sub_6FD810`)**: `3 -> 2, 4 -> 3, 5 -> 0, 6 -> 4, 7 -> 5, 8 -> 1, 9 -> 6, default -> 7`.
  - **Weapon/protector `Equipment` fields** (verified directly in `sub_6FF9F0:115-192`, `sub_6FEE40:23-62`, `sub_730430:67-97`):
    - `category`: `getEquipCategory()` (`mEquip` at `+0x47`, with `12 -> 4`, guarded by `mCategory == 3`)
    - `model_tag`: `mModelTagId` (`u32` at `+0x64`), passed to `sub_8CD7E0` / `sub_8CD780`
    - `model_parts`: `mModelParts` (`u8` at `+0x61`)
    - `color_no`: `mColorNo` (`u8` at `+0x5f`)
    - `weapon_category`: `Some(mWepCategory as u8)` for weapons (`mWepCategory` is `u32`/enum at `+0x38`; note `mWepCategory == 7` spawns quiver `10` at `sub_6FEE40:58-59`, matching Season 2's `WEAPON_CATEGORY_BOW`/`WEAPON_CATEGORY_QUIVER`).
- **GUI metadata fields** (all directly proven):
  - `mIconNo`: `+0x1e` (`u16`)
  - `mIconColNo`: `+0x1d` (`u8`)
  - `mIsUseLv`: `+0x5a` (`u16`)
  - `mRank`: `+0x1b` (`u8`)
  - `mGrade`: `+0x1c` (`u8`)
  - `mStackMax`: `+0x1a` (`u8`)
  - `mIsUseJob`: `+0x4c` (`u32` bitmask, bit `1..=9` = job `1..=9` per `sub_8251E0` and `sub_8264B0`)
  - `mSex`: `+0x60` (`u8`)
  - `mCategory`: `+0x0c` (`u32`/enum)
  - `mMaterialCategory`: `+0x10` (`u32`/enum)
  - `mPrice`: `+0x14` (`u32`)
  - `mSortNo`: `+0x24` (`u32`)
  - `mNameSortNo`: `+0x28` (`u32`)
  - `mIsSell` (`+0x18`, `bool`), `mIsBazaar` (`+0x19`, `bool`), `mIsUnUseLobby` (`+0x34`, `bool`), `mIsUseNpc` (`+0x5e`, `bool`)

### Unproven / caveat items for `rItemParam` v47

- Exact enum value names for `mMaterialCategory` (`+0x10`), `mUseType` (`+0x2c`), `mCategory` values other than `3` (equipment) and `4` (checked in `sub_901280`), and `mPhysicalType` table `byte_17C6F04` were not dumped (no string enum tables observed in `rItemParam::createProperty`).
- Meaning of `mEquip == 12` (remapped to `4` in `getEquipCategory`, singled out by `sub_825370`) is proven structurally (it is treated as protector category `4`) but its exact English label (e.g. body armor subtype / overcoat / costume) is not proven by strings in this pass.
- No live `.ipa` bytes were extracted to double-check `mEquip == 0` or `mWepCategory > 255` occurrences (`.ipa` resides inside `.arc` archives in `D:\DDON_01010004\nativePC`).

---

## 2. `rWarpLocation` v304 (`CWarpLocationS1`)

### Key functions and tables

| Symbol / Role | Address | Notes |
| --- | --- | --- |
| `cWarpLocation` DTI init | `0x16fd0b0` | Size `24` (`0x18`), DTI vtbl `0x17d0768`, global `dword_1C497D4` |
| `rWarpLocation` DTI init | `0x16fd0f0` | Size `112` (`0x70`), DTI vtbl `0x17d07dc`, global `dword_1C497B0` |
| `rWarpLocation` object vtbl | `0x17d0788` | `[10]` `+0x28`: `0x87c100` (`load`), `[15]` `+0x3c`: `0x87c1ce` (`loadData`), `[17]` `+0x44`: `0x87c090` (`getData(i)`), `[18]` `+0x48`: `0x87c0d0` (`getDataNum()`), `[20]` `+0x50`: `0x87c170` (`loadRows`). |
| `rWarpLocation::loadRows` | `0x87c170` | Allocates array of `0x18`-byte `cWarpLocation` entries at `this+0x68`, calls `loadData` (`0x87c1ce`) per row. |
| `rWarpLocation::loadData` | `0x87c1ce..0x87c21c` | Reads: `u32 -> +0x04`, `u32 -> +0x08`, `i32 -> +0x0c`, `u32 -> +0x10`, `u16 -> +0x14`, `u16 -> +0x16`. |

### Exact proven mapping vs Season 2 `cWarpLocation`

| S1 offset | Width | S1 `CWarpLocationS1` | Proven meaning | S2 `cWarpLocation` equivalent |
| --- | --- | --- | --- | --- |
| `+0x04` | `u32` | `field_04` | **`mId`** (unique warp location ID) | `mId` (`+0x08`, `u32`) |
| `+0x08` | `u32` | `field_08` | **`mSpotId`** (spot name table key) | `mSpotId` (`+0x14`, `u32`) |
| `+0x0c` | `i32` | `stage_no` | `mStageNo` | `mStageNo` (`+0x18`, `i32`) |
| `+0x10` | `u32` | `pos_no` | `mPosNo` | `mPosNo` (`+0x1c`, `u32`) |
| `+0x14` | `u16` | `map_pos_x` | `mMapPosX` | `mMapPosX` (`+0x20`, `u16`) |
| `+0x16` | `u16` | `map_pos_y` | `mMapPosY` | `mMapPosY` (`+0x22`, `u16`) |

Fields added in Season 2 v352 (absent in Season 1 v304): `mSortNo`, `mAreaId`, `mIconType`.

### Caller evidence for `+0x04` (`mId`) and `+0x08` (`mSpotId`)

Both `RES_ID_WARPLOCATIONLIST_WAL` (`+0x5c8` / `this+370` in the warp/lobby GUI, `+0x18f4` / `this+1597` in the manager loaded at `sub_8E7D1C:721`) and `RES_ID_LOBBYWARPLOCATIONLIST_WAL` (`+0x5cc` / `this+371`) are loaded via `sub_888B70` (`0xc1be39`, `0xc1be6d`, `0x5fcd90:40`, `0x8e7d1c:721`).

- **`+0x04` (`mId`):**
  - `sub_C1B810(this, a2)` (`0xc1b810`): linear scan returning the row index where `*(u32*)(row + 0x04) == a2` (returns `0` if absent). Called with `*(this + 380)` (`sub_C1D490:59`, set to `1` at line 39), `*(v31 + 4)` from `sub_64E7D0` (`sub_C1D620:159-161`), `*(v4 + 8)` from `sub_64E630` (`sub_C1DEF0:48`), and `*(dword_1C4A868 + 20040)` (`sub_C1AF40:32`, `sub_C1BBA0:41`, `sub_C1E510:19`).
  - `sub_BBB7F0:21-30`: linear scan matching `*(u32*)(row + 0x04) == *(u32*)(v3 + 8)`, then reads `row + 0x0c` (`mStageNo`) and `row + 0x10` (`mPosNo`) into `dword_1C8DF48[7997..7998]`.
  - `sub_5FCD90:51-57`: linear scan matching `*(u32*)(row + 0x04) == v21`, then passes `*(u32*)(row + 0x08)` to `sub_506D10`.
  - `0x46cc00..0x46cc1e`: linear scan matching `*(u32*)(row + 0x04) == 1`, then passes `*(u32*)(row + 0x08)` to `sub_506D10`.
- **`+0x08` (`mSpotId`):**
  - `sub_506D10(id)` (`0x506d10:12`) literally formats **`"SPOT_NAME_%d"`** with its argument and resolves the localized string via `sub_10DF540` / `sub_10DF570`.
  - Every caller reading `row + 0x08` passes it directly to `sub_506D10`: `sub_5FCD90:57`, `sub_C1B920:33`, `sub_C1D620:324`, and `0x46cc1b-0x46cc1e`.
- **Other fields confirmed:**
  - `+0x0c` (`mStageNo`): `sub_C1BB40:33`, `sub_C1BBA0:36`, `sub_C1B990:47`, `sub_BBB7F0:29`.
  - `+0x10` (`mPosNo`): `sub_C1B990:80,86,88`, `sub_BBB7F0:28`.
  - `+0x14`, `+0x16` (`mMapPosX`, `mMapPosY`): `sub_C1B880:35-37`.

### Verdict on `server_catalog` `warp_location` export

**YES — `rWarpLocation` v304 has a valid key field (`+0x04` = `mId`)**, and `+0x08` is `mSpotId` (NOT `mAreaId` / `mWarpPointId`). The remaining Season 1 fields (`mStageNo`, `mPosNo`, `mMapPosX`, `mMapPosY`) match Season 2 directly. Note that `mSortNo`, `mAreaId`, and `mIconType` do not exist in v304 and must be omitted/optional/defaulted if a unified export schema is used. (Uniqueness of `mId` across live Season 1 `.wal` rows was not tested against `.arc`-packed files during this IDA-only pass; `sub_C1B810`, `sub_BBB7F0`, and `sub_5FCD90` all treat it as a lookup key returning the first match.)

---

## 3. Cleanup Status

- Reused existing open private copy `D:\ddon-client-explorer\target\ida\s1_deep\DDO_v1.1.0_unpacked.exe.i64` (instance `d408cdb4824d`).
- No `target/ida/s1_item_warp` directory was created, so no deletion was performed. `s1_deep` was left untouched.
- No Rust source files or git state were modified.
