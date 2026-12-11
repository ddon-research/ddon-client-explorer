
The game reads all 7 colour fields in one function: `cpCharacterEdit::calcMaterial` (0x4647d0), which runs every frame (`move` → `calcFacialEdit` → `calcMaterial`).
Each field is a row index into one of three palettes from `character_edit_common.arc`: skin (`mpColorDef[0]`), hair (`[1]`) and makeup (`[2]`).
The row's `mColor` goes into a named shader constant of each material whose `.mrl` `id` matches (`MATERIAL_INFO.id` becomes `nDraw::Material::mID`).
The constants are `$Globals.fAlbedoColor` (xyz), `$Globals.fAlbedoBlendColor` (xyzw, skin only) and `CBBurnCommon.fBAlbedoBlendRate` (worked out from the skin colour). I named each by decoding the ELF's handles against the PC `DDOShaderPackage.mfx`.
For Leo: all 19 body, 2 hair and 1 beard materials resolve to names and ids, and his 7 indices pick in-range rows. What is still unread: how the shader uses `fAlbedoBlendColor` on skin, and the makeup model.

# plan-EDIT-COLOR-EVIDENCE-1: how the game applies a character's edit colours to its model (037 B123)

Sources:
- **ELF:** IDA 9.5 on a private copy, `C:/ddon-dwarf-reconstructor-rust/target/ida/editcolor1/DDOORBIS.elf.i64`. I checked it is 64-bit with image base 0, and only read it.
- **PC data:** read-only, `D:/DDON_02030004/nativePC`.
- **Explorer:** release build `target/explorer/main-release/release/ddon-client-explorer.exe`, checked against source `D:/ddon-client-explorer` at 4b2c5c0.

IDA only corroborates here. Where its local types disagree with the ELF's code, I follow the code: its `cCharacterEditColorDef` and `uArmor` types are missing the 16-byte alignment of `MtVector4`.

## 1. The chain, from the ELF

1. **The NPC loads its edit data.** `uNpc::initCharacterEdit` (0xca7e90) formats `obj\np\np400000\edit\n%04d_%02d` and loads it as `rCharacterEdit`. It then calls `uHuman::initCharacterEditCommon` (0xc8ab40), which calls `cpCharacterEdit::setResource` and then `cpCharacterEdit::updateBody` (0x45d850).
2. **`updateBody` loads the three palettes** with `sArchiveManager::createRes_2(tag, "character_edit_common", RES_ID…)`:
   - `RES_ID_COLOR_SKIN_EDT_COLOR_DEF` → `mpColorDef[0]`
   - `RES_ID_COLOR_HAIR_EDT_COLOR_DEF` → `mpColorDef[1]`
   - `RES_ID_COLOR_MAKEUP_EDT_COLOR_DEF` → `mpColorDef[2]`

   No other function refers to these strings. The palette's DTI is referenced only by its own class code, and `setColorDef` (0x45a840) is called only by `createProperty`.
3. **The lookup.** The palette's virtual slot 17 (vtable 0x23d0800 + 0x88) is `rTbl2<cCharacterEditColorDef>::getData(u32 idx)` (0x1a7d4c0). It returns `mpData + 64*idx` when `idx < mDataNum`, and null otherwise; on null nothing is written.
   - The `s32` field is passed unchanged, so a negative index also gives null.
   - `mUse` is not read anywhere on this path.
4. **The colour read.** `calcMaterial` reads the element at +0x20, which is `mColor`.
   - In `rCharacterEditColorDef::loadData` (0x652e40), the base fields come first, then `mUse` (u8), then 4 f32 stored at 0x20/0x24/0x28/0x2C, then 4 u32 packed as bytes into `mUIColor` at 0x30.
   - This agrees with the explorer's `tbl2/classes.rs` (`mColor.x` at `member_offset` 0x20; `r32..a32` = `mUIColor`).
5. **The handle decode.** `nDraw::Material::setVectorF`/`setScalarF` (0x116ac60/0x116ac10) always write constant buffer 0x7B2C216E. Within the handle:
   - bits 12-21 are the float offset;
   - bits 10-11 are the component count minus 1;
   - bits 22-31 are the buffer's effect-file object index.

   `getConstantBuffer` (0x1166990) matches `cbuffer & 0xFFF` against the state's object index.
6. **Handles named in the PC effect file** (`scripts/cbuffers.py`, `names.py`; outputs `out/cbuffers.txt`, `out/names.txt`):

   | Handle | Name in `DDOShaderPackage.mfx` | Float offset, count |
   |---|---|---|
   | 0x7B2C216E | `$Globals` | buffer |
   | 0x5B801801 | `$Globals.fAlbedoColor` | 1, 3 |
   | 0x5B804C01 | `$Globals.fAlbedoBlendColor` | 4, 4 |
   | 0x5B808001 | `$Globals.fDetailNormalPower` | 8, 1 |
   | 0x6D828326 | `CBBurnCommon` | buffer |
   | float 7 of `CBBurnCommon` | `fBAlbedoBlendRate` (store at +0x1C) | 7, 1 |
   | float 8 of `CBBurnCommon` | `fBAlbedoBlendRate2` (store at +0x20) | 8, 1 |
   | 0xCD06F36D | `tAlbedoMap` (`BaseMap`; also `Material::setBaseMap`) | texture |
   | 0xFF5BE36E | `tAlbedoBlendMap` | texture |

   **Cross-check:** `rDDOModelMontage::applyCoreColor` uses buffer 0x6C80120E. That is object 0x20E, `CBMaterial`, whose float 4 is `fReflectiveColor`. This matches the explorer's montage mapping (`montage/color.rs`).
7. **The material id.** `rMaterial::loadEnd` (0x11d3bf0) sets `mID = MATERIAL_INFO` word 0x1C bits 13-28 (`id:16`). The explorer reads it as `material.rs` `id`, but marks the field `#[field(skip)]`/`bw(ignore)`.

## 2. The 7 rows

The functions for every row are `cpCharacterEdit::calcMaterial` 0x4647d0, which uses `rTbl2<cCharacterEditColorDef>::getData` 0x1a7d4c0. The palettes are loaded by `updateBody` 0x45d850. `uArmor::move` (0x87dfb0) is used only for hair and beard.

| Field (`cEditParam` offset) | Palette and row | Target (material `mID`, model) |
|---|---|---|
| `mColorSkin` (0x54) | skin `[mColorSkin]` | **Body id 3, 4:** `$Globals.fAlbedoBlendColor` ← `mColor.xyzw`, and `CBBurnCommon.fBAlbedoBlendRate` ← `(1 - (r+g+b)/3) * 0.5` (constants −3.0, 1.0, 0.5 at 0x1F1C064..6C). **Body id 7:** `$Globals.fAlbedoColor` ← `mColor.xyz`. **Makeup model id 10:** `fAlbedoBlendColor` ← xyzw. |
| `mColorHair` (0x58) | hair `[mColorHair]` | **Hair model (`mpEquip->mHair`) id 5:** `$Globals.fAlbedoColor` ← xyz. When the hair is baked, it is set on the `cEquipInfo` materials. When it is not, `uArmor::mChangeColor = 1` and `uArmor::mColor = mColor`, and `uArmor::move` sets `fAlbedoColor` on its id 5 materials each frame. |
| `mColorBeard` (0x5C) | hair `[mColorBeard]` | **Beard model id 5:** `fAlbedoColor` ← xyz, by the same two routes as the hair. |
| `mColorEyebrow` (0x60) | hair `[mColorEyebrow]` | **Body id 5 and 6:** `fAlbedoColor` ← xyz. Id 6 also gets `tAlbedoMap` ← the eyebrow texture, and `setBaseUVOffset(-mEyebrowUVOffsetX.mValue, mEyebrowUVOffsetY.mValue)`. |
| `mColorREye` (0x64) | makeup `[mColorREye]` | **Body id 1:** `fAlbedoColor` ← xyz |
| `mColorLEye` (0x68) | makeup `[mColorLEye]` | **Body id 2:** `fAlbedoColor` ← xyz |
| `mColorMakeup` (0x6C) | makeup `[mColorMakeup]` | **Makeup model (`mpEquip->mMakeup`) id 10:** `fAlbedoColor` ← xyz, plus `tAlbedoMap` ← `mpMakeupTex` and `tAlbedoBlendMap` ← `mpScarTex`. |

Other things `calcMaterial` sets that are not colours:
- **Body id 3:** `fBAlbedoBlendRate2` = `lerp(mWrinkleAlbedoBlendRate.mMin, .mMax, mWrinkle.mValue)`, and `fDetailNormalPower` from `mWrinkleDetailNormalPower` the same way.
- **Body id 4:** the same two constants from `mMuscle`, `mMuscleAlbedoBlendRate` and `mMuscleDetailNormalPower`.
- **Body `mPartsDisp`:** bit 0x1000 is on when there is an eyebrow texture; bits 0x2000 and 0x4000 follow `cEditParam::mFlag` & 4 and & 8.

**The eyebrow texture.** `cpCharacterEdit::requestArcLoad` (0x466f50) checks `mEyebrowTexNo` against `RES_ID_EYEBROW_EDT_TEX_PAL` (`findTexturePalette`). It then loads archive `pl000000_eyebrow_%02d_BM_dds` (`RES_ID_DDS`) in `setupEyebrow` (0x467b80).

## 3. Leo (n0005_00), measured

- **Materials:** `scripts/material_names.py` and `mrl_ids.py` resolve the `.mrl` names by JAM CRC-32 against the `.mod` material names; all 22 resolve.
- **Body `pl000000_00`:**
  - id 4: `OBJ_Skin__body`, `arm`, `hand`, `foot`, `leg`, `waist`
  - id 3: `OBJ_Skin__head00`, `ear00`, `face00`, `neck00`
  - id 1: `OBJ_EYE__right`; id 2: `OBJ_EYE__left`
  - id 6: `OBJ_Alfa__`; id 7: `OBJ_Crack__pawn`, `OBJ_Crack__pL`
  - id 0 (nothing applied): `OBJ_inside__`, `OBJ_Hair__`, `OBJ_Alfa__shadow`, `OBJ_Shadow__`
- **Hair `hr101003`:** `OBJ_Alfa__10`, `OBJ_Hair__10`, both id 5.
- **Beard `bd110000`:** `OBJ_Alfa__11`, id 5.
- **Rows** (`scripts/leo_rows.py`; the `.edt` decode is by structure only, as in `npc-n0005-export.md`):

  | Field | Index | Palette row (`mColor`) |
  |---|---|---|
  | skin | 1 | skin[1] (1.09558, 1.047619, 0.986682, 1.0) |
  | hair | 2 | hair[2] (2.6, 2.149516, 1.831527, 1.0) |
  | beard | 12 | hair[12] (2.2, 1.690506, 1.330864, 1.0) |
  | eyebrow | 23 | hair[23] (1.5, 1.227422, 0.833334, 1.0) |
  | right and left eye | 19 | makeup[19] (0.331369, 0.329, 0.611, 1.0) |
  | makeup | 0 | makeup[0] (0.94, 0.66, 0.66, 1.0) |

  Palette sizes: skin 95 rows, hair 130, makeup 90. Leo's `mEyebrowTexNo` is 0, and `edit/pl000000_eyebrow_00_BM_dds.arc` exists.

## 4. The PC 2.3 files

- **Palettes:** `nativePC/rom/character_edit_common.arc` (57 entries) →
  - `obj/pl/pl000000/edit/palette/common/color_skin.edt_color_def`
  - `…/color_hair.edt_color_def`
  - `…/color_makeup.edt_color_def`

  All three are tbl2 version 34. Their SHA-256s equal those of the loose copies in `rom/character_edit_common/`.
- **The `RES_ID` → file pairing** comes from the names (`COLOR_SKIN` → `color_skin`), inside the archive the code names. It is inferred: I did not read the archive-list table.
- **Targets:** each model's `.mrl` (its `MATERIAL_INFO.id`) and the effect file `usershader/DDOShaderPackage.mfx`.
- **Eyebrow textures:** `rom/edit/pl000000_eyebrow_NN_BM_dds.arc` (28 archives).

## 5. The rule for the Rust export (explorer terms)

1. **Load the palettes.** Read the three palettes from `character_edit_common.arc` as `CharacterEditColorDef::V34`: skin = `mpColorDef[0]`, hair = `[1]`, makeup = `[2]`.
2. **Pick the row.** For each field, `row = records.get(idx)` when `0 <= idx < records.len()`. When there is no row, keep the material's own `.mrl` constant: nothing is applied, and this is not an error. Do not check `use_`.
3. **Override the constants.** For each exported material, override its named constants by its `.mrl` `MATERIAL_INFO.id` and the model's role (body, hair, beard, makeup), using the section 2 table. Override them the same way a montage `ColorChoice` replaces `ConstantMember`s, before the colour bake:
   - `ConstantMember { buffer: "$Globals", member: "fAlbedoColor" }` ← `[color_x, color_y, color_z]`;
   - `ConstantMember { buffer: "$Globals", member: "fAlbedoBlendColor" }` ← `[color_x, color_y, color_z, color_w]`, for skin ids 3/4 and makeup id 10;
   - `CBBurnCommon.fBAlbedoBlendRate` ← `0.5 * (1 - (x + y + z) / 3)` from the skin row, for ids 3/4.
4. **Bake.** The existing bake (`albedo = a.rgb² * fAlbedoColor`, `ddon-cli/src/model/colors.rs`) then applies wherever the material's shader reads that constant.
5. **Explorer fix.** The explorer needs `MATERIAL_INFO.id` exposed to the export; it is read today but skipped from the field table.
6. **Hair and eyebrow.** Leo's hair and beard (id 5) and eyebrow (id 6) can move from `NotApplied` to applied through `fAlbedoColor`. So can his eyes (ids 1/2) and the crack materials (id 7).
7. **Skin.** Skin (ids 3/4) changes `fAlbedoBlendColor`, not `fAlbedoColor`. Whether that can be baked depends on the skin shader's `FAlbedo`/`FUVAlbedoBlendMap` choice. `OBJ_Skin__head00` has `tAlbedoBlendMap = pl000000_facemask_BM`. The explorer already marks a view-normal albedo blend as not applied.

## 6. Unread or not verified

- **How the shader uses `fAlbedoBlendColor`.** I did not read which `FAlbedo`/`FUVAlbedoBlendMap` functions `OBJ_Skin__*` choose, or the HLSL that uses `fAlbedoBlendColor` and `fBAlbedoBlendRate`. So whether the skin tint can be baked is open.
- **The makeup model.** I did not read how `mpEquip->mMakeup` is chosen from `mMakeup`, or whether Leo's `mMakeup` 0 means no makeup model. Nor did I read where `mpMakeupTex`/`mpScarTex` load from.
- **Handle bits.** The low 10 bits and the upper hash bits of the handles are not decoded. The naming rests on the object index and float offset in the PC effect file, which agree at 7 independent points (the 6 handles in calcMaterial plus `CBMaterial.fReflectiveColor`). The PC client's own code was not read.
- **`uArmor::move`'s guard.** IDA labels the field at 0x24A8 `mpWepResData`. Because IDA's `uArmor` type lacks the 16-byte alignment of `mColor` (the code writes `mColor` at 0x2490), the real field there is probably `mpOwner`. That is inferred; I did not consult the DWARF DIE.
- **The `cCharacterEditColorDef` layout** rests on the 64-byte stride, the `loadData` stores and the explorer's offsets, not on a DWARF DIE read in this package.
- **Leo's route.** For Leo, the branch conditions in `uNpc::initCharacterEdit` (the controller DTI check, the `mNpcId` range) were not fully followed. The MtDTI names are filled at runtime, so they did not resolve statically.
- **`findTexturePalette`.** How it validates `mEyebrowTexNo` against `eyebrow.edt_tex_pal` was not read.
- **The `.edt` decode** is still by structure only, as in `npc-n0005-export.md`.
- **The 7-field member-xref census** is incomplete by nature: IDA's member xrefs miss untyped reads, including `calcMaterial`'s. Instead, I scanned the decompiled `cpCharacterEdit::`/`uCharacterEdit::`/`cEditParam::` functions (226) for the names, and checked that no other code loads the palette.

## Files

All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/edit-color-evidence-1/scripts/`:
- `cbuffers.py`, `names.py`, `mrl_ids.py`, `material_names.py`, `leo_rows.py`
- `regenerate.sh`: rebuilds the explorer exports these read.
- `out/`: `cbuffers.txt`, `names.txt`, `mrl_ids.txt`, `material_names.txt`, `leo_rows.txt`.

I deleted the large regenerable exports (13 MB: the archive extraction, the effect JSON, the glTF), because they are game data and should not be committed.
No git, IDA or `tasks.md` state was changed.
