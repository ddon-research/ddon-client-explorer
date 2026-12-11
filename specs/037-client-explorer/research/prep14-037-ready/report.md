
Summary:
- I wrote five brief drafts under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep14-037-ready/`, all checked against explorer main 408745f: `brief-draft-shader-pick-1.md`, `brief-draft-edit-color-apply-2.md`, `brief-draft-collision-gltf-1.md`, `brief-draft-scenery-read-1.md` and `brief-draft-motion-relayout-1.md`.
- **B2031's makeup question is answered from the client files.** There is only one makeup model, `mk120000`. `mMakeup` and `mScar` choose textures `mk120000_0NN_BM` and `mk120000_1NN_BM` through texture palettes. Every row's `mPath` is an rTexture resource id held by a single-entry `ARCS` archive (script `scripts/tex_palettes.py`).
- Three points stay open:
  - whether the palette is indexed by row or by `mUID` (they differ from row 15 on in `pl` and `np`);
  - which palette set applies: `pl`, `np` or `np_one`;
  - which program draws material id 10, one of 1835, 2007 and 1879. SHADER-PICK-1's canary is meant to settle this.
- Two drafts change scope:
  - MOTION-RELAYOUT-1 is cut from 5 h to M. Leo's rows stay; the `D_MOTION` rows become plan-MOTION-RELAYOUT-2 (S), because Leo's lists have no `D_MOTION` motion.
  - SCENERY-READ-1 is section 1 only (sky, stc, ctc, 175 files). rDeformWeightMap stays as plan-SCENERY-READ-2.
- Suggested order:
  1. SCENERY-READ-1 and COLLISION-GLTF-1 now, in new lanes, since neither touches RESOLVE-1's files.
  2. MOTION-RELAYOUT-1 in the motion lane.
  3. SHADER-PICK-1, then EDIT-COLOR-APPLY-2, in the core lane after RESOLVE-1 merges.

## Package ids
I ran `rg -n '^### plan-<ID>\b'` on both specs' tasks.md:
- SHADER-PICK-1 and COLLISION-GLTF-1 already have their own 037 headings. These drafts replace those packages' briefs.
- EDIT-COLOR-APPLY-2, SCENERY-READ-1, MOTION-RELAYOUT-1, MOTION-RELAYOUT-2 and SCENERY-READ-2 have no heading yet.

## Per item

### 1. B55 SHADER-PICK-1 (M, 3 h)
**Measured on main 408745f:**
- Still open: `Package::shaders` is still `Vec<u8>` (`crates/ddon-client/src/shader_package.rs:95`, written back whole at 420), and `shader_package/key.rs` has `RequestHead::words` and `shader_id` but no walk.
- Already settled by MATERIAL-BLEND-1 (fa7a8fb): `shader/states.rs` reads BlendDesc and DepthStencilDesc, and gives `Effect::object_by_handle` (states.rs:469) and `object_id` (443). The walk resolves handles through these, never through a second lookup.
- Already settled by EDIT-COLOR-APPLY-1 (e7cfacc): `model export --edit` bakes FAlbedoMap and the skin; material id 10 is listed `not_applied`.

**What the draft assumes:**
- PREP11's rule and its 9 hits, as before.
- A new step 5: `mk120000.mrl` material 0's three passes through `request_words`, naming the program each pass picks or the step that misses. This is B2031's open question.

**Overlap:** none with RESOLVE-1's files (`model*`, `deps.rs`, `resolve.rs`) or EVENT-LIST-1's. But the core lane is RESOLVE-1's worktree, so it starts after that merge, or in another lane.

### 2. B2031 EDIT-COLOR-APPLY-2 (M, 3 h, after RESOLVE-1)
**B2031's answers, each with its source:**
- **Which `mk` model:**
  - `character_edit_common/obj/mk/` holds only `mk120000` (`.mod`, `.mrl`, `mk120000_000_BM.tex`; `fd`).
  - The recompiled sources say no more: `cpCharacterEdit.h:571-573` declares `mpEyebrowTex`, `mpMakeupTex` and `mpScarTex`, and no recompiled body sets them (`rg` over `D:/ddon-data-s2/recompilation/src`).
  - Whether `mMakeup` 0 means "no makeup model" is not read (EDIT-COLOR-EVIDENCE-1 l.128). The draft records it as an inference in the sidecar.
- **Makeup textures:**
  - Palettes `pl/pl_makeup` (26 rows), `np/npc_makeup` (26) and `np_one/npc_one_makeup` (27), class rCharacterEditTexturePalette, read by `tbl2/classes.rs:1687-1707`.
  - Each `mPath` is `0x241f5deb<<32 | jamcrc`, and the same id sits in the header of `character_edit_facial/rom/edit/mk120000_0NN_BM_dds.arc`: 26/26, 26/26 and 27/27 rows match.
  - `mUID` equals the row index for 15 of 26 rows in `pl` and `np` (uid 15 is missing there), and for 27 of 27 in `np_one`.
  - Source: `scripts/tex_palettes.py` and `.out.txt`. The client has 48 `mk120000_NNN_BM_dds.arc` files.
- **Scar textures:**
  - `pl_scar` 23 rows, `npc_scar` 28, `npc_one_scar` 28. Row 0 is `mk120000_000`; uids 100-125 point at `mk120000_1NN`.
  - In each NPC palette, 4 rows (uids 122-125) appear in no `ARCS` header; the RESOLVE-1 index should find them. Same source.
- **Eyebrow texture:**
  - `common/eyebrow` has 28 rows, and uid = row = NN of `pl000000_eyebrow_NN_BM_dds.arc` for all 28 (same script).
  - The game loads `pl000000_eyebrow_%02d_BM_dds` in `setupEyebrow` (0x467b80). It applies it to body id 6 with `setBaseUVOffset(-mEyebrowUVOffsetX, mEyebrowUVOffsetY)`. `mPartsDisp` bit 0x1000 is on with an eyebrow texture; 0x2000 and 0x4000 follow `mFlag` & 4 and & 8 (EDIT-COLOR-EVIDENCE-1 l.64-74).
- **Leo:** `mMakeup` 0, `mScar` 0 and `mEyebrowTexNo` 0 (`npc-n0005-export.md`; EDIT-COLOR-EVIDENCE-1 l.98). That gives eyebrow `pl000000_eyebrow_00_BM`, and makeup row 0 and scar row 0 both map to `mk120000_000_BM`.
- **Program for id 10:** one of 1835, 2007 or 1879 (PREP12 §3, PREP11 §3). It is unproven until B55; until then the draft bakes PREP12's formula and marks the program `inferred`.

**What the draft assumes:**
- Its first measure-first step settles row versus `mUID` from the 610 `.edt` files' values, and counts `mUnitType`.
- The palette set (`pl`, `np` or `np_one`) is not read. `np_one` is the lead for Leo, because his hair 1003 sits in `npc_one_hair`; the choice is recorded as an inference.
- It also carries B2031's items 4 (variants per palette row) and 6 (the skin bake's fail-closed case).

**Overlap:** RESOLVE-1 rewrites `ddon-cli/src/model.rs`, `model/lookup.rs` and `model/sidecar.rs`, and touches `model/edit_colors.rs` (9 lines), so this starts after RESOLVE-1 merges. No overlap with EVENT-LIST-1.

### 3. B47 COLLISION-GLTF-1 export half (M, 3 h)
**Measured on main 408745f:**
- `collision.rs` and `obj_collision.rs` read the files whole but have no absolute-triangle accessor, and neither changed since 1b85930.
- There is no `ddon-cli/src/collision`. The glTF builder is `model/document.rs`'s `pub(super) Builder` (182 lines).
- The client has 3,350 `.sbc` and 1,383 `.col`, including stage 200's four `lb000_00_{h00,h01,e00,e01}.sbc`.
- MODEL-IBM-1, CHECK-CLIENT-RELEASE-1 and CONFORMANCE-SPEED-1 have merged.

**What the draft assumes:**
- The `_e`/`_h` meshes are named "effect" and "scroll" collision in the export, following SCENE-EVIDENCE-1's rule.
- It moves the builder to a shared module and may take over B1945's accessor writer.
- It keeps the 2026-12-02 counts as Done (49,088 triangles, the bounding box), taken from the scene research and not re-measured, and adds "all 3,350 + 1,383 files export" to Done.

**Overlap:**
- RESOLVE-1 changes `model.rs` but not `document.rs`. Only the builder move touches `model.rs`, one module line, so rebase it or take that step after RESOLVE-1 merges.
- EVENT-LIST-1: subcommand lines only.
- LAYOUT-CHECK-1 adds `collision/bounds.rs` beside this package's `collision/mesh.rs`; both add one line to `collision.rs`.

### 4. B100 SCENERY-READ-1 (M, 3 h; section 1)
**Measured on main 408745f:**
- sky, stc and ctc appear only in `dti_table.rs`.
- `fd` finds 128 sky and stc files (64 + 64). Stage 200's `st_all_sky_F.sky` and `ddstar.stc` are present.
- The ratchet is 34 (`conformance/main.rs:81`); the draft lowers it to 31.

**What the draft assumes:** the reader shape of STAGE-STREAM-1 (`location.rs`, `stage_custom.rs`), and the class table from READER-BRIEFS-REFRESH's `b_headers.out.txt`. The ctc count of 47 is not re-measured.

**Overlap:** append-only registry lines in `lib.rs` and `catalog.rs` with RESOLVE-1 (`deps.rs`) and EVENT-LIST-1. No overlap with `model*`.

### 5. B1944 MOTION-RELAYOUT-1 (M, 3 h)
**Measured on main 408745f:**
- CAMERA-LIST-1 (4d4f828) moved the MOTION_PARAM reader into `motion_list/param.rs` (`Param::record`, `key_bytes`, `sample`), and the curve codec into `curve.rs` (`encode`, `encode_key`). rCameraList shares both.
- `track.rs` shrank by 300 lines and `pc32/motion.rs` by 113.
- `motion/import.rs` (591 lines) has 19 not-applied or refusal sites, and `camera/import.rs` has 10.

**What the draft assumes:**
- The writer builds on the shared `param`/`curve` code, and `camera_list` tests stay green.
- Rows 1-4b and 6 are applied, and the `D_MOTION` row is refused by name. Rows 5a and 5b move to MOTION-RELAYOUT-2.
- The lane is model-vertex-1 by reuse; it still sits on the old `motion-gltf-1` branch at 63e5f7d.

**Overlap:** none with RESOLVE-1 or EVENT-LIST-1.

## Suggested order
1. **SCENERY-READ-1 and COLLISION-GLTF-1**, now and in parallel, in new worktrees. They feed the stage 200 export and are free of RESOLVE-1. If the builder move would conflict, COLLISION-GLTF-1 can rebase after RESOLVE-1 instead.
2. **MOTION-RELAYOUT-1**, now, in the motion lane.
3. **SHADER-PICK-1**, in the core lane once RESOLVE-1 merges.
4. **EDIT-COLOR-APPLY-2**, after RESOLVE-1 and best after SHADER-PICK-1, so that it can cite the program instead of marking it inferred.

## Claims taken without re-measuring
- PREP11's 9 hits and canary.
- PREP12's programs 1835, 2007 and 1879, and its formula.
- EDIT-COLOR-EVIDENCE-1's ELF addresses and part-display bits.
- The scene research counts (49,088 triangles, the bounding box).
- The sky, stc and ctc file sizes and versions (`b_headers.out.txt`).
- MOTION-RELAYOUT-PREP's layout rule and the canary motions.
- Leo's edit values, from `npc-n0005-export.md`.

## Files
- Drafts: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep14-037-ready/brief-draft-{shader-pick-1,edit-color-apply-2,collision-gltf-1,scenery-read-1,motion-relayout-1}.md`
- Script: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep14-037-ready/scripts/tex_palettes.py`. It reads the PC client only and took 62 s; its output is `tex_palettes.out.txt` beside it.
