Slots: none.

# Brief: plan-EDIT-DATA-1: rNpcEditData (`.ned`) and rCharacterEdit (`.edt`) read and written back, with the equipment, scar, body, unit, colour and slider accessors NPC export needs (037 B105, B62 P4)

Role: implementer, plan-EDIT-DATA-1. Backlog B105 (037). Time box: 2 hours. At 1.75 hours, commit and end with a handoff. ITEMLIST-1 (B106) follows you in this worktree.

IDA: none.

Usage: `npc export` (B62) starts from an NPC's `.ned` (what it wears) and `.edt` (its look). NPC-SAMPLE-1 decoded both with inline Python; the explorer reads them itself. LEO-PREVIEW-2 (B120) left Leo's hair, skin and brow colours and his face sliders to this package via B62: this package reads the numbers that choose them; applying them is not in it (decision E1). The two classes are 2 of the 95 unread classes (PREP4-READERS census rows 4 and 6: 610 `.edt`, 599,630 bytes; 585 `.ned`, 46,800 bytes); FRAMED-1 (B94) skips both, so no other package holds them.

**Coordinator's rulings (2026-12-02, PREP9):**
- **E1:** the reader and its `colors()`/`values()` accessors only; how the game applies an edit colour is evidence first (EDIT-COLOR-EVIDENCE-1, an IDA researcher), and until it lands B62 reports the colours `NotApplied`. Never pick a palette row or a shader input by a sample's look.
- **Worktree:** montage-1 (ENEMY-MONTAGE-1, B74, follows it there).

## Where you work

The explorer's kept worktree `D:/ddon-client-explorer-wt/montage-1` (free since MONTAGE-COLOR-1 merged; its target is 13 GB on C, `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/montage-1`), on a new branch from its root: `git switch -c edit-data-1 main` (main 4b2c5c0). If the coordinator has given montage-1 to ENEMY-MONTAGE-1 (B74), a new worktree instead: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/npc-readers-1 -b edit-data-1 main`, `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/npc-readers-1` (no new target on D). Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/edit-data-1/`.

The explorer's `AGENTS.md` is binding: the domain on bytes; a layout cites its source by function where the type is defined (`rNpcEditData::load`, `cEditParam::load`); comments as the code is now, no provenance; tests in `tests/` as rstest tables; no Python. Gate: `cargo xtask check`, then conformance in release: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'` (until CHECK-CLIENT-RELEASE-1, B119, lands, run `cargo xtask check` with `DDON_CLIENT_DIR` unset). Never push; never write into the client folders.

**Running beside you:** MOTION-POSE-1 (B78, `model-vertex-1`) edits `crates/ddon-client/src/lib.rs` (a module line and the doc list) and adds a `families!` line to `crates/ddon-cli/tests/conformance/main.rs`; TEXTURE-RESOLVE-1 (B59) adds one there too. Your lines in both files are additive; whichever lands later rebases.

## What exists on main 4b2c5c0 (check, do not redo)

- `rNpcEditData` and `rCharacterEdit` appear only in `crates/ddon-client/src/dti_table.rs`: l. 175 `(0x4a6a1348, "ned", "rNpcEditData")`, l. 149 `(0x3e894fe7, "edt", "rCharacterEdit")`. No reader, no schema.
- **The model to follow:** PARTS-DISPLAY-1's hand readers, `crates/ddon-client/src/parts_info.rs` (`PlPartsInfo`, `EquipPartsInfo`), registered in `crates/ddon-client/src/catalog.rs` (l. 130-131, one line each in the resource list) and `lib.rs` (`pub mod parts_info;` and the doc list, l. 33-35), with schemas `crates/ddon-cli/schemas/rPlPartsInfo.schema.json` written by `cargo xtask schemas`, unit tests `crates/ddon-client/tests/parts_info.rs`, and conformance `crates/ddon-cli/tests/conformance/parts.rs` with its `families!` line (merge 9d59d6c).
- **The edit palettes are already read** (TABLE-1's tbl2 emitter, `crates/ddon-client/src/tbl2/classes.rs`): `rCharacterEditColorDef` (`.edt_color_def`, l. 1306-1323; record `cCharacterEditColorDef`, l. 1279: `mIconNo`, `mReleaseVersion`, `mFlag`, `mUse`, `mColor.x..w`, `r32 g32 b32 a32`), `rCharacterEditModelPalette` (`.edt_mod_pal`, l. 1347; `mPath` u64 is a resource key), `rCharacterEditTexturePalette` (`.edt_tex_pal`, l. 1462).
- **How colours reach `model export` today:** only the equipment's montage colour set. `--color <N>` is the item's `mColorNo` and `--model-parts` its `ModelParts` (`crates/ddon-cli/src/model.rs` l. 96-107); MATERIAL-TRANSLATE-1 (4b2c5c0) bakes the set through the material's colour mask (`crates/ddon-cli/src/model/colors.rs`, `color_mask`, `MaskConstants`) into one `KHR_materials_variants` variant per set. Hair, skin, beard, brow, eye and make-up colours are not montage sets, and no code on main applies them; how the game applies them is not located (NPC-SAMPLE-2's report, `research/npc-sample-2/report.md` l. 215: "0-based palette indices and a plain multiply are assumptions").

## The sources (the reconstruction's 031 bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-11-28_031_merge671`; the 2026-12-01 bundle the old draft named is gone)

- `rNpcEditData/rNpcEditData.cpp`: `load` (0x6aa5a0, "Proven from the ELF") reads `0x44454E` (`NED\0`), version 3 (else fails), a `u32` count, then `count * 4` bytes into `mEquip`, then `mItem`; `save` (0x6aa680, proven) writes `NED\0`, 3, **16**, 64 bytes, `mItem`. So the count is not bounded on load and is always 16 on save: keep the count as read so every file writes back, and report a count other than 16 (step 4).
- `rNpcEditData/rNpcEditData.h` l. 62-87: the union at 0x70 names the 16 slots `mEquipDummy`, `mWepMain`, `mWepSub`, `mArmorHelm`, `mArmorBody`, `mWearBody`, `mArmorArm`, `mArmorLeg`, `mWearLeg`, `mAccessory`, `mJewelry1`..`mJewelry5`, `mLantern`; `mItem` at 0xb0.
- `shared/cEditParam.cpp`: `cEditParam::load` (l. 421, proven): `mVersion`, `mUnitType`, `mFlag` (`u32`), `mBodyType` (`u8`), then 20 `s32` in this order: `mHair`, `mBeard`, `mMakeup`, `mScar`, `mVoice`, `mVoicePitch`, `mRace`, `mPersonality`, `mSpeechFreq`, `mEyePresetNo`, `mNosePresetNo`, `mMouthPresetNo`, `mEyebrowTexNo`, `mColorSkin`, `mColorHair`, `mColorBeard`, then the four to `mColorMakeup` (read them from l. 421-470), then 63 `cEditValue` (f32 value, min, max; s16 `mDiv`). 8 + 93 + 63 x 14 = 983 bytes. `cEditParam::save` (l. 711) is only "Approximate from the ELF": check its order against the load and say which the writer follows.
- `shared/cEditParam.h`: `UNIT_TYPE_PL` 0, `_PAWN` 1, `_NPC` 2, `_ONEOFF_NPC` 3 (l. 105-109); `FLAG_ARISEN_SCAR_SET` 1, `FLAG_PAWN_SCAR_SET` 2, `FLAG_ARISEN_SCAR_DISP` 4, `FLAG_PAWN_SCAR_DISP` 8 (l. 118-121).

## Do

1. **Measure first** (a conformance test, `conformance:` lines): the 585 `.ned` and 610 `.edt` loose files, their versions and sizes; the `.ned` count histogram; the histograms of `.edt`'s `mBodyType`, `mUnitType` and `mFlag`'s low four bits. Expected (measured: PREP4-READERS census rows 4 and 6; NPC-EXPORT-PREP-1 §0 fact 1): every `.edt` is 983 bytes; `.ned` files total 46,800 bytes, so 80 each if all are count 16.
2. **rNpcEditData** (`ddon_client::npc_edit`, binrw from `rNpcEditData::load` and `save`, cited where the type is defined): magic, version 3 (another version kept as `Unknown` bytes), the count as read and that many `u32`, then `mItem`. Accessors: `equipment(slot: EquipSlot) -> Option<u32>` over an enum of the 16 slot names above, and `item()`.
3. **rCharacterEdit** (`ddon_client::character_edit`, binrw from `rCharacterEdit::load` 0x651fc0 and `cEditParam::load` 0x94f20): magic `EDT\0`, version 23, then the param as above, each field by its member name. Accessors:
   - `scars() -> Scars { arisen_set, pawn_set, arisen_disp, pawn_disp }` from `mFlag` bits 1, 2, 4, 8;
   - `unit_type()` an enum from `UNIT_TYPE_*` with an `Other(u32)` arm; `body_type()`;
   - `colors() -> EditColors` with the seven colour indices (`mColorSkin` .. `mColorMakeup`) as read, `s32`, and the parts (`mHair`, `mBeard`, `mMakeup`, `mScar`, `mEyebrowTexNo`) and presets (`mEyePresetNo`, `mNosePresetNo`, `mMouthPresetNo`);
   - `values() -> &[EditValue; 63]` with each value's member name.
   These are what B62 reports as Resolved or NotApplied; nothing here maps an index to a palette row.
4. **Data checks reported as warnings** (`conformance:` lines with counts): `.ned` files whose count is not 16; `.edt` files whose `mUnitType` is not 3 (the one-off NPC route is the one the ELF read proves; a field NPC's armour route is unproven, EQUIP-DISPLAY-EVIDENCE-1 "What stays unproven"); files with `mBeard` set and `mBodyType` not 0 (the beard loads only for body type 0, its rule 9).
5. **Conformance:** 585 of 585 and 610 of 610 read and written back byte for byte, and crossed PC -> PS4 -> PC as the family does (both loads read only `u32`, `u8`, `s32`, `f32` and `s16`, so `Ps4Route::Same` if the PS4 layout agrees; say which). Named rows: n0005's `.edt` (the sample's values, from an unconfirmed decode in `research/npc-n0005-export.md` §1: `mUnitType` 3, `mBodyType` 0, `mFlag` 0, `mHair` 1003, `mBeard` 0, `mColorSkin` 1, `mColorHair` 2, `mColorBeard` 12, `mColorEyebrow` 23, `mColorREye` and `mColorLEye` 19) and n1013's (`mUnitType` 3, `mBodyType` 1); n0005_00.ned's slots against the sample README's item ids (10104, 10107, 10119-10124).
6. **Tests** (rstest tables, synthetic bytes): a full file of each; a wrong magic; an unknown version (kept as `Unknown`); a `.ned` count of 0, of 16 and of 17; a truncated file, refused by name; each scar bit; each unit type and `Other`.
7. If VERIFY-UNREAD-1 (B93) has merged before you, lower its unread ratchet by 2.

## Files

New `crates/ddon-client/src/npc_edit.rs` and `crates/ddon-client/src/character_edit.rs`; `crates/ddon-client/src/lib.rs` (module lines and the doc list: shared with MOTION-POSE-1); `crates/ddon-client/src/catalog.rs` (two registry lines); new `crates/ddon-cli/schemas/rNpcEditData.schema.json` and `rCharacterEdit.schema.json` (`cargo xtask schemas`); new `crates/ddon-client/tests/npc_edit.rs` and `character_edit.rs`; a new `crates/ddon-cli/tests/conformance/edit.rs` and its `families!` line (shared with MOTION-POSE-1 and TEXTURE-RESOLVE-1). No `model export` file.

## Decision for the coordinator

- **E1, how hair, skin and brow colours reach `model export`.** `--color` cannot carry them: it picks a montage colour set for the equipment's colour mask. The `.edt` gives an index per colour; `.edt_color_def` gives RGBA rows; which file and row an index selects, and which shader constant the game writes, is not located (no rendered caller of `cEditParam::mColorHair` in the 031 bundle beyond the save data). Proposed: an ELF evidence package (an IDA researcher: the code that reads `cEditParam::mColor*` and writes a material constant or texture), then B62 applies it as a variant like MATERIAL-TRANSLATE-1's; until then B62 reports each as `NotApplied` (ruling D2's form). This package only reads the indices.

## Never

Write into `D:/DDON_02030004` or `D:/ddon-data-s2`; push; bound the `.ned` count to 16 on read; apply a colour or a slider here.

## Done

- 585 and 610 byte for byte, and crossed.
- Step 1's histograms; step 4's warnings with counts; the named rows of step 5.
- `cargo xtask check` green, conformance in release green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
