Slots: none.

# Brief: plan-EDIT-COLOR-APPLY-1: `model export` applies a character's edit colours by the game's rule (037 B1931)

Role: implementer, plan-EDIT-COLOR-APPLY-1. Backlog B1931 (037). Size M. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: Leo (n0005) must look right; this is the first of Leo's ready items (revalidation 036-7c). The rule is EDIT-COLOR-EVIDENCE-1 §1-§5 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/edit-color-evidence-1/report.md`; read §2 and §5 whole) and SKIN-BLEND-EVIDENCE-1 §2-§3 (`research/skin-blend-evidence-1/report.md`). In short: `cpCharacterEdit::calcMaterial` takes each of the 7 colour fields as a row index into one of three palettes (skin, hair, makeup; `rTbl2<cCharacterEditColorDef>::getData`: no row when the index is negative or past the count, and then nothing is written; `mUse` is not read), and writes the row's `mColor` into named constants of each material whose `MATERIAL_INFO.id` matches, by the model's part (body, hair, beard, makeup).

What explorer main 827796e has:

- EDIT-DATA-1 (0b5c500): `crates/ddon-client/src/character_edit.rs`: `CharacterEdit::param()` → `EditParam`; `colors()` → `EditColors { skin, hair, beard, eyebrow, r_eye, l_eye, makeup, parts: EditParts { hair, beard, makeup, scar, eyebrow_tex }, presets }` (all `i32` as the file holds them); `values()`/`EditValues::get(name)` for the 63 `cEditValue`s (`mWrinkle`, `mWrinkleAlbedoBlendRate`, `mMuscle`, `mMuscleAlbedoBlendRate` among them).
- The palettes: `tbl2/classes.rs:1272-1320`, `CharacterEditColorDef::V34(Tbl2Body<(), CCharacterEditColorDef>)`, `records[i].color_x..color_w` (`mColor`). The files: `rom/character_edit_common.arc` → `obj/pl/pl000000/edit/palette/common/color_{skin,hair,makeup}.edt_color_def` (also loose under `rom/character_edit_common/`, the same bytes). Skin 95 rows, hair 130, makeup 90.
- The material id: `crates/ddon-client/src/material.rs:341-345`, `pub id: u16` (bits 13-28), `#[field(skip)]`/`#[bw(ignore)]`: already public in Rust, only absent from the field table; nothing in `model/` reads it.
- `model export` (`crates/ddon-cli/src/model.rs:76-115`): one `.mod` with `--mrl`, `--effect`, `--montage`, `--color`, `--model-parts`. The named constants are `NamedMaterial::constants` (`"<buffer>.<member>"` → `Vec<f32>`, `material/named.rs`). The only albedo bake is `model/colors.rs` (`FAlbedo == FAlbedoMapAddColorMask`: `albedo = a.rgb² · fAlbedoColor`, then the mask, `sqrt` out). `model/materials.rs:94` sets `tAlbedoMap` as the base colour raw; `not_applied` (l. 198-210) flags only `FUVViewNormal`.
- Leo's body `pl000000_00.mrl` (SKIN-BLEND-EVIDENCE-1's dump, `skin-blend-evidence-1/scripts/out/material_dump.pl000000_00.out.txt`, with EDIT-COLOR-EVIDENCE-1's `mrl_ids.txt`): materials 0-9 ids 4/3 `FEditSimpleAlbedoMapAlphaMap`; 10-11 ids 1/2 (eyes) `FAlbedoMapAdd`; 12-18 `FAlbedoMap` (ids 0, 0, 6, 0, 7, 7, 0). Hair `hr101003` (2 materials) and beard `bd110000` (1) are id 5; their `FAlbedo` was not dumped. Leo's rows: skin[1], hair[2], beard hair[12], eyebrow hair[23], eyes makeup[19], makeup makeup[0].

## Where you work

The explorer's model lane (by reuse, or a worktree the coordinator names); a new branch `edit-color-apply-1` from main **after MATERIAL-BLEND-1 lands** (both change `model/materials.rs` for Leo; see Files). The explorer's `AGENTS.md` is binding. Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Measure first** (receipt, not comments): with `shader hlsl` over `root.spkg`, as SKIN-BLEND-EVIDENCE-1 §1 did for the skin, the albedo formula of each `FAlbedo` the targets choose: `FAlbedoMap` (eyebrow id 6, crack id 7), `FAlbedoMapAdd` (eyes ids 1/2), and the hair and beard materials' (id 5; dump `hr101003.mrl` and `bd110000.mrl` first). A formula is baked only where the decompile shows it (`a.rgb² · fAlbedoColor` expected for `FAlbedoMap`); any other is applied as constants only and listed in `not_applied` with its values.
2. **The rule, in the domain** (`crates/ddon-client`, a new `character_edit/colors.rs` beside `montage/color.rs`, reusing its `ConstantMember`): `EditPalettes { skin, hair, makeup }` from the three files; `EditPart { Body, Hair, Beard, Makeup }`; `fn edit_constants(colors, values, palettes, part, material_id) -> Vec<(ConstantMember, Vec<f32>)>` with §2's table: body id 3/4 `$Globals.fAlbedoBlendColor` ← skin xyzw and `CBBurnCommon.fBAlbedoBlendRate` ← `0.5·(1 − (x+y+z)/3)`, and `fBAlbedoBlendRate2` ← `lerp(mWrinkleAlbedoBlendRate.mMin, .mMax, mWrinkle.mValue)` on id 3, the `mMuscle…` pair on id 4; body id 7 `fAlbedoColor` ← skin xyz; body ids 5/6 ← eyebrow (hair palette); id 1 ← r_eye, id 2 ← l_eye (makeup palette); hair id 5 ← hair; beard id 5 ← beard (hair palette); makeup id 10 `fAlbedoColor` ← makeup and `fAlbedoBlendColor` ← skin xyzw. No row → nothing.
3. **The export** (`model export … --edit <.edt> --edit-part body|hair|beard|makeup [--palettes <arc>]`; the palettes default to the client folder's `rom/character_edit_common.arc`, read through the archive reader `pack::entry_named` uses): the constants replaced in each `NamedMaterial` before any bake, as a montage set replaces `ConstantMember`s; then the bakes, in a new `model/edit_colors.rs` beside `colors.rs` (one call from `colors.rs`/`materials.rs`, no copy of `color_mask`'s texel loop): `FAlbedoMap` (if step 1 proves it) `sqrt(a.rgb² · fAlbedoColor)`; skin `FEditSimpleAlbedoMapAlphaMap` per SKIN-BLEND-EVIDENCE-1 §3 (`tAlbedoBlendMap` read at the same place, keeps the albedo's alpha). The skin's blend map is baked even without `--edit` (at rest, C = 1, r = r2 = 0), which closes today's silent drop; a blend map that does not load goes to `not_applied`. The edit row and part go into the material's `extras`.
4. **Rows** (rstest tables): the domain rule per id and part, an index of −1, 0, the last row and one past (nothing applied); each palette's `Unknown` version (refused); the skin bake's texel formula at a white opaque mask, a grey mask and alpha 0 (`crates/ddon-client/tests/character_edit_colors.rs`, `crates/ddon-cli/tests/model_materials.rs`); the CLI's refusal of `--edit-part` without `--edit`.
5. **Canary:** Leo n0005 with his `n0005_00.edt`: body hair[23] on materials 12-18's id 6, makeup[19] on 10/11, skin[1] on 0-9 (mean output ratio about (1.055, 1.033, 1.003) on body and face against rest, SKIN-BLEND-EVIDENCE-1 §4, with r2 now from his edit values), hair[2] on `hr101003`, hair[12] on `bd110000`. Import the re-exports in Blender headless (`C:/Tools/blender-5.3/blender.exe -b`, EEVEE, `DDON_ENGINE=BLENDER_EEVEE`) and compare with `target/explorer-samples/npc-n0005/` before handing back.

Out of scope, split as EDIT-COLOR-APPLY-2 (the handoff files it): the makeup model (id 10: which `mk` model `mMakeup` picks, the makeup and scar textures, the `FAlbedoMapBlendMaxAlpha` overlay, its program not proven); the eyebrow texture on id 6 (`pl000000_eyebrow_NN_BM_dds.arc`, `mEyebrowTexNo`, the UV offset `-mEyebrowUVOffsetX, mEyebrowUVOffsetY`); `mPartsDisp` bits; one variant per palette row. Each is listed in `not_applied` here.

## Files

New `crates/ddon-client/src/character_edit/colors.rs` (and `character_edit.rs`'s `mod` line); new `crates/ddon-cli/src/model/edit_colors.rs`; `crates/ddon-cli/src/model.rs` (the arguments, the palettes' load); `model/materials.rs` (`not_applied` and one call); `model/colors.rs` (the constants replaced before its bake); tests as above. Overlap: **MATERIAL-BLEND-1** (running) edits `model/materials.rs` (l. 137-193, the blend export) and `shader*`: start from main after it lands, or keep this package's `materials.rs` change to `not_applied` and one call. **TEXTURE-RESOLVE-1** edits `crates/ddon-cli/src/model.rs`, `model/{textures,sidecar}.rs` and the archive index: the palettes' load reads the archive through the existing reader; if TEXTURE-RESOLVE-1 has landed, use its index instead and keep `model.rs`'s change to the arguments. TABLES-REST-1 regenerates `tbl2/classes.rs`: read only here.

## Gates

The explorer's `cargo xtask check` with the client folder set; release conformance (the model and material families unchanged except the skin's baked base colour, which the handoff lists).

## Done

Leo's body, hair and beard exported with his edit colours (ids 1-7 and hair and beard id 5) and the skin baked; the step 1 formulas in the receipt; the rows; the Blender check; EDIT-COLOR-APPLY-2 filed; a handoff with the tip.
