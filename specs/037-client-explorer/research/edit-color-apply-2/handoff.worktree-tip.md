# plan-EDIT-COLOR-APPLY-2 handoff (037 B2031)

**Branch:** `edit-color-apply-2` in `D:/ddon-client-explorer-wt/nav-read-1`, tip 35e8eaa (five commits, all signed), which holds explorer main 7332310 (merged at d47a30a). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/nav-read-1`.

**State: cut short.** Steps 1, 2, 3 and 5 are done and committed. Step 4 (one variant per palette row) is not started. The gate's state is in the last section.

## Step 1, measured (the PC client, `D:/DDON_02030004/nativePC/rom`)

**Row or uid: uid, settled by data for the scars.** A texture field's value is a palette record's `mUID`, not its row.
- The scar palettes hold uid 0 and then 100 to 121 (`pl`, 23 rows) or 100 to 126 (`np` and `np_one`, 28 rows).
- 610 `.edt` files: every `mScar` is 0 or 100 to 126. Each value past 0 is past its palette's row count, and each is a uid of the palette of its unit type.
- Makeup: `pl` and `np` hold uids 0 to 14 and 16 to 26 (26 rows), `np_one` 0 to 26 (27 rows). The files' values are 0 to 18. Value 15 occurs only in unit type 3 files (5), whose palette `np_one` alone holds uid 15. Values 16 to 18 occur in unit type 2 files (11). So the makeup agrees with uid and does not prove it alone.
- Eyebrow: one palette, uid equals row for all 28, so both rules give the same record.
- With the uid rule and the set of the unit type, 610 of 610 files pick a record for all three fields.

**The palette set.** `mUnitType` counts: 0 → 32 files, 2 → 389, 3 → 189; none has 1. The export takes `pl` for a player or a pawn, `np` for an NPC, `np_one` for a one-off NPC, and records that as an inference. What the data rules out: `pl` for unit types 2 and 3 (scars 122 to 126), `np` for unit type 3 (makeup 15). It does not tell `np` from `np_one` for unit type 2.

**The seven palettes' rows resolved by `mPath` through the archive index** (rows, resolved): the conformance row asserts makeup `pl` 26/26, `np` 26/26, `np_one` 27/27; scar `pl` 23/23, `np` 28/28, `np_one` 28/28; eyebrow 28/28 (`crates/ddon-cli/tests/conformance/edit.rs`, `the_edit_textures_resolve_through_the_archive_index`). The NPC scar palettes hold 28 rows: uids 122 to 126 are 5 rows, not 4. Whether the assertion passed is in the last section.

The scratch measurement that found the values: `target/scratch/edit-color-apply-2/edt_values.py` in the agent worktree (not committed; the conformance row repeats it in Rust).

## What is in the code

- `crates/ddon-client/src/character_edit/textures.rs`: `edit_textures(&EditParam, &TexturePalettes) -> EditTextures { eyebrow, makeup, scar, uv_offset, parts_disp }`; each texture is `Ok(Picked { row, path })` or `Err(NoTexture)` (below 0, no record, no path). `PaletteSet::of(UnitType)` and the palettes' entry paths. Tests: `crates/ddon-client/tests/character_edit_textures.rs` (32).
- `crates/ddon-cli/src/model/edit_textures.rs` (new): the edit's textures applied to a material, the id-to-path lookup through the client's index, and the account (`EditMap`) the document's root `extras.edit` and the sidecar's `edit` hold: the three textures (field, value, row, id, path or why none), the UV offset, the `mPartsDisp` bits, and `inferred`.
- `model/edit_colors.rs`: the bake as a `Baking` struct; `FAlbedoMapBlendMaxAlpha` (the makeup's `FAlbedo`) baked by `edit_makeup`: `lerp(a.rgb² · fAlbedoColor, b.rgb² · C.rgb, b.a · C.w)`, alpha `max(a.a, b.a)`; refused where `CBDDMaterialParam.fDDMaterialFactor.x` is not 0 (the detail layer) or the blend map is read at another place than the albedo map (the same refusal as the skin's, item 6).
- `model/materials.rs`: the UV offset as the base colour texture's `KHR_texture_transform` (the `gltf` crate's feature of that name, added in `Cargo.toml`). `texCoord` is written as a number: the crate writes `null` for `None`, and Blender 5.3's importer fails on it.
- Tests: `crates/ddon-cli/tests/model_edit.rs` (22): the eyebrow texture and offset, the makeup with both textures, the fail-closed rows for the skin and the makeup, the makeup formula's table.

## Done counts

- **Leo** (`npc/n0005/.../n0005_00.edt`, `model export Human/.../pl000000_00.mod --client … --edit … --edit-part body`): id 6 (`OBJ_Alfa__`) takes `obj\pl\pl000000\model\pl000000_eyebrow_00_BM` (resource id 0x241f5deb052567dc, eyebrow row 0) at the offset (-0.004937, -0.06); `mPartsDisp` bits 0x1000. The body's `.mrl` already names that texture, so for Leo the visible change is the offset. His makeup and scar are both row 0, `mk120000_000_BM`, whose baked image has no texel with alpha above 0.47.
- **The canary with a makeup and a scar:** `npc/n0549/obj/np/np400000/edit/n0549_00.edt` (unit type 3, `mMakeup` 16, `mScar` 101, `mFlag` 5). `--edit-part makeup` on `character_edit_common/obj/mk/mk120000/model/mk120000.mod` exports with `mk120000_016_BM` and `mk120000_101_BM` baked into `makeup.mk120000_016_BM.makeup.png`, alpha mode BLEND, 6 resources resolved, 0 missing, 0 not applied; part bits 0x3000. The `gltf` crate's validation passes in the tests (`gltf::Gltf::from_slice`); the canary's own file was read by Python's JSON only.
- **Renders** (Blender 5.3 headless, EEVEE, `research/scripts/leo-preview-2/render_leo.py`): `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/edit-color-apply-2/before-{head,face,front}.png` (main's build: body, hair, beard) and `after-{head,face,front}.png` (this branch: body, hair, beard, makeup). In `after-face.png` the eyebrows sit lower, on the brow ridge. The after export came from the build before the `texCoord` fix; I set `"texCoord": null` to `0` in the scratch copy of `body.gltf` by hand, which is what the fixed build writes. Not re-exported with the fixed build.

## What stays not applied, inferred or open

- **Not applied (listed per material):** the eyes' `fAlbedoColor` under `FAlbedoMapAdd`; the skin's `fDetailNormalPower`; a texture the palette or the archives do not hold.
- **Inferred (in the sidecar's `edit.inferred`):** the palette set by unit type; the uid rule (the client's `findTexturePalette` was not read); that the base UV offset is added to the texture coordinate, and only the base colour texture takes it (the id 6 material's `FUVTransformPrimary` is `FUVTransformOffset`, its program was not read); that the makeup model is drawn for every `mMakeup`; that the makeup's program is not picked (not proven, B2066).
- **Not done:** step 4, `KHR_materials_variants` per palette row. The brief's flag name `--palettes variants` collides with the existing `--palettes <archive>`; it needs another name.
- **Open lead, not looked at:** Leo's chest hair staying dark (B2031 item 7).
- The `mPartsDisp` bits are recorded only; no primitive is hidden or shown by them.
- The body's own eyebrow PNG is still written when the edit replaces it (an unreferenced file).

## The gate

**The full `cargo xtask check` did not run: the time box ended first** (a release build of the CLI's tests takes about 15 minutes here, the conformance step about 42). What ran, and on which tree:

| Step | Tree | Result |
|---|---|---|
| `cargo xtask schemas` then `schemas --check` | 35e8eaa | 266 files, current, nothing to commit |
| `cargo xtask lint` (rustfmt, clippy `-D warnings`, ast-grep, the 800-line pin) | 35e8eaa | passed |
| `cargo xtask deny` | 35e8eaa | advisories, bans, licenses, sources ok |
| `cargo test -p ddon-client --test character_edit_textures --test character_edit_colors --test character_edit` (debug) | 35e8eaa | 32, 21 and 26 passed |
| `cargo test -p ddon-cli --test model_edit --test model_materials --test models --test model_skin --test model_import --test texture_lookup` (debug) | 35e8eaa | 22, 19, 38, 26, 23 and 13 passed |
| `cargo test --release -p ddon-cli --test conformance -- edit::` with `DDON_CLIENT_DIR` | d47a30a (two commits earlier: before the `texCoord` fix in `model/materials.rs` and a test-only change) | 3 passed in 45.9 s |

The conformance row's lines from that run:
- `rCharacterEditTexturePalette rows (resolved by mPath through the archive index): makeup pl, np, np_one [(26, 26), (26, 26), (27, 27)]; scar pl, np, np_one [(23, 23), (28, 28), (28, 28)]; eyebrow (28, 28)`
- `rCharacterEdit textures: 610 files; 610 pick a record for mEyebrowTexNo, mMakeup and mScar by mUID in their unit type's palettes; 129 with mScar past 0, 0 of them a row number of their scar palette`
- `n0005_00.edt: eyebrow, makeup and scar row 0; UV offset [-0.004937, -0.06]; mPartsDisp bits 0x1000`

**Not run:** `coverage`; the whole release conformance; the ratchet (`the_classes_with_files_and_no_reader_only_fall`) and the loose-file test (`every_loose_file_of_a_known_class_round_trips`). No reader or class changed, so neither should move, but that is not checked.

`git merge-tree --write-tree main HEAD` (main 7332310, HEAD 35e8eaa): clean, tree 82ad25de106b0768e0642456d8cb2859f5933496. CONFORMANCE-SPEED-2, SHADER-PICK-2a and STAGE-RESOLVE-1 had not merged into main when this was written, so the tip does not hold them; STAGE-RESOLVE-1 changes `model/lookup.rs`'s `client`, which `model/edit_textures.rs` reads through `lookup::Client` (`path_of`).

To run it again, in `D:/ddon-client-explorer-wt/nav-read-1` on `edit-color-apply-2`:
1. Merge `main` as it then stands, then `cargo xtask schemas`.
2. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/nav-read-1 DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask check` in the background.
3. Past 45 minutes: `cargo test --release --locked -p ddon-cli --test conformance -- edit:: the_classes_with_files_and_no_reader_only_fall every_loose_file_of_a_known_class_round_trips`.
4. `git merge-tree --write-tree main HEAD`.
