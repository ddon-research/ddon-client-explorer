
Summary (five lines):
1. The montage rule the code runs is the `.dmt` rule: a part shows when bit `(kind byte of its type) & 31` of `group` is set (applyCore 0x65f45b, `shl r12d, cl` then `and r12d, [rax]`). "group = byte + 1" is refuted; on the 3 raw `.dme` files the two rules agree only because every group is 1 or 2 and every byte is 0 or 1.
2. Every frame, `uEnemy::after` (0x8f59f7) clears all 512 part bits and applies `PARTS_ON` for each set bit of the 64-bit montage bit data, plus montage 70 when the eyelids flag is set. Both of the brief's claims are confirmed.
3. The spawn montage is `(server m_ucMontageFixNo, or if that is 0 then mMontageRandom + cpLayout::mSetNo) % 5`. montageBit records are picked by the `.est` entries whose `mChangeStatus` is 10, through `mSelectNo`.
4. The model is not taken from the id's digits. The archive list gives it: tag `jamcrc("EM%06X")`, file `ala/<tag & 0x7f>`, the node `jamcrc("RES_ID_MODEL")`, then its `mResId` = `DTI id << 32 | jamcrc(path)`. For EM010161 that is `obj\em\em010160\model\em010160.mod`, and its montage is its own `em010161.dme`.
5. Census over 374 EM ids: 318 model nodes resolve and 191 of them name another id's path. The 56 human enemies (0x011000-0x011076) have no model node. None is missing from its tag's archive, and no node has a non-zero TagId.

IDA: a private copy `C:/ddon-dwarf-reconstructor-rust/target/ida/enemy_evidence_1/DDOORBIS.elf.i64`. I checked `get_idb_path`, 64-bit, image base 0 and the input `...IDA9.3\PS4_DDON_02020005...\DDOORBIS.elf`. I only read, through `execute_python`; nothing was renamed, retyped or saved. Where IDA's struct offsets are wrong (uEnemy, cBitTable, cEnemyStatusChange), the DWARF offsets come from the golden bundle `output_2026-11-28_031_merge671` (generated from DWARF).

---

# ENEMY-EVIDENCE-1: how an enemy's montage and model are chosen (037 B118)

## Part 1: answers 1-9

### 1. `rDDOModelMontageEm::applyCore` (0x65f210-0x65f66b)

**Types** (IDA, matching the code's offsets):
- `PARTS {u16 no; u16 type; u32 group; u32 flg}`, 12 bytes.
- `MONTAGE {u32 kind[8]; u32 id; s8 modelColor; s8 dummy[3]}`, 0x28 bytes.
- `HEADER {..., parts_num@8, montage_num@0xc, montage_max@0x10, color_num@0x14, material_num@0x18, parts@0x20, mindex@0x28, montage@0x30, cindex@0x38}`.
- `COLOR_INFO {MtVector3 specular; MtVector3 albedo; u32 index; pad[3]}`, 48 bytes.
- `PARTS_DISP`: SET 0, ON 1, OFF 2.
- `uModel.mPartsDisp` is at uModel+0x144: 16 u32, so 512 bits.

**The per-part test** (both loops):
- A 512-byte `done[]` array on the stack is zeroed (0x65f246-0x65f2cb).
- For each PARTS entry, in file order:
  - Skip it if `done[p.no]` is set (0x65f3e5) or if `p.type == 0` (0x65f3f5: `movzx ecx, word [rax-2]; test; jz`). **Type 0 never takes part.**
  - Load the byte: `b = byte (p.type) of kind`. The code reads `u32 at kind + (type & 0xfffc)`, then shifts right by `(type*8) & 0x18` (0x65f3fd-0x65f414). That is the 32 kind bytes, little-endian, indexed by type.
  - If `b == 0xff` (0x65f418): with `PARTS_SET`, clear the part's bit and set `done[no] = 1` (0x65f429-0x65f444). With `ON` or `OFF`, nothing happens.
  - Otherwise compute `hit = group & (1 << b)` (0x65f44c-0x65f458: `mov r12d,1; mov cl,r11b; shl r12d,cl; and r12d,[rax]`). A 32-bit `shl` masks its count to 5 bits, so this tests **bit `b & 31` of `group`**. The OFF loop uses `bt r11d, ecx` (0x65f368), which is also mod 32.
  - What gets written to the part's bit:
    - SET: `hit`;
    - ON: `hit ? 1 : current bit` (0x65f462-0x65f482);
    - OFF: `hit ? 0 : current bit` (0x65f363-0x65f380).
  - Only the 0xff + SET case marks `done`, so later entries with the same `no` overwrite earlier ones.

**setColor** (0x65f4ce-0x65f642):
- It runs only when `pmod->mpModel != null`, `setColor` is true and `0 <= modelColor < color_num`.
- `e = &cindex[modelColor * material_num]`, and for each `i < material_num`:
  - get `material(e.index)`;
  - test the "difference" between `getVector3F(handle 0x5B828801)` (and `0x5B801801`) and the entry;
  - when it passes, clone the material (vtable +0x38), write `e.specular` into cbuffer `0x7B2C216E` floats [40..42] and `e.albedo` into floats [1..3], then call `setMaterial(index)`.
- **Quirk:** the test compares pointer distances (`(ret - e) >> 2` converted to float, 0x65f53c), not the vector values. `e` advances 48 bytes only inside the taken branch (`add r13, 30h` at 0x65f633 is skipped by `jnb 0x65f637`).

### 2. `applyMontage` (0x65f1b0)

- It returns `no` unchanged when the header or the model is null.
- `k = no % montage_max`. If `mindex[k] == null` then `k = 0`. If `mindex[k]` is still null, nothing is applied and it returns 0. Otherwise it calls `applyCore(mindex[k], dispType, setColor)` and returns k.
- So: **yes, it takes `mindex[no % montage_max]`, with fallback to 0.**

### 3. `applyMontageFirstSet` (0x65f680)

- `max`:
  - if `no >= 5`, `max = montage_max`;
  - otherwise `max` starts at 1 and grows while `max < montage_max`, `mindex[max] != null` and `max <= 4`. That makes it 1 + the number of consecutive non-null `mindex[1..4]`, so 1 to 5.
- Then `k = no % max`, falling back to 0 when `mindex[k]` is null, and it calls `applyCore(k, PARTS_ON, setColor = true)`. It does not clear `mPartsDisp` first.

### 4. `setEmMontage` (0x180860) and the callers of `cpStatusChange::applyMontageFirstSet` (0x53bc70)

**`cpEmMontageCtrl::setEmMontage`:**
- It only swaps the resource pointer (release, then addRef).
- Its one caller is `uEnemy::setResource` (0x8f7923), case 0x4E = resType 78 `RES_ID_MONTAGE`. The same case calls `cpStatusChange::setEmMotageResource`.
- `cpEmMontageCtrl::seqPartsOff` (0x1807b0) later applies `PARTS_OFF` with montage numbers from motion-sequence data, at run time.

**`applyMontageFirstSet` (0x53bc70):**
- It calls vtable slot 17 (`rDDOModelMontageEm` vtable 0x23d2730, slot 17 at 0x23d27b8 = applyMontageFirstSet; slot 16 = applyMontage) with `montage`.
- Then it calls `cBitCtrl::changeBitDataMaskOr(mMontageBitCtrl, 1 << montage)`.

**Its only caller is `uEnemy::setupBeforeContext` (0x8f2570, call at 0x8f26ae):**
- If `aStage-like mpArea[2] byte +0x2a1` is set (0x8f2639; the bundle's `aStage` has `mbFsmEvent` at 0x2a1; that `mpArea[2]` is an aStage is **unproven**): `no = nLayout::getUniqueIDLayoutID(mpCtrl->mUniqueId) = (uid >> 21) & 0x1f` (0x6170e0).
- Otherwise `no = cContextInterface::getMontageFixNo` (0x5de90, `cContextInstChar::mMontageFixNo` @0xb78). If that is 0, `no = getMontageRandom` (0x5df30, `mMontageRandom` @0xb7c) `+ uDDOModel::getSetNo` (0x8dcc60, `cpLayout::mSetNo`, −1 without a layout).
- It calls `applyMontageFirstSet(no % 5)`.

**Where those come from** (`cLayoutSetEnemy::createUnitEnemy`, 0x2d531e/0x2d532a):
- `setMontageFixNo(pesi->mPresetInfo.m_ucMontageFixNo)`: the server's packet struct `CDataStageLayoutEnemyPresetEnemyInfoClient` +0x1e.
- `setMontageRandom(pesi->mMontageRandom)`: `cGroupParam::setEnemySetList` (0x69a6b0) and `repopEnemySet` set it to the first `MtRandom::nrand()` from the group's seed. It is the same for every enemy of one set list.
- So the spawn montage is **a packet field, or a seeded random plus the layout set number; never a parameter file or a constant.**

### 5. Which `cBitTable` record is used for `montageBit.btb`

- There is no `cBitCtrl::getBitData` function in this build. The access is `cBitCtrl::doBitCommand(index, commandSet)` (0x33520), with record = rBitTable vtable slot 17 (`getData(index)`), guarded by slot 19 (count).
- Record fields (DWARF, bundle `rBitTable.h`): `mBitData` u64 @0x8, `mCommandType` u32 @0x10.
- The command is `commandSet`, unless that is −1 or 4, in which case the record's `mCommandType` is used:
  - 0 SET: `cur = bits`;
  - 1 OR: `cur |= bits`;
  - 2 CUT: `cur &= ~bits`;
  - 3 AND: `cur &= bits`;
  - anything else (4 NOT): no change.
- The montage control is reached only from `cpStatusChange::setChangeStatusBit` (0x53a3e0) case 10. That case calls `doBitCommand(mMontageBitCtrl, selectNo, commandSet)`, then `cur = cur & ~mMontageBitProgMask | mMontageBitProg & mask`, then the same clear-and-apply as item 6.
- Its callers (`repeat_ExecFunc` 0x53b380, `updateChangeStatus`, `callbackChangeStatus`) pass the `.est` record's fields. DWARF offsets (bundle `rEnemyStatusChange.h`): `mChangeStatus` @0x24, `mSelectNo` @0x28, `mBitContrlCommand` @0x44, `mType` @0x18 (`nStatusEnemy::CHECK_STATUS_TYPE`).
- **So the record is `montageBit[est.mSelectNo]`, for each `.est` entry with `mChangeStatus == 10`, when that entry's trigger fires.**
- EM010161: `.est` entry 1 = {Type 11 TYPE_FRAME, wait 0, group 0/0, SelectNo 0, command 4}, and record 0 = {BitData 1024, COMMAND_OR}. So montage 10 is OR'd in on the first frame. EM010160's record 0 is 0.

### 6. `cpStatusChange::applyMontagePartsDisp` (0x53ba50)

- **Confirmed:** it zeroes `owner+0x144..0x183` (8 qwords = 512 bits), then for `i in 0..63` with bit i of `mMontageBitCtrl.mCurrentBitData` calls vtable slot 16 `applyMontage(i, PARTS_ON = 1, setColor = 0)`.
- **Confirmed:** if `mFlgEyelidsMontage`, it also calls `applyMontage(70, 1, 0)`, which picks `mindex[70 % montage_max]` or falls back to 0.
- `uEnemy::update` (0x8f41a0, line ~901) sets `mFlgEyelidsMontage = (EM_BASIC_INFO.enemyFlag & 0x400) && (mObjStatus bit 31 || OCD 0x1003 active)`. Only 4 ids carry 0x400: 0x15720, 0x15721, 0x80600, 0x70950.
- Callers: `uEnemy::after` (0x8f59f7, every frame unless area byte +0x2a2 is set; the bundle's `aStage` has `mbFsmEventPlay` there, unproven), plus `uEnemy::update` and `after` after they set `mPartsDisp = -1`.

### 7. The decision

- **The code runs the `.dmt` rule: bit `b & 31` of `group`, where `b` is `kind` byte number `p.type`** (0x65f44c-0x65f458; OFF loop `bt` at 0x65f368). "group = byte + 1" is refuted.
- It matches only for single-bit groups with b ∈ {0, 1}.
- On the 3 raw files available, the two rules give identical part lists for all 15 montages (`dme_rule_compare.txt`): every group there is 1 or 2, every byte is 0 or 1, and no part has type 0.
- The inferred decoder (`dme_decode.py`) also differs in two more ways: it lets type 0 take part, and it reads colour c at `48*c` instead of `cindex[modelColor*material_num + i]`.

### 8. What names an enemy's model

It is the archive list, through `uEnemy::registResource` (0x8f6940):

- `nEnemy::makeAltPath(mEnemyID)` (0x5da040) gives `"EM%06X"`. `mEnemyID` is DWARF `uEnemy::mEnemyID` @0x271c; IDA's struct shows it as `mpEmStatusAdjRes+4` because its uEnemy layout is 0x10 off.
- `setupBeforeContext` sets `mEnemyID = EM_BASIC_INFO[mEnemyResID].id` (table `i_6` @0x1befe40, 386 rows).
- `tag = rArchiveListArray::convTagId` (0x642ef0) = `MtCRC::getCRC(name, 0xFFFFFFFF)` = jamcrc. The file is `"ala\\%02x"` of `tag & 0x7f` (`loadAlaFile` 0x7209e0, `convTargetTagtNo` 0x642f10).
- For `resType` in 0..121 (skipping 53, 54, 59-61 and 108): `searchId = jamcrc(off_24D29F0[resType])`. Index 0 is `"RES_ID_MODEL"`, 1 `RES_ID_MATERIAL_CHANGE`, 78 `RES_ID_MONTAGE`, 79 `RES_ID_BIT_MONTAGE`, 34 `RES_ID_STATUS_CHANGE`.
- `isEnableArcRes` / `createRes_0` (0x720c80) call `searchListNode` (0x642f90): a binary search of `Tag[].mTagId`, then of the tag's `mpNodeArray[].mSearchId`. Each node is `cArchiveListNode {mSearchId, mTagId, u64 mResId, mpDbgResData}`.
- `sResource::create_2(mResId)` (0x126e630, vtable slot 14) looks up the **already-loaded** `cResource` whose `mID` (+0x60) equals `mResId`.
- `sResource::create_1` (0x126dd20) builds `mID = dti->mID << 32 | MtCRC::getCRC(path)`.
- `setResource` case 0 calls `uDDOModel::setModel` (uEnemy vtable slot 29), and case 1 calls `setMaterialData` with `mMaterialIndexDirect = true`.
- No `em%06x` format string or parameter file names the model; `.est` plays no part in it.
- **Measured** with `ala_enemy_census.py` on the PC 02030004 extractor JSON (`D:/ddon-data-s2/client/02030004`, 128 `.ala.json`, 374 `EM*.arc.json`):

| What | Count |
|---|---|
| Tags found | 374 of 374 |
| `RES_ID_MODEL` resolved in the tag's own archive | 318 |
| … of which the path names another id | 191 |
| No `RES_ID_MODEL` node (the human enemies 0x011000-0x011076: EM_BASIC_INFO rows 149-205, created as context type 12) | 56 |
| `RES_ID_MONTAGE` resolved / no node / other id's path | 316 / 58 / 69 |
| `RES_ID_BIT_MONTAGE` resolved / no node / other id's path | 281 / 93 / 86 |
| ResId missing from the tag's archive | 0 |
| Node `TagId != 0` | 0 |
| Archive entries where `ResourceId == Type << 32 \| PathCRC` and `PathCRC == jamcrc(Path)` | 84,624 of 84,624 |

### 9. Tracing 0x010161 and 0x010160 (`ala_enemy.txt`)

**EM010161** (tag 0x4b078874, `74.ala`, ArcPath `EM\EM010161`):
- RES_ID_MODEL 0x58a158564f8db5ae (rModel) → `obj\em\em010160\model\em010160.mod`;
- RES_ID_MATERIAL_CHANGE → `em010160.mrl`;
- **RES_ID_MONTAGE → `obj\em\em010161\model\em010161.dme`, its own file, not em010160.dme;**
- RES_ID_STATUS_CHANGE → `em010161.est`;
- RES_ID_BIT_MONTAGE → `em010161\params\montageBit.btb`.

**EM010160** (tag 0x3c00b8e2, `62.ala`): model, mrl and dme are all `em010160.*`, and its bit table is `em010160\params\montageBit.btb` (bits 0).

**Others:**
- EM010162 uses em010160.mod and .mrl, its own `em010162.dme` and montageBit, and **em010160.est**.
- EM010111 uses em010110.mod and its own dme.

**Where the variant's model id lives:** in the `.ala` node (`mResId` of `jamcrc("RES_ID_MODEL")` under tag `jamcrc("EM010161")`), joined by u64 equality to an entry of the tag's archive.

## Part 2: the rules

### ENEMY-MONTAGE-1: montage → parts

1. **Parts shown by one montage** m. This is the steady state, as `applyMontagePartsDisp` produces it:
   - Start from 512 zero bits and `done[512] = 0`.
   - Take `k = m % montage_max`; if `mindex[k]` is null use 0; if that is also null, apply nothing.
   - For each PARTS entry p in file order, skip it when `done[p.no]` or `p.type == 0`. Otherwise let `b = kind_bytes[p.type]` (32 bytes, little-endian; the type is below 32 for the bounds; refuse a file with a type ≥ 32 instead of reading past it).
   - When `b == 0xff`, skip p.
   - Otherwise, when bit `(b & 31)` of `p.group` is set, set `visible[p.no]`. `PARTS_ON` keeps earlier ones and never clears.
2. **Several montages:** the union over every set bit i of the 64-bit bit data, plus montage 70 only when the eyelids flag is set.
3. **Colour:** from the first-set montage only (item 3's index):
   - when `0 <= modelColor < color_num`, use entries `cindex[modelColor * material_num + j]`;
   - each entry writes specular to cbuffer `0x7B2C216E` [40..42] and albedo to [1..3] of material `entry.index`.
4. A reader that keeps "group = byte + 1" is wrong. Report, per file, the parts with multi-bit groups, bytes ≥ 2 and type 0.

### ENEMY-EXPORT-1: id → model and default montages

1. **Model and resources:**
   - `tag = jamcrc("EM%06X" % id)` (uppercase hex); file `ala/%02x` of `tag & 0x7f`; find the Tag by `mTagId`.
   - For each wanted name (`RES_ID_MODEL`, `RES_ID_MATERIAL_CHANGE`, `RES_ID_MONTAGE`, `RES_ID_BIT_MONTAGE`, `RES_ID_STATUS_CHANGE`, …), find the node by `jamcrc(name)`.
   - Take the entry of the Tag's `ArcPath` archive whose `ResourceId == node.ResId`.
   - When a node is absent, the resource is absent (warn). When the ResId is not in the archive, fail that resource. Never build a path from the id's digits.
   - When `RES_ID_MATERIAL_CHANGE` exists, its `.mrl` replaces the model's materials.
2. **Default montage bits:**
   - Start with `bits = 1 << (N % 5)`, where N is the spawn montage number (`--montage N`, default 0, because the real one comes at run time from the packet or the seed).
   - Then, for the `.est` (via `RES_ID_STATUS_CHANGE`) entries with `ChangeStatus == 10` in group 0/0 with Type 11 (TYPE_FRAME) and wait 0, or Type 13 (TYPE_SETUP), apply `montageBit[SelectNo]`:
     - command = the entry's `BitContrlCommand`, unless that is 4 or −1, in which case use the record's `CommandType`;
     - 0 SET, 1 OR, 2 CUT (`&= ~`), 3 AND; 4 does nothing.
   - EM010161 with N = 0 gives bits {0, 10}: em010161.dme montages 0 and 10 on em010160.mod.
3. **Colour** with N: the montage `N % firstset_max` (item 3), falling back to 0.
4. **Human enemies** (no `RES_ID_MODEL`, ids 0x011000-0x011076): refuse the model with a diagnostic naming the equipment-preset route.

## Part 3: still unread (each one a warning the export prints)

- **Spawn montage:** chosen at run time (`m_ucMontageFixNo`, or `mMontageRandom + mSetNo`, then `% 5`); exported with N = `<n>`.
- **The `.est` group machinery:** `setConText` and `checkNextGroup`, and whether group 0/0 is the initial group, are unread. Entries of other groups and other types (4 HP-zero, 18 HP percentage, 7 action, 8 OST, 2/3 mental) are run-time and not applied. The census in `est_montage_census.txt`: 202 ids have 1 montage entry and 28 have none.
- **`mMontageBitProg` / `mMontageBitProgMask`:** their writers are unread; the export assumes 0.
- **Eyelids montage 70** (enemyFlag 0x400: 4 ids) and OCD 0x1003: run-time; not applied.
- **Run-time part changes:** `cpEmMontageCtrl::seqPartsOff` (motion-sequence `PARTS_OFF`), the per-part hide in `uEnemy::update` (`v101 <= 0x1ff`), `cpPartsCtrl` (`changeStatus` 4).
- **The colour test** compares pointer distances (a compiler-visible quirk), so whether a colour is skipped is unread. The export applies every entry.
- **The initial `mPartsDisp`** before the first frame, and `applyMontageFirstSet`'s ON pass over it: the export uses the per-frame state.
- **The area flags** at `mpArea[2]` +0x2a1/+0x2a2 (bundle `aStage::mbFsmEvent`/`mbFsmEventPlay`; the class is unproven), which switch to the layout-unique-id montage or stop the montage update.
- **The `.ala` measurements** come from the PC 02030004 client's extractor JSON, not PS4 data. The `.ala` on-disk layout of a 32-bit PC build differs from the PS4's 32-byte `cArchiveListTag` (with a pointer).
- **The rule difference** is measured on 3 raw `.dme` files only (em010160, em010110, em021003); em010161.dme is not extracted. ENEMY-MONTAGE-1's 336-file pass should report the multi-bit groups and bytes ≥ 2.
- **Correction to the drafts:** `brief-draft-enemy-montage-1.md` applies 0x010161's montageBit montages to `em010160.dme`. The archive list says 0x010161's montage is `em010161.dme`.

## Files

All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/enemy-evidence-1/`:
- `ala_enemy.py` → `ala_enemy.txt` (6 ids traced);
- `ala_enemy_census.py` → `ala_enemy_census.txt` (374 ids);
- `est_montage_census.py` → `est_montage_census.txt`;
- `dme_rule_compare.py` → `dme_rule_compare.txt` (3 files, 15 montages, 0 differences);
- `em_basic_info.txt` (the 386 `i_6` rows, read from the IDA copy).

All commands were `python -X utf8 -I <script> <args>`, as in each script's docstring, with input `D:/ddon-data-s2/client/02030004` and the raw `.dme` files under `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/enemy-render/arc/`.

The IDA copy is `C:/ddon-dwarf-reconstructor-rust/target/ida/enemy_evidence_1/DDOORBIS.elf.i64`, opened read-only and left open (`close` is withheld).
