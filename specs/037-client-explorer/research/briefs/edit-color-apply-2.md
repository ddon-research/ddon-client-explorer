Slots: none.

# Brief: plan-EDIT-COLOR-APPLY-2: a character edit's makeup and scar layer, eyebrow texture and part bits in the model export (037 B2031)

Role: implementer, plan-EDIT-COLOR-APPLY-2. Backlog B2031 (037). Size M. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: Leo (n0005) complete is 037's first focus. EDIT-COLOR-APPLY-1 (explorer main e7cfacc) applies the edit colours and lists the rest `not_applied` (`crates/ddon-cli/src/model/edit_colors.rs:189-212`): the eyebrow texture at its UV offset, the `mPartsDisp` bits, the makeup and scar textures. Start after RESOLVE-1 (B107) merges: its resolver finds an archive entry by resource id, which this package uses.

Measured on explorer main 408745f and the PC client (PREP14-037-READY, `research/prep14-037-ready/scripts/tex_palettes.py`, `.out.txt`):

- **One makeup model.** `character_edit_common/obj/mk/` holds only `mk120000` (`.mod`, `.mrl`, `mk120000_000_BM.tex`). The makeup model is `mk120000` for every edit. Which value of `mMakeup` draws no makeup model at all is not read; record that as an inference in the sidecar.
- **Makeup and scar textures through texture palettes.** `rCharacterEditTexturePalette` (`.edt_tex_pal`, read by `tbl2/classes.rs:1687-1707`, records `mIconNo, mReleaseVersion, mFlag, mUID, mPath u64, mRandom`):
  - `pl/pl_makeup` 26 rows, `np/npc_makeup` 26, `np_one/npc_one_makeup` 27: `mPath` is an rTexture resource id (`0x241f5deb << 32 | jamcrc(path)`) of `mk120000_0NN_BM`; every row's id is the header id of a single-entry `ARCS` archive `character_edit_facial/rom/edit/mk120000_0NN_BM_dds.arc` (26/26, 26/26, 27/27). In `pl` and `np`, uid 15 is absent, so `mUID` equals the row index for rows 0-14 only (15 of 26); in `np_one` 27 of 27.
  - `pl/pl_scar` 23 rows, `np/npc_scar` 28, `np_one/npc_one_scar` 28: row 0 is `mk120000_000`, then uids 100-125 → `mk120000_1NN_BM`; 4 rows of each NPC palette (uids 122-125) are in no `ARCS` header (look for them through the index).
  - `common/eyebrow` 28 rows, uid = row = NN of `pl000000_eyebrow_NN_BM_dds.arc` (28 of 28).
- **The game's side** (EDIT-COLOR-EVIDENCE-1, `research/edit-color-evidence-1/report.md` l.64-74, 98, 128-133): id 6 takes `tAlbedoMap` ← the eyebrow texture and `setBaseUVOffset(-mEyebrowUVOffsetX, mEyebrowUVOffsetY)`; the makeup model's id 10 takes `tAlbedoMap` ← `mpMakeupTex` and `tAlbedoBlendMap` ← `mpScarTex`; `mPartsDisp` bit 0x1000 is on with an eyebrow texture, 0x2000 and 0x4000 follow `cEditParam::mFlag & 4` and `& 8`; `requestArcLoad` (0x466f50) checks `mEyebrowTexNo` against the eyebrow palette (`findTexturePalette`, its match by row or by `mUID` not read) and `setupEyebrow` (0x467b80) loads `pl000000_eyebrow_%02d_BM_dds`. The recompiled sources (`D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog/cpCharacterEdit.h:571-573`) declare `mpEyebrowTex`, `mpMakeupTex`, `mpScarTex` but hold no body that sets them.
- **Leo:** `mMakeup` 0, `mScar` 0, `mEyebrowTexNo` 0 (`research/npc-n0005-export.md`; EDIT-COLOR-EVIDENCE-1 l.98): the eyebrow texture `pl000000_eyebrow_00_BM`; makeup row 0 and scar row 0 are both `mk120000_000_BM`.
- **The program** that draws id 10: one of 1835, 2007, 1879 (PREP12 §3); B55 SHADER-PICK-1 names it. Until it lands, bake with the albedo formula PREP12 §3 gives (`lerp(a²·fAlbedoColor, b²·C.rgb, b.a·C.w)`, α = max(a.a, b.a)) and mark the program `inferred` in the sidecar; after it, cite the picked program.

## Where you work

The core lane (`D:/ddon-client-explorer-wt/core-1` by reuse after RESOLVE-1 merges), a new branch `edit-color-apply-2` from main. `CARGO_TARGET_DIR` and scratch as the coordinator names. The explorer's `AGENTS.md` is binding. Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Measure first** (conformance print, receipt): the seven texture palettes' rows resolved through RESOLVE-1's index by `mPath` (expected: 26, 26, 27, 23, 24 + 4, 24 + 4, 28 resolved); the row-or-uid question settled by data where it can be (an `.edt` whose `mMakeup` or `mScar` is a uid with no equal row, or a value past the row count, over the 610 `.edt` files); the result named in the handoff, never guessed.
2. **The library rule** (`crates/ddon-client/src/character_edit/textures.rs`, new, beside `colors.rs`): `EditTextures { eyebrow, makeup, scar, uv_offset, parts_disp }` from an `EditParam` and the three palettes, each a resource id or `None` with its reason; which of `pl`, `np` and `np_one` applies is not read (EDIT-COLOR-APPLY-1's colour palettes are the one `common` set): Leo (`mUnitType` 3) has his hair 1003 in `np_one/npc_one_hair.edt_mod_pal` (`research/npc-n0005-export.md`), so `np_one` is the lead for him; record the choice as an inference in the sidecar, and name it in step 1's receipt with the `.edt` files' `mUnitType` counts.
3. **The export** (`crates/ddon-cli/src/model/edit_colors.rs`): id 6's `tAlbedoMap` replaced by the eyebrow texture, the UV offset in `KHR_texture_transform`; `--edit-part makeup` exports `mk120000` with `tAlbedoMap` and `tAlbedoBlendMap` from the palettes and the baked albedo (alpha = max of the two), BLEND as MATERIAL-BLEND-1 draws it; `mPartsDisp` bits in extras; each remaining item in `not_applied` with its reason (the eyes' `FAlbedoMapAdd`, the chest-hair tint lead).
4. **One variant per palette row** (B2031 item 4): `--palettes variants` writes each colour row as a `KHR_materials_variants` variant on the materials that take it, off by default.
5. **The skin bake's fail-closed case** (item 6): `FUVAlbedoBlendMap != FUVAlbedoMap` leaves the skin unbaked with its reason, with a planted test row.

## Tests (rstest tables through public entries)

`crates/ddon-client/tests/character_edit.rs`: eyebrow 0, last row, past the end (None, reason); makeup and scar row 0, a uid with no equal row, a negative value; `mFlag` bits 4 and 8 each and both. `crates/ddon-cli/tests/model_edit.rs` (or the existing edit test file): the eyebrow texture and offset written; the makeup model exported with both textures; the fail-closed skin row; variants on and off.

## Files

New `crates/ddon-client/src/character_edit/textures.rs` (and the module line in `character_edit.rs`); `crates/ddon-cli/src/model/edit_colors.rs`, `model/materials.rs` (the makeup bake), tests above, a `conformance/edit.rs` row. **Overlap:** RESOLVE-1 (B107, running) rewrites `crates/ddon-cli/src/model.rs`, `model/lookup.rs`, `model/sidecar.rs` and touches `model/edit_colors.rs` (9 lines): start after it merges. EVENT-LIST-1 (B2009): none. SHADER-PICK-1 (B55): no shared file; its answer replaces the `inferred` program mark.

## Never

No texture chosen by file name when a palette row gives its resource id; no row-or-uid rule assumed without step 1's data; no program named before B55 proves it (mark it inferred); no Python in a gate.

## Done

Leo exports with `pl000000_eyebrow_00_BM` on id 6 at his UV offset and the part bits in extras; `--edit-part makeup` exports `mk120000` for an `.edt` with a non-zero `mMakeup` and `mScar` (name the canary in the handoff), passing the `gltf` crate's validation; the seven palettes' resolved counts; `cargo xtask check` with `DDON_CLIENT_DIR` set green; the handoff with the tip, the row-or-uid finding and what stays `not_applied`.


## Coordinator, 2026-12-03 (start), read first; it replaces the brief where they differ

- **RESOLVE-1 is merged** (explorer main 638d295; main is now 7050c64 or later), so `model export --client` resolves the material, montage and textures itself.
- **The makeup needs no program pick.** SHADER-PICK-2a (branch shader-pick-2a 5d68c12, not merged yet; handoff `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-pick-2a/handoff.md`) decompiled the three candidate programs 1835, 2007 and 1879: they compute the makeup's albedo and alpha identically and differ only in lights. Albedo: `lerp(a.rgb^2 * Globals.packed0.yzw, b.rgb^2 * fAlbedoBlendColor.rgb, b.a * fAlbedoBlendColor.w)`, then a lerp toward the `tDDMaterialAlbedoMapEx` layer by `.a * fDDMaterialFactor.x`. Alpha: `max(a.a, b.a) * v1.w * CBMaterial.w * fGlobalTransparency`. The blend over the face is the pipeline's BSBlendAlpha state. Bake the makeup from these, and mark it not proven (the pick itself is B2066), never not applied.
- **Where you work:** the lane `D:/ddon-client-explorer-wt/nav-read-1` (idle; its target was cleaned, so the first build is cold): `git -C D:/ddon-client-explorer-wt/nav-read-1 switch -c edit-color-apply-2 main`, `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/nav-read-1`. Scratch under your agent worktree's `target/scratch/edit-color-apply-2/`.
- **Unmerged beside you:** stage-resolve-1 (87d6da7) changes `model/lookup.rs` (`client` and `report` made `pub(crate)`, `report` takes the root's label) and `Reading`; motion-relayout-1, conformance-speed-2 and shader-pick-2a are finishing. Keep your change inside the model materials and edit-colour code, and expect a merge with them.
- **Samples:** render Leo before and after in Blender headless (`C:/Tools/blender-5.3`, `-b`, EEVEE) into `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/edit-color-apply-2/`, and name the PNGs in the handoff.
- A machine restart can come at any moment: commit after each step, and keep a handoff current at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/edit-color-apply-2/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit).


## Coordinator, 2026-12-03 19:10Z (finish), read first; a fresh agent takes over from the handoff

The first agent was cut short at its time box. Its handoff is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/edit-color-apply-2/handoff.md`: read it whole, then the brief above. Steps 1, 2, 3 and 5 are committed on `edit-color-apply-2` (tip 35e8eaa, lane `D:/ddon-client-explorer-wt/nav-read-1`, target `C:/ddon-dwarf-reconstructor-rust/target/explorer/nav-read-1`, warm). Time box: 2.5 hours; at 2.25 hours commit and hand back with what is left.

Left, in this order:

1. **Leo's samples from the fixed build, no hand patch.** The `after-*.png` renders came from a `body.gltf` patched by hand (`"texCoord": null` set to 0) before the exporter fix (be69453). Export Leo (n0005) again with the current build, import the file into Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b`, EEVEE; the import must succeed with no edit to the file), and render `before-{head,face,front}.png` and `after-{head,face,front}.png` again into `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/edit-color-apply-2/`. Do the same for the canary `n0549` with `--edit-part makeup` (one render of the makeup layer over the face). Look at each PNG yourself and say in the handoff what it shows: the eyebrows' place, and whether the makeup and scar are visible.
2. **The unreferenced eyebrow PNG:** when the edit replaces the body's eyebrow texture, the body's own file is no longer written. One row.
3. **Step 4, one variant per palette row:** a flag `--palette-variants` (the brief's `--palettes variants` collides with `--palettes <archive>`), off by default, writing each colour row as a `KHR_materials_variants` variant on the materials that take it. Rows: off (no extension in the file), on (the variant count per palette, a material that takes none stays untouched), and the file passes the `gltf` crate's validation. If it does not fit the time box, leave it with what you measured and say so: steps 1, 2 and 5 below come first.
4. **Leo's chest hair staying dark (B2031 item 7):** at most 30 minutes. Name the material, its technique and which input the export does not apply, and file what you find in the handoff as a lead; build nothing for it.
5. **The gate, once, on a tip that holds main.** CONFORMANCE-SPEED-2, SHADER-PICK-2a and STAGE-RESOLVE-1 merge into main while you work; STAGE-RESOLVE-1 changes `model/lookup.rs`'s `client`, which `model/edit_textures.rs::path_of` reads. Before the gate, merge `main` as it then stands, run `cargo xtask schemas` (never merge a schema file by hand), then `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask check` in the background under `tree_timeout.sh 75m`. Past 45 minutes of its conformance step, the fallback is the handoff's line: `edit::`, the ratchet and the loose-file test in release, with lint, deny, schemas and the debug suites, and you say which ran.

Rules as above: commits signed, push nothing, never write into `D:/DDON_02030004` or `D:/ddon-data-s2`, never delete files by hand, never commit game data (the PNGs and glTF stay under `target/explorer-samples`). C has about 100 GB free and new builds stop under 75 GB: build only what the steps need. Commit after each step and keep the handoff current (write it in your agent worktree and commit it on that branch if the main checkout refuses the write; name the commit).

Done: the six Leo PNGs and the canary's from an unpatched export; the eyebrow file row; variants or the reason they are left; the chest-hair lead; the gate's result on a tip that holds main, with its `merge-tree` against main; the handoff.
