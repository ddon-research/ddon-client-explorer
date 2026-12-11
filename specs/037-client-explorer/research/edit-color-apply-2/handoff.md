# plan-EDIT-COLOR-APPLY-2 handoff (037 B2031)

**Branches (explorer repository, lane `D:/ddon-client-explorer-wt/nav-read-1`, `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/nav-read-1`):**
- `edit-color-apply-2`, tip **acd796f**: the tree the whole `cargo xtask check` passed on. It holds every step but the variants.
- `edit-color-apply-2-variants`, tip **c73d28d**: acd796f and one commit, the variants (finish step 3). It is a branch of its own because the whole check did not run on it; what ran is in the last section. Merging it instead of `edit-color-apply-2` takes both.

**State (second agent, 2026-12-03 21:22Z): done but for the whole gate on the variants commit.** The finish list: 1 (samples) done, 2 (the unreferenced image) done, 3 (variants) done on its own branch with a part of the gate, 4 (the chest lead) done, 5 (the gate) passed on acd796f, which holds main 7d65663 and not the two packages that merged into main while it ran.

Commits after 35e8eaa, all signed:
- 7588d20 `model export: an image neither the document nor the sidecar names is not written` (finish step 2);
- acd796f `Merge branch 'main' into edit-color-apply-2` (main 7d65663, which holds CONFORMANCE-SPEED-2; SHADER-PICK-2a and STAGE-RESOLVE-1 were not in main at 19:39Z). `cargo xtask schemas` after it: 266 files, nothing changed;
- c73d28d `model export: --palette-variants writes each edit palette row as a variant of the materials that take it` (finish step 3, on `edit-color-apply-2-variants` only).

## Step 1, measured (the PC client, `D:/DDON_02030004/nativePC/rom`)

**Row or uid: uid, settled by data for the scars.** A texture field's value is a palette record's `mUID`, not its row.
- The scar palettes hold uid 0 and then 100 to 121 (`pl`, 23 rows) or 100 to 126 (`np` and `np_one`, 28 rows).
- 610 `.edt` files: every `mScar` is 0 or 100 to 126. Each value past 0 is past its palette's row count, and each is a uid of the palette of its unit type.
- Makeup: `pl` and `np` hold uids 0 to 14 and 16 to 26 (26 rows), `np_one` 0 to 26 (27 rows). The files' values are 0 to 18. Value 15 occurs only in unit type 3 files (5), whose palette `np_one` alone holds uid 15. Values 16 to 18 occur in unit type 2 files (11). So the makeup agrees with uid and does not prove it alone.
- Eyebrow: one palette, uid equals row for all 28, so both rules give the same record.
- With the uid rule and the set of the unit type, 610 of 610 files pick a record for all three fields.

**The palette set.** `mUnitType` counts: 0 → 32 files, 2 → 389, 3 → 189; none has 1. The export takes `pl` for a player or a pawn, `np` for an NPC, `np_one` for a one-off NPC, and records that as an inference. What the data rules out: `pl` for unit types 2 and 3 (scars 122 to 126), `np` for unit type 3 (makeup 15). It does not tell `np` from `np_one` for unit type 2.

**The seven palettes' rows resolved by `mPath` through the archive index** (rows, resolved): the conformance row asserts makeup `pl` 26/26, `np` 26/26, `np_one` 27/27; scar `pl` 23/23, `np` 28/28, `np_one` 28/28; eyebrow 28/28 (`crates/ddon-cli/tests/conformance/edit.rs`, `the_edit_textures_resolve_through_the_archive_index`). The NPC scar palettes hold 28 rows: uids 122 to 126 are 5 rows, not 4.

## What is in the code

- `crates/ddon-client/src/character_edit/textures.rs`: `edit_textures(&EditParam, &TexturePalettes) -> EditTextures { eyebrow, makeup, scar, uv_offset, parts_disp }`; each texture is `Ok(Picked { row, path })` or `Err(NoTexture)` (below 0, no record, no path). `PaletteSet::of(UnitType)` and the palettes' entry paths. Tests: `crates/ddon-client/tests/character_edit_textures.rs` (32).
- `crates/ddon-cli/src/model/edit_textures.rs` (new): the edit's textures applied to a material, the id-to-path lookup through the client's index, and the account (`EditMap`) the document's root `extras.edit` and the sidecar's `edit` hold: the three textures (field, value, row, id, path or why none), the UV offset, the `mPartsDisp` bits, and `inferred`.
- `model/edit_colors.rs`: the bake as a `Baking` struct; `FAlbedoMapBlendMaxAlpha` (the makeup's `FAlbedo`) baked by `edit_makeup`: `lerp(a.rgb² · fAlbedoColor, b.rgb² · C.rgb, b.a · C.w)`, alpha `max(a.a, b.a)`; refused where `CBDDMaterialParam.fDDMaterialFactor.x` is not 0 (the detail layer) or the blend map is read at another place than the albedo map (the same refusal as the skin's, item 6).
- `model/materials.rs`: the UV offset as the base colour texture's `KHR_texture_transform` (the `gltf` crate's feature of that name, added in `Cargo.toml`). `texCoord` is written as a number: the crate writes `null` for `None`, and Blender 5.3's importer fails on it.
- **Finish step 2 (7588d20):** `model/export.rs` `named_files` and `model/textures.rs` `Images::into_files(&named)`: the export writes only the image files the document's images or the sidecar's materials name. A texture the edit replaces in a material (the body's own eyebrow texture, the makeup model's own makeup and blend textures) is no longer written. The row: both edit tables in `crates/ddon-cli/tests/model_edit.rs` now assert, for every case, which of the material's own and the edit's textures are written (`is_written`): the own one only where no edit texture replaces it. Before the fix the canary's body export wrote `body.pl000000_eyebrow_00_BM.png` beside `body.pl000000_eyebrow_10_BM.png` (n0549, eyebrow 10); Leo's eyebrow is row 0, the body's own, so his file list does not change.
- Tests: `crates/ddon-cli/tests/model_edit.rs` (22 rows): the eyebrow texture and offset, the makeup with both textures, the fail-closed rows for the skin and the makeup, the makeup formula's table.

## Samples (finish step 1): Blender 5.3 headless, EEVEE, no file edited

Exports with the build of 35e8eaa (release, built 19:23Z), which writes `"texCoord": 0` in the eyebrow's `KHR_texture_transform` itself; every `import_scene.gltf` succeeded on the files as written (`research/scripts/leo-preview-2/render_leo.py`; the logs are in the agent worktree's `target/scratch/edit-color-apply-2/render-*.log`). The "before" build is the release CLI of `conformance-speed-2` at 4d5ac54, whose difference to main 7332310 is `verify.rs` and conformance tests only.

`C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/edit-color-apply-2/` (Leo, `npc/n0005/obj/np/np400000/edit/n0005_00.edt`; body `Human/obj/pl/pl000000/model/pl000000_00.mod`, hair `hr101003`, beard `bd110000`, and in "after" the makeup model):
- `before-face.png`: the eyebrows sit high, on the forehead well above the brow ridge, clear of the eyes.
- `after-face.png`: the eyebrows sit on the brow ridge, directly over the eyes (offset (-0.004937, -0.06)). No makeup or scar is visible: his makeup and scar are both row 0, `mk120000_000_BM`, whose baked image has no texel with alpha above 0.47. Nothing else differs from `before-face.png`.
- `before-head.png`, `after-head.png`: head and shoulders; the same eyebrow move, smaller. Hair and stubble blonde in both. A dark, hair-like patch on the chest in both (the lead below).
- `before-front.png`, `after-front.png`: the whole body in T-pose; at this size the two look the same. The chest patch in both.
- `lead-chest-with-parts-13-14.png`, `lead-chest-without-parts-13-14.png`: the chest lead below. The second came from a diagnostic copy of `body.gltf` with two nodes taken out of the scene (not an export).

`C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0549/edit-color-apply-2/` (the canary `npc/n0549/obj/np/np400000/edit/n0549_00.edt`: unit type 3, `mMakeup` 16, `mScar` 101, `mEyebrowTexNo` 10, `mFlag` 5, part bits 0x3000; the same body model, no hair exported):
- `body-only-face.png`, `body-only-head.png`: the body with the edit, no makeup model.
- `with-makeup-face.png`, `with-makeup-head.png`: the body and `--edit-part makeup` (`mk120000` with `mk120000_016_BM` and `mk120000_101_BM` baked into `makeup.mk120000_016_BM.makeup.png`, BLEND). **The scar is visible**: a dark diagonal cut on the cheek at the viewer's left, from below the eye's outer corner down toward the jaw. **The makeup is visible but faint**: two short dark lines between the eyebrows (frown lines); compare the two face PNGs.
- `makeup-layer-face.png`, `makeup-layer-head.png`: the makeup model alone on the grey background: the cheek cut and the two lines between the brows, nothing else.

## The chest lead (B2031 item 7; nothing built)

The dark patch on Leo's chest is not chest hair in the body albedo, and no tint is missing. It is a mesh of its own:
- **Material:** `OBJ_Crack__pL` (the model's material 17, primitive 27, `parts_no` 13; positions x -6.9 to 14.6, y 120.5 to 148.6, z 5.9 to 13.1, the front of the chest), `MATERIAL_INFO.id` 7, texture `pl000000_crack_BM`. A second one, `OBJ_Crack__pawn` (material 16, primitive 26, `parts_no` 14), sits at the left hand (x -87.5 to -70.4, y 145.5 to 150.2).
- **Technique:** `FAlbedo` is `FAlbedoMap`, `FTransparency` is `FTransparencyAlpha`, `FUVTransformPrimary` is `FUVTransformOffset`; drawn in `PASS_OVERLAP` with `BSBlendAlpha` and `DSZTest` (no depth write), `alphatest_ref` 0. The export bakes it as it does the hair: `a.rgb² · fAlbedoColor`, with `fAlbedoColor` (1.09558, 1.047619, 0.986682) from `mColorSkin` (skin row 1), into `body.pl000000_crack_BM.albedo.png`.
- **The input the export does not apply:** `mPartsDisp`. Part 13 is the Arisen's scar (bit 0x2000, on with `mFlag & 4`) and part 14 the Pawn's (bit 0x4000, `mFlag & 8`). Leo's bits are 0x1000, so the game shows neither; the export records the bits in `extras.edit.parts_disp` and still gives both primitives a node.
- **Checked:** with nodes 149 and 150 (primitives 26 and 27) taken out of a copy of the scene, the chest renders as plain skin (`lead-chest-without-parts-13-14.png` against `lead-chest-with-parts-13-14.png`).
- **What a follow-up needs:** with an edit, a body primitive whose `parts_no` is 12, 13 or 14 is hidden when its bit of `mPartsDisp` is off (the export already has a hidden state for a primitive, `PrimitiveMap.hidden`). Not read: what the other bits of `mPartsDisp` are for a body no edit names, and whether part 12 (the eyebrow, material `OBJ_Alfa__`) is ever off. The canary n0549 has bits 0x3000, so its chest scar is right to show.

## Variants (finish step 3): in, on `edit-color-apply-2-variants` (c73d28d)

`model export --edit <edt> --palette-variants` (off by default; the flag needs `--edit`):
- A material whose bake reads a colour of an edit palette gets one material per row of that palette: the document's own with the base colour texture baked from the row (its `KHR_texture_transform` kept), named `<material> <palette> <row>`. The row whose constants are the material's own is the document's own material. Every colour field that indexes the palette moves to the row together (`EditColors::with_row`: skin; hair, beard and eyebrow; both eyes and makeup).
- Each palette with such a material is a run of `KHR_materials_variants` variants named `<palette> <row>`, after the montage's `color <N>` sets; each primitive of such a material maps each variant of the run to the row's material. A material that takes no baked colour of a palette (an id that takes none; the eyes, whose `FAlbedoMapAdd` no bake reads) has no mapping, so it keeps its own material.
- The sidecar's and the root `extras`' `edit.variants`: per palette `{ palette, first, rows, materials }`; absent when off.
- Code: `crates/ddon-cli/src/model/edit_variants.rs` (new); `model/colors.rs` `add_variants` and `map_primitives`, which the montage's sets now share with the palette rows; `model/materials.rs` `Built`; `ddon-client` `character_edit/colors.rs` `Palette::ALL`, `EditPalettes::rows`, `EditColors::with_row`.
- Rows: `crates/ddon-cli/tests/model_edit.rs` `each_palette_row_is_a_variant_of_the_materials_that_take_it` (5: off, with no extension in the file; the eyebrow with the hair's 3 rows; the makeup with the skin's 2 and the makeup's 4; an id that takes none; an eye whose bake reads none), each through `gltf::Gltf::from_slice`, with the root names, the account, the primitive's mappings, the materials' count and names, a row's baked texel and its UV offset. `crates/ddon-client/tests/character_edit_colors.rs` `a_palette_s_row_moves_the_fields_that_index_it` (3).
- Measured on the client (debug build of c73d28d): the palettes hold skin 95 rows, hair 130, makeup 90. Leo's hair (`hr101003`, `--edit-part hair`): 130 variants, 2 of the 4 materials take them, 262 materials, 137 files, 30 MB, his own row `hair 2`; Blender 5.3 imports the file (`import_scene.gltf`, 6 s) and renders it. The canary's makeup model: 185 variants (`skin 0` to `skin 94`, then `makeup 0` to `makeup 89`), 184 materials, 192 files, 12 MB, its own rows `skin 32` and `makeup 0`.
- **Not measured:** the body with the flag (ten skin materials over two albedo maps, 95 rows each, and the eyebrow's 130): its size and time. Not looked at in Blender: a variant other than the default switched on.

## What stays not applied, inferred or open

- **Not applied (listed per material):** the eyes' `fAlbedoColor` under `FAlbedoMapAdd`; the skin's `fDetailNormalPower`; a texture the palette or the archives do not hold.
- **Inferred (in the sidecar's `edit.inferred`):** the palette set by unit type; the uid rule (the client's `findTexturePalette` was not read); that the base UV offset is added to the texture coordinate, and only the base colour texture takes it (the id 6 material's `FUVTransformPrimary` is `FUVTransformOffset`, its program was not read); that the makeup model is drawn for every `mMakeup`; that the makeup's program is not picked (not proven, B2066).
- The `mPartsDisp` bits are recorded only; no primitive is hidden or shown by them (the chest lead above).

## The gate

**`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask check` passed on acd796f** (exit 0; 19:39:13Z to 20:52:32Z, under `tree_timeout.sh 75m`; the checkout was not touched while it ran). acd796f holds main 7d65663.

| Step | Tree | Result |
|---|---|---|
| `schemas --check` | acd796f | 266 files current (0.5 s) |
| `lint` | acd796f | passed (38.5 s) |
| `deny` | acd796f | passed (5.6 s) |
| `coverage` | acd796f | workspace 87.1%; ddon-cli 82.7%, ddon-client 90.4%, ddon-client-derive 83.3%, ddon-client-fs 90.7% (265 s) |
| `conformance` (release, the client folder) | acd796f | 140 passed, 0 failed in the CLI's suite (2913 s), the archives' suite 1 passed; the step took 4080 s |

The conformance rows of this package, from that run:
- `rCharacterEditTexturePalette rows (resolved by mPath through the archive index): makeup pl, np, np_one [(26, 26), (26, 26), (27, 27)]; scar pl, np, np_one [(23, 23), (28, 28), (28, 28)]; eyebrow (28, 28)`
- `rCharacterEdit textures: 610 files; 610 pick a record for mEyebrowTexNo, mMakeup and mScar by mUID in their unit type's palettes; 129 with mScar past 0, 0 of them a row number of their scar palette`
- `n0005_00.edt: eyebrow, makeup and scar row 0; UV offset [-0.004937, -0.06]; mPartsDisp bits 0x1000`
- `edit::` 3 passed, `the_classes_with_files_and_no_reader_only_fall` ok, `every_loose_file_of_a_known_class_round_trips` ok.

**On the variants commit c73d28d the whole check did not run** (it takes 73 minutes, and the time box ended). What ran on it:

| Step | Tree | Result |
|---|---|---|
| `cargo xtask lint` (rustfmt, clippy `-D warnings`, ast-grep, the 800-line pin) | c73d28d's tree, before the commit | passed |
| `cargo xtask schemas --check` | c73d28d | 266 files current |
| `cargo test -p ddon-client --test character_edit_colors` (debug) | c73d28d's tree | 24 passed |
| `cargo test -p ddon-cli --test model_edit --test model_materials --test models --test model_skin --test model_import --test texture_lookup` (debug) | c73d28d's tree | 27, 19, 38, 26, 23 and 13 passed |
| `cargo test --release -p ddon-cli --test conformance -- edit:: the_classes_with_files_and_no_reader_only_fall every_loose_file_of_a_known_class_round_trips` with the client folder | c73d28d | **not finished: stopped by its 21-minute bound (exit 124), so it has no result.** The release build took 17 m 37 s; of the 5 tests, 3 reported ok before the stop (`edit::the_npc_equipment_files_read_with_their_counts`, `edit::the_character_edit_files_read_with_their_values`, `the_classes_with_files_and_no_reader_only_fall`) and 2 were still running (`edit::the_edit_textures_resolve_through_the_archive_index`, `every_loose_file_of_a_known_class_round_trips`). Not rerun |

Not run to an end on c73d28d: the release conformance rows above; not run at all: `deny` (no manifest or lockfile changed against acd796f), `coverage`, the whole conformance.

**Against main as it stood at 20:55Z (130723b, which holds SHADER-PICK-2a and STAGE-RESOLVE-1; neither tip holds them):**
- `git merge-tree --write-tree main edit-color-apply-2`: clean, tree ca7d58df3c40d7b5a65f78d9975466229d4ef5da.
- `git merge-tree --write-tree main edit-color-apply-2-variants`: clean, tree af41522967ad60a9871004a90bab0d64429aac44. That merged tree was built once on a detached head (a trial merge, kept on no branch): it compiles, and the six CLI model suites above pass on it (27, 19, 38, 26, 23, 13), so STAGE-RESOLVE-1's change of `model/lookup.rs` does not break `edit_textures::path_of`. No gate ran on a tree that holds main 130723b.

**Finish step 2 on the client's data** (the release build of acd796f against the build of 35e8eaa, the canary's `--edit-part body` and `--edit-part makeup`): the body export writes 37 files instead of 38 (`body.pl000000_eyebrow_00_BM.png` is gone; `body.pl000000_eyebrow_10_BM.png` and its `.albedo.png` stay), the makeup export 9 instead of 10 (`makeup.mk120000_000_BM.png` is gone).

## Left for the coordinator

- Choose the tip: `edit-color-apply-2` (acd796f, the whole check) or `edit-color-apply-2-variants` (c73d28d, a part of it). Either needs main merged again; the whole check did not run on a tree with main 130723b.
- Build output this package leaves, for the sweep (nothing was deleted by hand): `C:/ddon-dwarf-reconstructor-rust/target/explorer/nav-read-1-variants` (the debug target of the variants worktree). The variants worktree itself (under the agent worktree's `target/scratch/edit-color-apply-2/variants-wt`) was removed with `git worktree remove`; the branch stays.
- The scratch scripts and logs are in the agent worktree `agent-a8712dd08da455405`, `target/scratch/edit-color-apply-2/` (`gate.log`, `conf-variants.log`, `render-*.log`, `export_npc.sh`, `render_all.sh`); none is committed.
