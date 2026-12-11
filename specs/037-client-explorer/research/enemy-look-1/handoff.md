# ENEMY-LOOK-1 handoff (037 B2150, B2151)

Both of the goblin's look lines that were not permanent are gone. The eyelids clause now prints only for the 4 enemies whose `EM_BASIC_INFO` flag has 0x400. The burn-map program `FBurnSimpleAlbedoMapAddBurnMap` is baked, so the colour set's 0.8 albedo now shows in `OBJ_EM_High__`'s base colour.

**What is left on the goblin's model:** the permanent lines only:
- the 12 view-dependent `tAlbedoBlendMap` lines;
- `tEnvMap` (`scr\sky\DDCube0_CM`), which exists only at run time.

**Mod route:**
- **Before:** 19 of 24 (the ruling on a78819e; main 819641f).
- **After:** 20 of 24 if you rule enemy step 2 ("opens in Blender") as works. Its last two non-permanent lines are gone and the Blender import and render pass.

Explorer branch `enemy-look-1` in `D:/ddon-client-explorer-wt/stage-readers-1`, made from main 819641f:
- `6bee21d` is the tip, signed `G`.
- Main has not moved, so there is nothing to merge.
- `git merge-tree --write-tree main HEAD` gives tree `6cf6cd128f4ac0ae2cdd20469a4eb183192399a4` with no conflict.

## 1. The eyelids clause (B2150)

**Does the PC build have the same 4 ids? It can't be checked statically.** `scripts/em_basic_pc.py` searches each binary for the PS4 table's id column at every stride (`scripts/em_basic_pc.out.txt`):

| Binary | Result |
|---|---|
| PS4 ELF 02020005 | found at file offset 0x1bf3e40 (vaddr 0x1befe40), stride 16: 386 rows, the same 4 rows with flag 0x460 |
| PC `D:/DDON_02030004/DDO.exe` (2.3, 64.5 MB) | no candidate: the executable is packed, and no PC data file holds `EM_BASIC_INFO` |
| PC `DDO_v2.3.0.exe` (the same size) | no candidate |
| PC 03040008 dump (season 3, unpacked) | 532 rows. Flag 0x400 is on the same 4 ids plus 0x015723, which the 2.3 `rom` does not have (`EM/` holds EM015720 and EM015721 only) |

So the PS4 table stays the source. The season 3 dump corroborates it.

**The mechanism:**
- `ddon_client::enemy::eyelids_montage(id)` reads a private table of the 4 `EM_BASIC_INFO` rows (`i_6`, 0x1befe40), each with its id and its `enemyFlag` 0x460. It tests the flag against `EYELIDS_FLAG` 0x400 (`uEnemy::update`, test at 0x8f53b5, store at 0x8f53f9).
- `enemy export` (`crates/ddon-cli/src/enemy.rs`, `drawn_parts`) adds the clause only for those 4 ids. It now reads: `the eyelids montage 70 not applied: its flag follows the motion being played and an effect state`.

**Rows:**
- `ddon-client/tests/enemy.rs` `the_eyelids_montage_can_apply`. Its 5 rows:
  - 0x010100: false;
  - 0x015720: true;
  - 0x070950: true;
  - 0x015700 (flag 0x80): false;
  - 0x015723 (not in the table): false.
- `ddon-cli/tests/enemy.rs` `the_eyelids_clause_is_printed_only_where_the_flag_allows_it`, through `enemy export` on the fake client:
  - 0x010100: no eyelids line;
  - 0x015720: one `inferred` line with the clause.
  - The fake client now holds an enemy of any id (`Fake { held, … }`), and its existing rows are unchanged.

## 2. The burn-map albedo (B2151)

**The formula.** I decompiled every program of `nativePC/sa/DX9/root/sc/DX9/root.spkg` with `shader hlsl` (3,104 programs, 3.2 s). Of those, 150 pixel programs sample `tAlbedoBurnMap`.

`scripts/burn_shapes.py` keeps only the albedo lines and groups the programs. `scripts/burn_count.py` counts the groups without printing any shader text (`scripts/burn_count.out.txt`):
- **111 programs in 26 shapes:** the colour programs. They all compute one formula; their shapes differ only in register allocation.
- **32 programs in 8 shapes:** clip only (shadow and depth passes).
- **5 programs in 3 shapes:** they read the albedo's alpha instead (burn emission). These are not this program.

The constant offsets come from the `.mfx`'s `$Globals` and `CBBurnCommon` (`edit-color-evidence-1/scripts/out/cbuffers.txt`). The inputs:
- `a` is the albedo texel and `m` the burn map's green value, read at the same UV;
- `A = a.rgb² · fAlbedoColor`;
- `K = fBBlendMapColor`, `t = fBBlendAlphaThreshold`, `w = fBBlendAlphaBand`, `r = fBAlbedoBlendRate`.

The formula:
- `s = (m ≥ t ? 1 : 0)` when `w` is 0, otherwise `saturate((m − t) / w)`;
- `albedo = lerp(A · lerp(1, A, r) · K, A, s)`;
- the texel is clipped where `m < fBAlphaClipThreshold`;
- the blend map adds `b.rgb² · C.rgb · C.w · b.a` to `A` before the burn;
- the detail layer `tDDMaterialAlbedoMapEx` follows, as in the makeup.

**One inference:** that this formula belongs to `FBurnSimpleAlbedoMapAddBurnMap`. It is inferred from the name (the albedo map plus the blend map, then the burn map) and from the samplers. The `.mfx` keeps function bodies as raw bytes. The other "Add…BurnMap" choice, `FDamageAlbedoMapAddBurnMap`, could share the same shapes. The colour programs carry no second formula.

**The mechanism (`crates/ddon-cli/src/model/edit_colors.rs`):**
- `BURN` is added to `bake` and to `baked_by` (for `fAlbedoColor`).
- `burn()` (public, re-exported from `model`) and `BurnConstants` hold the texel formula. A clipped texel is written with alpha 0.
- `Baking::burn` handles the edge cases:
  - it returns `None` at rest: a white `fAlbedoColor`, no clip, a band of 0 and a threshold of 0 or less. The albedo map is then kept, byte for byte.
  - it refuses where the blend map is read anywhere but the view-space normal (that term would need a third map in the bake);
  - it refuses where the detail layer's factor is not 0.
- `blended` and `same_place` now take a `SecondMap` (slot, UV function, what it carries) instead of the hard-coded blend map. The skin's and the makeup's texts and images are unchanged.
- The makeup's detail-layer refusal moved into the shared `no_detail_layer`.
- About 160 lines in all; `edit_colors.rs` is at 764 of 800.

**Rows:** `ddon-cli/tests/model_enemy_colours.rs` `the_burn_map_s_albedo_is_baked`, through `export_with_set` on a burn-program material (red albedo, red burn map: green 0):

| Row | Checks |
|---|---|
| the set's 0.8 at rest | base red = `burn(…)` = `albedo_color(RED, 0.8)` |
| the set's 0.8 where it burns (threshold 0.5) | base red = `burn(…)` with the burn colour |
| no set at rest | the document and images byte for byte with `Applied::Own`, base red 255 (the albedo map itself) |
| no set where it burns | base red = `burn(…)` with white |

`colour_fixture` gained `exported_with(effect, materials, applied)`, and `exported` calls it.

## 3. The goblin

Main's release CLI and the branch's ran `enemy export 0x010100`. Their outputs are `scripts/enemy-export-010100.before.txt` and `.after.txt`.

**What changed:**
- the eyelids clause is gone from the `inferred` line;
- the `OBJ_EM_High__: $Globals.fAlbedoColor = [0.8, 0.8, 0.8] … no bake reads it under FAlbedo FBurnSimpleAlbedoMapAddBurnMap` line is gone;
- one new image, `em010100_all_BM.burn.png`, is `OBJ_EM_High__`'s base colour;
- the other 11 burn materials are at rest and keep their albedo maps (the texture indices shift by one);
- completeness is unchanged: 25 resolved, 1 missing (run-time only), 37 not applied.

**Look lines left:**
- the 12 `tAlbedoBlendMap … read at the view-space normal (FUVViewNormal)` lines, which are permanent (glTF has no view-dependent coordinate);
- the 7 `run-time … scr\sky\DDCube0_CM` lines and the 1 `missing … tEnvMap … run-time only` line, also permanent.

Beside them:
- 2 `inferred` lines about the spawn montage (the server gives its number);
- the 36 `enemy export does not follow it` lines, outside the cell by the ruling.

**Blender 5.3** (`-b --factory-startup`, EEVEE), with ENEMY-EXPORT-1's `blender_enemy.py` unchanged (`scripts/blender.out.txt`):
- `IMPORT {'FINISHED'}`, 12 meshes, 140 actions;
- front, back and left views in 6.6 s;
- the front view shows the whole goblin: the mace, the armour, and the textured, reddish skin. The render is not committed.

**`npc export 5`:** main's release CLI and the branch's wrote the same 298 files byte for byte (`diff -r -q`), and the same output once the folder names are replaced.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| rows: `cargo test -p ddon-cli --test enemy --test model_enemy_colours --test model_materials --test model_edit` | 12, 8, 45, 27 pass | 180 with the build; under 1 each to run |
| rows: `cargo test -p ddon-client --test enemy` | 23 pass | under 1 to run |
| clippy `-p ddon-cli -p ddon-client --all-targets -D warnings`, fmt | clean | 86 |
| `cargo xtask conformance model model_gltf enemy` on `6bee21d` | 9 pass; 4 milestone rows wait for the unfiltered run; rModel 14048 of 14048 byte for byte | 43.8 by xtask (168 by the wall clock, with the debug rebuild) |
| `cargo xtask check` on `6bee21d` | ok; coverage ddon-cli 84.8%, ddon-client 90.9%, ddon-client-derive 83.5%, ddon-client-fs 93.2%, workspace 88.1% | 319 (coverage step 294.7) |

The build is on D, in the lane's own `target/`. D had 120 GB free at the start.

## Left

- **The burn bake doesn't cover two cases.** It refuses a blend map read at the primary UV under this program, and a non-zero detail layer. Neither occurs on the goblin. Each would be a third map in the bake.
- **The program's identity is inferred.** It is unproven until the `.mfx` function bodies are decoded, or until `calcShaderID` picks the program (B55).
