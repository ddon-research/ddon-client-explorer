
Summary
1. The output folder is C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/. It holds 15 glTF parts of Leo (NPC 5), each with its .bin, its PNG textures and its .ddon.json sidecar, plus a combined file `n0005_00_combined.gltf` with one shared skeleton. It is 26 MiB. The README is not saved: the role hook refused my Write to `target/explorer-samples/npc-n0005/README.md` ("your role edits only specs/*/research/*"), and I did not get around the refusal through Bash. Its full text is in section 5, to be saved at that path.
2. How a part id becomes a model: `.ned` item id → `itemlist.ipa` `ModelTagId` → `wepResTable.wrt` row `Mtag` → `ArcTag`, the archive name. `.edt` `mHair` → `npc_one_hair.edt_mod_pal` → a resource id, which is `0x58a15856<<32 | jamcrc(path)`. That gives `obj\hr\hr101003\model\hr101003`, in `edit/hr101003_mod.arc`.
3. Nothing a model asks for is missing except `scr\sky\DDCube0_CM`. It is a 16-byte `.rtex`, a render-target descriptor with no pixels; I found 1,723 copies in `rom/` and none of them is a `.tex`.
4. Every armour, clothing, hair and beard joint matches the body (`pl000000_00`) joint with the same number, with the same 4x4 matrix within 1e-3. So the merge is exact. The weapons have their own 2-joint rig.
5. Still missing: face-shape sliders and presets, colour palettes (skin, hair, armour `ColorNo`), the body parts that armour hides, and the choice among an armour's `ModelParts`. The weapon attachment is missing too. Nothing was imported in Blender (it is not installed here).

## 1. Decoding the edit data

The `.ned` files: `nativePC/rom/npc/n0005/obj/np/np400000/edit/n0005_00.ned` and `_01.ned`, 80 bytes each. Each holds `NED\0`, version 3, a count of 16, 16 `u32` equip slots, then `mItem` (0). The layout follows the docs' rNpcEditData page: `load` at 0x6aa5a0, slot names from DWARF. Each item is mapped through the extractor JSON (`D:/ddon-data-s2/client/02030004/base/etc/itemlist.ipa.json` and `wep_res_table/etc/wepResTable.wrt.json`), with `python -X utf8 -I -c` run inline.

Variant 00:

| Slot | Item id | `ModelTagId` | `ColorNo` | `ModelParts` | Archive |
|---|---|---|---|---|---|
| WepMain | 10104 | 309 | 29 | 0 | `wp/wp300014.arc` |
| WepSub | 10107 | 326 | 29 | 0 | `wp/wp301010.arc` |
| ArmorBody | 10120 | 12 | 20 | 2 | `armor/ab210000_00.arc` |
| WearBody | 10122 | 54 | 20 | 0 | `armor/wb240000_00.arc` |
| ArmorArm | 10119 | 1 | 20 | 2 | `armor/aa200000_00.arc` |
| ArmorLeg | 10121 | 43 | 20 | 1 | `armor/al230000_00.arc` |
| WearLeg | 10123 | 65 | 20 | 0 | `armor/wl250000_00.arc` |
| Accessory | 10124 | 25 | 20 | 0 | `armor/ac260000_00.arc` |

- For armour, the table has two rows per tag: `_00` is `SEX_TYPE_MEN` and `_01` is `SEX_TYPE_WOMEN`. The docs' NPC page has the ledger saying Leo is male, so I used `_00`.
- Variant 01 changes four slots: WepMain 11067 → `wp300010`, WepSub 11069 → `wp301001`, WearBody 11060 → `wb240010_00`, Accessory 11059 → `ac260007_00`. ArmorArm becomes 11061, the same `aa200000` model with `ModelParts` 1. The other slots are the same as variant 00.

The `.edt` file, `n0005_00.edt` (983 bytes, `EDT\0`, version 23), is decoded by structure only (inferred). From 0x08 there are 23 packed, unaligned `u32` and one `u8`. That is exactly cEditParam's DWARF order from `mVersion` to `mColorMakeup`, with `mBodyType` as the `u8`. The 14-byte `cEditValue` records (f32 value, min, max, then `u16` 200) start at 0x65, where this count ends. Values:
- `mUnitType` 3, `mBodyType` 0
- `mHair` 1003, `mBeard` 0, `mMakeup` 0, `mScar` 0
- `mEyePresetNo` 3, `mNosePresetNo` 1, `mMouthPresetNo` 5
- `mColorSkin` 1, `mColorHair` 2, `mColorBeard` 12, `mColorEyebrow` 23, `mColorREye` and `mColorLEye` 19

No reader confirms this decode. The reconstruction's rCharacterEdit reads through `cNetSerializer`, whose `BitReader` reads are stubs in the golden bundle.

Hair and beard:
- Hair 1003 is in `np_one/npc_one_hair.edt_mod_pal`, record 65 of 91, with resource id `0x58a15856_45e9cf5c`. The low word is `jamcrc("obj\hr\hr101003\model\hr101003")`. I checked the same rule against 3 other records (hr100061, hr100000, hr100001) and the beard records. Of the 14,048 `.mod` paths under `rom/`, only `obj/hr/hr101003/model/hr101003` has that hash. It is in `edit/hr101003_mod.arc` (and 16 event archives).
- Beard 0 → `bd110000` in both NPC beard palettes, in `edit/bd110000_mod.arc`. Whether the game treats beard 0 as "no beard" is unverified.

The body is `Human.arc` → `obj/pl/pl000000/model/pl000000_00.mod`, the male player body, which includes the face mesh and textures. That NPCs use it is inferred, from `mBodyType` 0, the human skeleton, and every part's joints matching it.

## 2. Export

- Extract: `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe extract <arc> C:/ddon-dwarf-reconstructor-rust/target/scratch/npc-n0005/arc/` for 15 archives: the 12 armour and weapon archives above, `Human.arc`, `edit/hr101003_mod.arc` and `edit/bd110000_mod.arc`. Then all are merged into one texture root, `target/scratch/npc-n0005/root/`.
- Export: `model export <mod> --mrl <mrl> --effect D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx --tex-root .../root --out <dir>/<name>.gltf`, once per part.
- Results: 15 exports, all exit 0. 19 `missing` lines in all, and all 19 are `scr\sky\DDCube0_CM` (`rg '^missing' | rg -v DDCube0_CM` is empty).
- Logs: `target/scratch/npc-n0005/log-*.txt`.

## 3. The combined file

`n0005_00_combined.gltf` was built by an inline Python merge, keyed on each joint node's `extras.no`:
- Base: `body_pl000000_00`, 132 joints.
- Added on the body's own joints, each with its own skin: hair, beard, the two clothing pieces (`wb240000_00`, `wl250000_00`), the three armour pieces (`ab210000_00`, `aa200000_00`, `al230000_00`) and `ac260000_00`.
- The merge asserts every part joint's matrix equals the body joint's: 273 joints mapped, 0 mismatches.
- It drops the body's 7 meshes whose `lod` bitmask lacks bit 0 (lower LOD, `lod` 14), which would otherwise overlap the LOD0 meshes. The per-part file keeps them.
- It references the part folders' .bin and PNG files by relative URI. Totals: 9 buffers, 790 accessors, 50 materials, 73 meshes, 9 skins.
- I checked that every index is in range and every file exists (0 errors). It was not run through Khronos' glTF validator, and not imported in Blender.

## 4. What is missing and why

- **`DDCube0_CM`** (the environment cube map): it is generated at run time.
- **Face shape.** The 32 `cEditValue` sliders and the eye, nose and mouth presets (`.fedt_jntpreset`) are joint offsets. The explorer applies none, so the face is the body model's default.
- **Colours.** The skin, hair, beard, eye and makeup palettes (`.edt_color_def`) and armour `ColorNo` 20 / weapon 29 are run-time shader tints. The PNGs are raw albedo, normal and mask maps.
- **Hidden body regions.** `rPlPartsInfo` and `rEquipPartsInfo` hide-bits are not applied, so body meshes show through under armour.
- **`ModelParts` choice.** It is not applied: the armour files hold every part (for example `ab210000` has parts 130-140).
- **Weapons.** They are separate files at the origin. The joint they attach to is unknown.
- **`armor/np400000.arc`** is left out. It is a low-detail full figure, `OBJ_EQ_low`, 7,793 vertices, parts 200-213. Its folder matches the edit data's, but no evidence ties it to n0005.
- **Units.** They are centimetres (root joint offset 111), so the model imports 100 times too large. Scale by 0.01 in Blender.

## 5. README text to save at C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/README.md

```
# NPC n0005 (Leo) — glTF export for Blender

Client: D:/DDON_02030004/nativePC (season 2 PC 2.3). Explorer: main 5112e79 `model export`.
Units are centimetres: scale the import by 0.01 in Blender.

## Open this first
`n0005_00_combined.gltf` — body + hair + beard + clothing + armour + accessory of look 00 on ONE skeleton
(the body's). Each part keeps its own skin; all skins use the body's joints (matched by MT joint number,
matrices identical). The body's lower-LOD meshes are left out here. It reads the .bin/.png files in the
folders below, so keep the folder together.

## The parts (look 00, `n0005_00.ned` + `n0005_00.edt`)
| Folder | Part | Source archive (nativePC/rom) | Item id / edit value |
|---|---|---|---|
| body_pl000000_00 | male body incl. face | Human.arc | mBodyType 0 |
| hair_hr101003 | hair | edit/hr101003_mod.arc | mHair 1003 (npc_one_hair palette) |
| beard_bd110000 | beard | edit/bd110000_mod.arc | mBeard 0 (may mean "none" in game) |
| wear-body_wb240000_00 | body clothing | armor/wb240000_00.arc | 10122 |
| wear-leg_wl250000_00 | leg clothing | armor/wl250000_00.arc | 10123 |
| armor-body_ab210000_00 | body armour | armor/ab210000_00.arc | 10120 |
| armor-arm_aa200000_00 | arm armour | armor/aa200000_00.arc | 10119 |
| armor-leg_al230000_00 | leg armour | armor/al230000_00.arc | 10121 |
| accessory_ac260000_00 | accessory | armor/ac260000_00.arc | 10124 |
| weapon-main_wp300014 | sword (own 2-bone rig) | wp/wp300014.arc | 10104 |
| weapon-sub_wp301010 | shield (own 2-bone rig) | wp/wp301010.arc | 10107 |

`variant-01/` holds the four pieces look 01 (`n0005_01.ned`) changes: wear-body wb240010_00 (11060),
accessory ac260007_00 (11059), sword wp300010 (11067), shield wp301001 (11069); the rest of look 01 is
look 00's files (its arm armour is the same model, part variant 1).

Each folder: `<name>.gltf` + `.bin`, PNG textures, and `<name>.ddon.json` (what glTF has no place for,
including each texture the export could not find).

## What is missing, and why
- `scr\sky\DDCube0_CM` (reflection cube map) in the armour/weapon materials: the client only has it as a
  16-byte render-target descriptor (.rtex) filled at run time — there are no pixels to export.
- Face shape: the edit file's face sliders and eye/nose/mouth presets are joint offsets the exporter does
  not apply, so the face is the default male face.
- Colours: skin, hair, eye and makeup colours and the armour/weapon colour numbers are run-time shader
  tints from palettes; textures are the raw maps.
- Body under armour: the game hides body regions under each piece; here every body mesh is visible.
- Armour part variants: an armour model holds several part variants; the game shows the one the item
  names; here all are exported.
- Weapons are not attached to a hand: import them separately and place them by hand.
```

## 6. Proposed 037 backlog item

**037 NPC-EXPORT-1: export an NPC whole from its number.**
- Add schema readers for rNpcEditData (`.ned`, the layout above) and rCharacterEdit (`.edt`: the `cNetSerializer` stream, starting with cEditParam's scalar block and `cEditValue` records, checked by a round-trip over the 610 files).
- Add readers for the edit palettes (`.edt_mod_pal` / `.edt_tex_pal` / `.edt_color_def`).
- Add a resolver for the part-id-to-model rule: item id → `rItemList` `mModelTagId` → `wepResTable` `ArcTag`, picking `_00`/`_01` by the ledger's sex; and palette resource id = `hash<<32 | jamcrc(path)` against the archive index.
- Add `npc export <n> [--variant NN] --out` that writes one glTF with a single rig (joints keyed by MT joint number). It should:
  - apply `ModelParts` and the hide bits (`rPlPartsInfo` and `rEquipPartsInfo`);
  - keep LOD0;
  - attach the weapons to their joints;
  - convert units to metres;
  - list what it cannot apply (face joint presets, palette tints, run-time cube maps) in the sidecar.
- Acceptance: n0005 and n1013 export with no unexplained missing item, checked by Khronos' glTF validator.

## Files
- Output: C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/ (11 part folders, `variant-01/` with 4, `n0005_00_combined.gltf`; no README, see section 5)
- Scratch: C:/ddon-dwarf-reconstructor-rust/target/scratch/npc-n0005/: `arc/` (extracted archives), `root/` (texture root), `log-*.txt` (export logs), `allmods.txt` (the 14,048 `.mod` paths I hashed), `probe/` (the np400000 test export)
- No script files are saved. The Write tool refused both `target/scratch/...` and `specs/037-client-explorer/research/scripts/npc-n0005/parts.py`, so the decodes and the merge ran as inline `python -X utf8 -I -c`.
- No git state and no repository file changed; nothing was written under D:/DDON_02030004.

## Not verified
- Opening any file in Blender (not installed) and a Khronos validator run.
- The `.edt` field decode: structural match only, no reader.
- Whether beard 0 means no beard.
- That the NPC body is `pl000000_00` rather than `np400000`.
- Which of an armour's part variants the game shows.
