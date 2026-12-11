Slots: none.

# Brief: plan-NPC-EXPORT-1: `npc export <n>`: an NPC's own model as the game draws it, one glTF on one rig, with no script (037 B62 P6)

Ready when MODEL-IBM-1, RESOLVE-1 (after TEXTURE-RESOLVE-1), ITEMLIST-1, EDIT-DATA-1 and PARTS-DISPLAY-1 have merged. MONTAGE-COLOR-1 and MATERIAL-TRANSLATE-1 add the armour colour; without them the colour sets are reported `NotApplied`. The rulings D1-D3 are made (B62).

Role: implementer, plan-NPC-EXPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02: "I hope in the future when we have the model export feature complete we don't have to create any ad-hoc scripts to discover dependency trees. I would expect that to be a built in behavior and warnings about exporting unclean/incomplete model requests." Scope, the user, 2026-12-02: "I don't want to export anything that doesn't belong to the NPC model." So the export holds the NPC's model parts as the game draws them, their materials and textures, the colour palettes as `KHR_materials_variants`, the skeleton, its equipment and weapons; **never** scene lighting, shadows, the run-time environment maps (`DDCube0_CM`) or a layout's placement; shadow-only meshes stay out. The before-picture to beat: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/` (README), made by hand with Python.

## Where you work

By reuse in `D:/ddon-client-explorer-wt/core-1`, on `git switch -c npc-export-1 main` from its root; target rule as RESOLVE-1's. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/npc-export-1/`. The explorer's `AGENTS.md` is binding (each rule from data, never a name; tests drive public entries with a fake client folder; no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## The rules (EQUIP-DISPLAY-EVIDENCE-1's "Corrected rules for the resolver", the ELF's)

- **NPCs take the player's path:** `uNpc::createComponent` → `uHuman::createComponent` creates a cpEquip whose `compMoveAfter` runs `applyPrimeFieldParts`. A one-off NPC (`mUnitType` 3, n0005 and n1013 both (measured: PREP4-NPC-EXPORT, `od` on their `.edt`)) takes ModelParts and ColorNo from the item's `rProtectorParam` (ITEMLIST-1's `equipment`).
- **Parts:** PARTS-DISPLAY-1's `display` (rules 1-8): the montage pass by `ModelParts % montage_max` with the `mindex[0]` fallback, the hide word `hide[ModelParts]` under the modelType masks, the 21 pl_parts lists, **hair, beard and make-up by the list flag alone**, **body parts 13 and 14 as the Arisen and Pawn scars** from the `.edt`'s `mFlag` SET bits and lists 8 and 10, **GUN** in `mWeapon[0]` hiding list 20 on modelType-3 armour, list 14 on modelType-4 armour and list 10 on the body, **underwear** (body parts 250, 251) only without a modelType 4/7/9 (brassiere) or 5/7/9 (trousers) armour and with its body parts drawn.
- **Beard (rule 9):** a beard model exists only when `mBodyType == 0` and `mBeard` is an entry (word at +20) of the unit type's `BEARD_EDT_MOD_PAL` (`npc_one_beard.edt_mod_pal` for unit type 3); the model is `bd11%04d_mod`.
- **Colour:** ColorNo is 0-based and wraps; type 9 uses the montage's own `modelColor` (MONTAGE-COLOR-1); the variants are MATERIAL-TRANSLATE-1's.
- **Alpha:** MASK at `alphatest_ref/255` (MODEL-IBM-1).

## Do

1. **Measure first:** the resolver's report alone (no merge) over every NPC with a `.ned` (585 files (measured: PREP4-NPC-EXPORT `counts.sh`)): the NPCs whose every slot resolves, each missing class, and the `mUnitType` histogram.
2. **`npc export <n> [--variant NN] [--client <rom>] [--weapons sheathed|held] [--color-set <N>] --out <.gltf|.glb> [--strict] [--strict-applied]`**, a new `crates/ddon-cli/src/npc.rs`: read `npc/<n>/…/edit/<n>_<NN>.ned` and `<n>_00.edt`; the body by `mBodyType` (`pl000000_00` or `_01`: EDIT-DATA-1's histogram; report the rule as an inference in the sidecar until code confirms it); each slot item → `ItemList::equipment` → the wepResTable row by `(Mtag, sex)` → model and montage ids → the index; hair and beard by the palette row → its id.
3. **One rig, the body's:** each part's skin rebound onto the body's joints by MT joint number, every part joint's matrix equal to the body's within 1e-3 or the export refuses by name; LOD0 by deleting every primitive whose `lod` lacks bit 0 (no node, never only out of the scene); the drawn parts from `display`, the rest deleted; weapons as child nodes of their joint with rWeaponOffset's rotation and offset (`--weapons sheathed`, `mJntNo`, by default; `held` uses `mJntNoHold`: ruling D1; record index and pose stated as data or reported `NotApplied`); the root scaled by 0.01, to metres.
4. **The report** (RESOLVE-1's lines and sidecar `<name>.ddon-npc.json`): `NotApplied` for each palette tint (`edt_color_def`), the face presets (`fedt_jntpreset`) and the 63 `cEditValue` sliders (ruling D2), the motions (B46, until MOTION-GLTF-1), the colour sets when MATERIAL-TRANSLATE-1 has not merged; `RunTimeOnly` for render targets; the choices made (body, montage ids, ColorNo, pose).
5. **Data checks reported as warnings** (each in the report and a conformance count): **`hide[]` bounds** (an item's ModelParts at or past its montage's hide count: the code reads past it, so the export reports the read and draws as if 0); **the beard palette's 0** (whether `npc_one_beard.edt_mod_pal` lists an entry 0; n0005's `mBeard` is 0); **scars past list 10** (PARTS-DISPLAY-1's check, repeated per NPC); **the material order against the `.mrl`** (MONTAGE-COLOR-1's, per piece); **field NPCs** (an `mUnitType` other than 3: exported by the one-off route with a warning, its armour load unproven); an NPC whose underwear models do not resolve.
6. **Tests:** a fake folder with a synthetic body, an armour with two montages, a weapon, the lists and an item list; rstest rows: the variant; a hidden region; a joint mismatch, refused; a missing item; `--strict` and `--strict-applied`; a GUN; a scar SET bit; a beard on body type 1 (none).

## Files

New `crates/ddon-cli/src/npc.rs` (and `npc/`), `crates/ddon-cli/src/lib.rs` (the subcommand), new `crates/ddon-cli/tests/npc.rs`, a new `crates/ddon-cli/tests/conformance/npc.rs` and its `families!` line, the README's command row.

## Done

- Step 1's counts.
- **n0005 (`_00` and `_01`) and n1013 export with no script**, checked in Rust in the conformance test: n0005 look 00's drawn parts equal NPC-SAMPLE-2's table (PARTS-DISPLAY-1's expected set); every exported skin W·IBM = I; the bind-pose bounds inside the bone heads' extent and a height of 1.5 to 2.1 m, computed in Rust from the document; the document valid through the `gltf` crate; no node for a deleted part; the completeness lines only of the classes step 4 names.
- One Blender preview of n0005 for the receipt (`C:/Tools/blender-5.3/blender.exe -b --factory-startup --python specs/037-client-explorer/research/scripts/npc-sample-1/blender_probe.py -- <gltf>`), never a gate; the Khronos validator if installed.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
