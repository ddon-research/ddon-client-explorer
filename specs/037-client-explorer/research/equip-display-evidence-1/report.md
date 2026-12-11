
Summary:
1. The montage pass holds as the samples read it. `kind` is one byte per PARTS.type, 255 hides the part, the group bit is taken mod 32, and ModelParts goes through `mindex[n % montage_max]` with a fallback to `mindex[0]`. `getHideInfo` (a recorded body) indexes `hide[]` by the raw ModelParts, all 7 masks match, bit i is list i, and the table at 0x1BF3070 is {4,5,0,1,3,2,6}.
2. Corrections to the resolver:
   - Hair, beard and make-up get `flag` alone; `equipDisp` is not consulted for them.
   - Parts 13 and 14 are the Arisen and Pawn scars. They come from `cEditParam::mFlag` (`FLAG_*_SCAR_SET`/`_DISP`), not "Pawn-only".
   - The GUN rule reads `mWeapon[0]`'s `uWeapon::mWepCategory` and acts by the armour's modelType (3 → list 20, 4 → list 14).
   - A rule the samples missed: two underwear models and body parts 250 and 251.
3. NPCs take the player's path. `uHuman::createComponent`, which `uNpc` calls, and `uDDOActorModelPl::createComponent` both create a cpEquip, and its `compMoveAfter` runs `applyPrimeFieldParts` for every owner. A one-off NPC (unit type 3) takes ModelParts and ColorNo from the item parameters (`rProtectorParam`).
4. Colours: `applyCoreColor` copies specular to `$Globals` floats 40..42 (fSpecularColor), reflective to CBMaterial 4..6 (fReflectiveColor), and colormask1..3 to CBColorMask 8..19. The set is `color[material_num * (ColorNo % color_num)]`, so ColorNo is 0-based. A negative ColorNo applies nothing, and a type-9 montage ignores ColorNo and applies its own `modelColor` instead.
5. Alpha test: `alphatest_func` 4 selects FAlphaTestGreater (DWARF has `CMP_GREATER = 4`). `cDraw::setupDraw` writes ref/255 into CBROPTest's fAlphaRef and 1/(1.001 − ref/255) into fAlphaToCoverageScale. DWARF puts `alphatest_ref` at PS4 MATERIAL_INFO+0x21, which is byte 1 of the PC file's +0x1c word, so the sample's byte is right.

How I read it: through the IDA MCP server on a private copy (`target/ida/equipdisp1/DDOORBIS.elf.i64`, opened with `open_database`). `idc.get_idb_path()` gave the copy, it is 64-bit with image base 0, and nothing was renamed, retyped, commented or saved. Where the bundle `output_2026-12-01_024_merge900` has DWARF layouts and the recorded `getHideInfo`, those are the authority. Decompiled text only pointed me to the instructions, which are listed in `anchors.out.txt`. The PC effect file was read for object names only.

---

## 1. The montage's part selection

| Function | Range | Rule as the code reads it | Lines | Verdict |
|---|---|---|---|---|
| `rDDOModelMontage::applyParts` | 0x65e150-0x65e1f7 | Nothing happens when `mpHeader`, `pmod`, `pmod->mpModel` is null or `montage_num == 0`. `n = no % montage_max`; `pmtg = mindex[n] ? mindex[n] : mindex[0]`. If that is null too, nothing is applied (returns 0). Then `applyCoreParts(pmod, pmtg)`. If modelType == 9, it calls vtable slot 18 (DWARF: `applyColor`) with `(s32)pmtg->modelColor` (movsx) and compel = 1. | 0x65e1b1, 0x65e1ba, 0x65e1c3, 0x65e1c8, 0x65e1d3 | **Holds** |
| `rDDOModelMontage::applyCoreParts` | 0x65e200-0x65e57e (bundle: a stub) | It walks PARTS (DWARF: `{u16 no; u16 type; u32 group; u32 flg}`, stride 12) and skips an entry when `type == 0` or `partsArray[no]` is set. `partsArray` is a local `bool[512]`, so this applies within one call. `k = ((u8*)pmtg->kind)[type]` (`and 0FFFCh`, shift by `(8*type) & 0x18`). If `k == 255`, it clears bit `no` and sets `partsArray[no]`. Otherwise it sets bit `no` = `bt group, k`, which takes k mod 32. Each bit goes to `pmod->mPartsDisp` and, when `pmod` is a uArmor whose owner is a `uDDOModel` (`mpEquip` at 0x2138) or a `uDDOActorModel` (found cpEquip), to `cpEquip::mEquipPartsDisp` (0x6d8). | 0x65e3a5, 0x65e3d0-0x65e404, 0x65e41e, 0x65e42a, 0x65e459, 0x65e467, 0x65e47b | **Holds** with one note: the group bit is `k & 31` (`bt` with a register operand). This only matters for k ≥ 32. |
| `uArmor::setParts` / `setParts_0` | 0x87dc10-0x87dcd5, 0x87e370-0x87e439 | They call the montage's slot 16 (`applyParts`) with `partsPatern`/`mPartsPatern`. `setParts_0` is what `cpEquip::applyPrimeFieldParts` runs for each slot, before the lists. | decompiled call through `vptr + 16` | Holds |
| `uArmor::createArmorModel` | 0x87d3b0-0x87d64b | It stores `mHideInfo = getHideInfo(partsPatern)` (a raw u8, no mindex), `mModelType = header.modelType`, `isModelTypeNP`, and `mOtherInfo` (bit 0 = !isPlayExpression, bit 1 = isBodyShakeBust). | 0x87d5a4, 0x87d5ae, 0x87d5b3, 0x87d5c1, 0x87d5ce | Holds |

`uArmor::setup` (0x87db20) runs `setParts(mPartsPatern)` and then `setColor(mColorPatern)`. The exception is human enemies (`mUseHumanEnemyMontage`): they use `applyMontage(no)`, which takes `montage[no]` directly and the colour set `color[modelColor * material_num]` when `modelColor >= 0`.

## 2. The hide word

| Function | Range | Rule | Lines | Verdict |
|---|---|---|---|---|
| `rDDOModelMontage::getHideInfo` | 0x65ec80-0x65ed34 (recorded body; the body oracle checks it) | `hide[no]` by the raw `no`, with no bound check. Bit i is HIDE_INFO bitfield i (DWARF order: mustacheOut … WLFoot). By modelType: 0 → bits 0-7 (0xff); 1 → 6,8,9,12,13 (0x3340); 2 → 15-19 (0xf8000); 3 → 9,10,14 (0x4600); 4 → 6,8,9,15 (0x8340); 5 → 15-17 (0x38000); 6 → 7,11,12 (0x1880); 7 and 9 → 0-6, 8-10, 15-17 (0x3877f); anything else → 0. | bundle `shared/rDDOModelMontage.cpp:309-378` | **Holds**: every mask, the raw index, and default 0 |
| `cpEquip::setArmor` | 0x47bb00-0x47bc92 | It copies `uArmor::mHideInfo`, mModelType and the rest into `mArmor[index]` (cEquipInfo; `mHideInfo` at +0x34, `mpMontage` at +0x38). | decompiled | Holds |
| `cpEquip::setPrimeFieldParts` | 0x47d890-0x47dab6 | For list `parts`, `flag = !(any k < 7 with mArmor[k].mpMontage != null && (mHideInfo & 1<<parts))`. It then calls `rPlPartsInfo::setParts(list parts)` on the model passed in, `setScar` on it, `setParts` on each of the 7 armour models, and `setParts` on hair, beard and make-up with `pEquip = nullptr`. | 0x47d8d7, 0x47d8d9 | Bit i = list i **holds**; a slot with no montage does not count |
| `rPlPartsInfo::setParts` | 0x6cc310-0x6cc3d4 | The list is `parts[parts[i]]…` up to the first negative s16. When `pEquip && flag`, `disp[p] = equipDisp[p]`; otherwise `disp[p] = flag`. | 0x6cc32f, 0x6cc340, 0x6cc355, 0x6cc367, 0x6cc3af-0x6cc3c1 | **Correction**: hair, beard and make-up get `flag` alone, while the body and armour get `flag && equipDisp[p]` |
| `cpEquip::applyPrimeFieldParts` | 0x47d240-0x47d870 | For lists i = 0..20 (`cmp ebx, 15h`), it runs `setPrimeFieldParts` on the body and on `mArmor[0..6].mpModel`. getHideInfo never sets bit 20, so list 20 is never hidden by the hide word. | 0x47d478-0x47d4fd | Holds |
| `rEquipPartsInfo::setEquipPartsDispFlag` | 0x670d60-0x670dd8 | `parts <= 6`, the list is `table[parts]` with the s32 table at 0x1BF3070 = {4,5,0,1,3,2,6}, and it sets those `mEquipPartsDisp` bits to `flag`. Its only caller is `cpEquip::setArmor` (0x47bb31), with flag = true, when `pArmor != null`. The table's index is cpEquip's armour slot (DWARF enum: WEAR_BODY 0, WEAR_LEG 1, ARMOR_HELM 2, ARMOR_BODY 3, ARMOR_ARM 4, ARMOR_LEG 5, ARMOR_ACCESSORY 6). | 0x670d63, 0x670d70, 0x670db2-0x670dc3 | **Holds**. It resets the slot's epi list to shown each time an armour is set. For a fresh export that is a no-op, since `equipDisp` starts at all 1s. |

The equipment category → cpEquip slot table is at 0x1BF5938, read by `uDDOActorModelPl::initEquip`. The categories map as: HELM 3→2, ARMOR_BODY 4→3, WEAR_BODY 5→0, ARM 6→4, LEG 7→5, WEAR_LEG 8→1, ACCESSORY 9→6.

## 3. The body's default display

| Question | Function, range | Rule | Lines | Verdict |
|---|---|---|---|---|
| Where `mPartsDisp` starts | `uBaseModel::uBaseModel` 0xe66030-0xe66414; `cpEquip::cpEquip` 0x478d30-0x4797ee | All 512 bits are 1 (`mPrevPartsDisp` = 0), and all 512 bits of `mEquipPartsDisp` are 1. | 0xe6629e-0xe662eb; 0x47962e-0x47967b | Holds |
| Scar parts 13 and 14 | `rPlPartsInfo::setScar` 0x6cc3e0-0x6cc560, from `setPrimeFieldParts` | It acts only when `pEquip != null` and `pModel` is kind-of uHuman, uDDOActorModelPl or uMockUpModel, which is the body. The flags are `cEditParam::mFlag` (+0x18), reached as owner's cpCharacterEdit → `mpResource` (+0x98) → `mpEditParam` (+0x70). List 8: `ARISEN_SCAR_DISP (4) = ARISEN_SCAR_SET (1) && flag(list 8) && equipDisp[13]`. List 10: `PAWN_SCAR_DISP (8) = PAWN_SCAR_SET (2) && flag(list 10) && equipDisp[14]`. Then body bit 13 = `mFlag & 4` and bit 14 = `mFlag & 8`. | 0x6cc409, 0x6cc423, 0x6cc4c4-0x6cc533 | **Correction**: the sample said "Pawn-only (inferred)". Part 13 is the Arisen scar and 14 the Pawn scar, each gated by its own SET bit in the edit file, by its region and by `equipDisp`. |
| Does an NPC take `applyPrimeFieldParts`? | `uNpc::createComponent` 0xca78a0 calls `uHuman::createComponent` 0xc6e4b0, which creates a cpEquip. `uDDOActorModelPl::createComponent` 0x8d2200 also creates one. `cpEquip::setup` 0x479b30 registers `compMoveAfter` on the root component for every owner. | `compMoveAfter` (0x479e70) calls `applyPrimeFieldParts(mpOwner)` when active and an armour changed. `applyPrimeFieldParts` finds the cpEquip for a uDDOModel owner (`mpEquip`, 0x2138) or a uDDOActorModel owner. A one-off NPC is `uDDOActorModelPl` with `mUnitType == 3` (DWARF `UNIT_TYPE_ONEOFF_NPC`): `initEquip` 0x8d35c0 reads `rNpcEditData::mEquipDummy[cat]`, ModelParts = `rProtectorParam::mModelParts`, colorPatern = `rProtectorParam::mColorNo` (−1 and 0 when the item is absent). | decompiled; DTIs confirmed by each `MyDTI::getDTI` xref | **Yes**, NPCs take the player's path, with the montage pass and type-9 colour inside it |
| mBeard 0 | `cpCharacterEdit::requestArcLoad` 0x466f50, `setupBeard` 0x467a30, `findModelPalette` 0x466810 | A beard model loads only when `mBodyType == 0` and the palette `RES_ID_<PL\|PL\|NPC\|NPC_ONE\|HM\|PW>_BEARD_EDT_MOD_PAL` (indexed by `mUnitType`) in `character_edit_common` has an entry whose word at +20 equals `mBeard`. Otherwise `setBeard(nullptr)`. If it loads, the model is `bd11%04d_mod`. Zero is not a special case in the code. | decompiled | **Unproven**: "0 = no beard" holds only if that palette lists no entry 0 (a data check) |

**GUN rule** (`applyPrimeFieldParts`): EquipGantlet is `mWeapon[0].mpModel` (0x2c8), a uWeapon whose `mWepCategory` (0x2494) is `nWeapon::GUN` (8). Then every armour model with `mModelType == 3` gets list 20 hidden, every one with `mModelType == 4` gets list 14 hidden, and the body gets list 10 hidden. This runs again after the list loop, so it wins (0x47d2dd, 0x47d31d, 0x47d58b-0x47d5b8, 0x47d80d). **Holds with a correction**: the field is now identified by DWARF, and the targets are named by modelType, not by the sample's "AA" and "WB" labels.

**A rule the samples missed: underwear** (DWARF constants in `cpEquip`):
- TrousersOn is cleared by an armour of modelType 5, 7 or 9. It also needs body parts 8 (`PARTS_ID_WAIST`) and 110 (`PARTS_ID_WL_WITHOUT_FOOT`) drawn. It sets all of `mUnderwear`'s `mPartsDisp` to 1s or 0s, and body part 251 (`PARTS_ID_TROUSERES`).
- BrassiereOn is cleared by modelType 4, 7 or 9. It needs body parts 5 (`PARTS_ID_BREAST`) and 100 (`PARTS_ID_WB_WITHOUT_HAND`). It drives `mUnderwear2` and body part 250 (`PARTS_ID_BRASSIERE`).
- Lines: 0x47d5ca-0x47d7db.

## 4. The colour sets

| Function | Range | Rule | Lines | Verdict |
|---|---|---|---|---|
| `rDDOModelMontage::applyColor` (slot 18) | 0x65e660-0x65e6c0 | It returns without change when the header, model or `color_num` is missing, or when `modelType == 9 && !compel`. Otherwise `pInfo = &color[material_num * (no % color_num)]` (unsigned `div`). | 0x65e68b, 0x65e68f, 0x65e69a, 0x65e6a3 | **ColorNo is 0-based: holds.** A value past `color_num` wraps. |
| `uArmor::setColor` | 0x87dce0-0x87ddac | It does nothing when `colorPatern < 0`. Otherwise it calls `applyColor(this, colorPatern, compel = 0)`, so a type-9 montage ignores the item's ColorNo. | decompiled | Correction to the samples: ColorNo has no effect on modelType 9 |
| `applyParts`, type 9 | see §1 | `applyColor((u32)(s32)modelColor, compel = 1)`. A `modelColor` of −1 is not skipped: it becomes 0xFFFFFFFF % color_num. | 0x65e1c3 | Holds, with this edge case |
| `rDDOModelMontage::applyCoreColor` | 0x65e6c0-0x65e87a | For each k < `material_num`: `idx = pInfo[k].index`, skipped when `idx >= pmod->mMaterialNum`. It takes `getMaterial(idx)`, clones it (slot 7), and gets three constant buffers by handle; `getConstantBuffer` compares only the low 12 bits. 0x7B2C216E (object 366 = `$Globals`): floats 40..42 = specular. 0x6C80120E (526 = `CBMaterial`): floats 4..6 = reflective. 0x6F016331 (817 = `CBColorMask`): floats 8..19 = colormask1..3. Then `setMaterial(idx)`. | 0x65e6f0-0x65e843 | **Holds.** The PC `.mfx` member offsets give fSpecularColor@40, fReflectiveColor@4, Color1@8/2@12/3@16, so each value lands in the member the samples named. |

How a set's `index` maps: it is the uModel material slot (`uBaseModel::getMaterial`: `mpMaterials[index]`). `setModel` builds those slots from the rModel's material list in order. The samples matched it against the `.mrl` order, which is right only if the `.mod` lists its materials in `.mrl` order. **Unproven**, a data check.

Player dye (not NPC): `initEquip` uses `EquipParam->mColorNo + 7` when `mColorNo >= 3`, otherwise the item's `mColorNo`.

## 5. The alpha test

| Function | Range | Rule | Lines | Verdict |
|---|---|---|---|---|
| DWARF `nDraw::COMPARISON_FUNC` | `shared/nDraw.h` | NEVER 0, LESS 1, EQUAL 2, LESS_EQUAL 3, **GREATER 4**, NOT_EQUAL 5, GREATER_EQUAL 6, ALWAYS 7 | — | Holds |
| `rMaterial::loadEnd` | 0x11d4170-0x11d41cb | `q` = the u64 at MATERIAL_INFO+0x1c. Enable = bit 52 (`alphatest`, +0x20 bit 20). Func = bits 53-55 (`alphatest_func`), forced to 7 (ALWAYS) when disabled. Ref = bits 40-47 (`alphatest_ref` = byte +0x21). These go into `nDraw::Material` +0x18 bits 8, 9-12 and 14-21. Stencil ref = byte +0x20. | 0x11d4177-0x11d41cb, 0x11d41d1 | `alphatest_ref` is PS4 +0x21. The PC MATERIAL_INFO puts `state_num` at +0x18 (PS4 +0x1c), so byte 1 of PC +0x1c is the same field. **Holds** |
| `cDraw::setupDraw` | 0xe518d0-0xe52457 | `SHADER_STATE` (DWARF): `atest_func` bits 3-10, `atest_ref` bits 11-18, enable bit 20. The state slot 1075 (`FAlphaTest`) is set from `dword_1C1CC50[func]` = objects 1077, 1080, 1082, 1081, 1078, 1083, 1079, 1075. In the PC `.mfx` those are FAlphaTestNever, Less, Equal, LessEqual, **Greater**, NotEqual, GreaterEqual, and FAlphaTest. Object 376 (`CBROPTest`) gets float 0 = ref × (1/255) (`fAlphaRef`) and float 3 = 1/(1.001 − ref/255) (`fAlphaToCoverageScale`). | 0xe52083, 0xe51f02, 0xe51da2-0xe51dc3, 0xe52125-0xe5220e | **Holds**: func 4 = GREATER, and `CBROPTest.x` = alphatest_ref/255 |

---

## Corrected rules for the resolver

1. **Start:** all 512 `mPartsDisp` bits are 1 on every model, and all 512 `equipDisp` bits are 1.
2. **Montage, per armour slot** (in the order slots are set, then again per frame through `setParts_0`):
   - Do nothing if `montage_num == 0`.
   - `n = ModelParts % montage_max`; `mon = mindex[n] ?: mindex[0]`. If both are null, do nothing.
   - For each PARTS {no, type, group} in file order: skip `type == 0` and any `no` that this slot's pass hid with 255.
   - `k = ((u8*)mon.kind)[type]`. If `k == 255`, hide. Otherwise draw iff `(group >> (k & 31)) & 1`.
   - Write the same bit to `equipDisp[no]`.
   - modelType 9: apply the colour set `(u32)(s32)mon.modelColor % color_num` with compel (−1 wraps).
3. **Colour, per slot** (not type 9): when `ColorNo >= 0`, set `s = ColorNo % color_num`, 0-based. For k < `material_num` with `idx = color[s*material_num + k].index < model material count`:
   - specular → `$Globals.fSpecularColor`
   - reflective → `CBMaterial.fReflectiveColor`
   - colormask1..3 → `CBColorMask.fColorMaskColor1..3`

   For NPCs, ColorNo and ModelParts are the item's `rProtectorParam::mColorNo` and `mModelParts`.
4. **Hide word:** for each slot that has a montage, take `hide[ModelParts]` (raw index) masked by modelType (the 8 masks; any other type gives 0). OR the slots together into H.
5. **Lists** i = 0..20: `flag = !(H >> i & 1)`.
   - Body and armour models: each p in pl_parts list i gets `flag && equipDisp[p]`.
   - Hair, beard and make-up: each p gets `flag`.
   - A part in no list keeps its step-2 value (armour) or 1 (body).
6. **Scars** (body only): part 13 = `SET_ARISEN && flag(list 8) && equipDisp[13]`; part 14 = `SET_PAWN && flag(list 10) && equipDisp[14]`. The SET bits come from the edit file's `mFlag` (1 and 2).
7. **GUN** (`mWeapon[0]` is a GUN): list 20 is hidden on armour of modelType 3, list 14 on armour of modelType 4, and list 10 on the body. This runs after step 5.
8. **Underwear:**
   - Trousers (`mUnderwear`, body part 251): shown iff no modelType 5, 7 or 9 armour AND body parts 8 and 110 are drawn.
   - Brassiere (`mUnderwear2`, body part 250): shown iff no modelType 4, 7 or 9 armour AND body parts 5 and 100 are drawn.
9. **Beard:** a model exists only when `mBodyType == 0` and `mBeard` is in the unit type's `BEARD_EDT_MOD_PAL`.
10. **Alpha:** MASK when `alphatest` is set; the test is GREATER for func 4; cutoff = `alphatest_ref`/255. The ref is PS4 MATERIAL_INFO+0x21, which is PC +0x1d.

## What stays unproven

- **Object names by index:** naming the PS4 handles by the PC `.mfx` object at the same index (366, 526, 817, 376, 1075-1083) is a lead. All 15 names are consistent, but no PS4 shader package was read. The handles are not plain CRC32 of the names: `cb_hash.py` found no match.
- **Material to draw state:** I did not trace how `nDraw::Material`'s alpha fields reach `cDraw::mContext.sstate`.
- **The two parts files:** I did not trace that `pl_parts.psi` and `equip_parts.epi` are the `rPlPartsInfo` and `rEquipPartsInfo` that cpEquip holds (`mpPartsInfo` at 0x9d0, `mpEquipPartsInfo` at 0x9d8).
- **Material order:** whether the rModel's material order equals the `.mrl` order (for COLOR_INFO.index).
- **Beard palette:** whether the beard palettes list 0.
- **Scars and later lists:** whether parts 13 and 14 also sit in a pl_parts list after 10, which would overwrite `setScar`'s bits.
- **Type-9 colour:** whether type-9 montages ever carry `modelColor` −1.
- **`hide[]` bound:** no bound check exists in the code; whether the data ever exceeds it is unchecked.
- **Field NPCs:** how a field `uNpc` loads its armour (I read only the one-off NPC route, `uDDOActorModelPl::initEquip`, plus `cPlayerLoadManager::createProtectorEx`'s call), and whether NPCs have underwear models.
- **Group bit:** only that the decompiled text matches the instructions; the mod-32 behaviour comes from `bt` semantics.

## Files

All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/equip-display-evidence-1/`:
- `anchors.out.txt`: every instruction line cited above, by function and range.
- `mfx_objects.py` and `mfx_objects.out.txt`: the PC `D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx` (2,905 objects) at the ELF's handle indices.
- `cbroptest_members.out.txt`: CBROPTest's and `$Globals`'s members, through the sample's `shader-apply-research-1/cbuffer_members.py`.
- `cb_hash.py`: a negative probe. No CRC32 spelling of the CB names matches the handles.

Bundle sources (DWARF):
- `output_2026-12-01_024_merge900/shared/rDDOModelMontage.h` and `.cpp:309-378`
- `shared/cpEquip.h:72-314`
- `shared/uArmor.h:95-120`
- `shared/cEditParam.h`
- `shared/nDraw.h`
- `rMaterial/rMaterial.h:79-103`
- `shared/cDraw.h:216-230`

The IDA copy is `C:/ddon-dwarf-reconstructor-rust/target/ida/equipdisp1/DDOORBIS.elf.i64`. I ran no git commands that change state; the scripts folder is new and uncommitted.
