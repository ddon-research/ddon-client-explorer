
**Summary**
1. **The two enemies.** The goblin is the Infected Hobgoblin, 0x010160 (`EM010160.arc`, 269 entries); I used the healthy Hobgoblin 0x010110 for comparison. The dragon is the Phantasmic Great Dragon, 0x021003 (`EM021003.arc`, 393 entries): 196 joints, 61,568 vertices, a 59.6 m wingspan. Infection is not a material mode. The infected hobgoblin is its own enemy id with its own model, and that model holds extra growth parts (parts_no 21-35). Its montage file (`.dme`) picks which parts show.
2. **Exports.** All three `model export` runs exited 0. The only missing lines were `DDCube0_CM` (9, 7 and 2). After the IBM fix each model sits inside its bones. The export makes four errors that I corrected in script: every material is OPAQUE although the material file turns alphatest on (ref 120) for 19 of 21, 13 of 15 and 10 of 10 materials; metallicFactor is 1.0; the S8N normals are decoded signed; no `tEmissionMap` becomes an `emissiveTexture` (the files hold 4 on the dragon and 1 on the healthy hobgoblin).
3. **Shadow proxies come from a data field, not the material name.** A mesh whose `draw_mode` lacks `nDraw::MODE_DEFAULT` (bit 1, from `recompilation/src/XFramework/nDraw.h`) is not drawn in the normal view. Shadow casters have `draw_mode` 0xE6C8, which holds both `SHADOW_CAST` bits. On the healthy hobgoblin the 5 `OBJ_Shadow__` meshes are exactly the 0xE6C8 and 0x0 meshes. On the dragon, a solid full-wing proxy with `draw_mode` 0xE6C8 caused the black blotches on its tattered wings; dropping it fixed them.
4. **Parts.** I decoded the `.dme` (rDDOModelMontageEm, PC layout) by its DWARF layout. Each montage gives one byte per part type, and the byte selects the part with group = byte+1 (inferred). The infected model has 7 growth montages (0-6) and a weapon montage, 10, which shows part 100. Rendered with montage 0 + 100, the hobgoblin looks like the game: armour, curved sword, growths. The explorer reads neither `.dme` nor `.eroSmall_info` (the export prints "no class the schema reads").
5. **Pose.** Dropped as the coordinator directed: MOTION-CODEC-RESEARCH-1 owns it. I only list the dragon's motion lists: 5 lists, 127 motions.

## 1. The two trees

### The goblin: Infected Hobgoblin 0x010160
- **Identity.** `EM_EROSION_HOB_GOBLIN`, ENEMY_ID 44, category EROSION_SMALL, "Infected Hobgoblin" (`D:/ddon-data-s2/docs/reference/enemies/ids.md` line 85).
- **Variants share one model.** The Fighter (0x010161) and the Sling (0x010162) archives each carry the same `obj/em/em010160/model/em010160.mod` (615,496 bytes); the Sling adds `throws_obj_03.mod`. The healthy 0x010111 likewise uses `em010110.mod`. So the parts each variant shows come from a montage, not from a separate model.

**The tree in `EM010160.arc`, 269 entries:**
- **Model** `obj/em/em010160/model/em010160.mod`: 18,279 vertices, 19,839 polygons, 25 joints, 101 primitives.
  - parts_no 0-19: body and equipment.
  - parts_no 21-35: the growths, materials `OBJ_EM_Low__4` (attach01) and `OBJ_EM_High__8`/`9` (attach02).
  - parts_no 100-102: weapons.
  - LOD masks: 24 meshes at lod 1, 24 at lod 14, 53 at lod 255.
- **Materials** `em010160.mrl`: 14.
- **Textures:** 20 own `.tex` plus `obj/textures/obj_b_BM`, and `scr/sky/DDCube0_CM.rtex` (run-time only). The growth textures are `em010160_attach01_{bm,nm,mm}`, `attach02_{bm,mm}` and `dummy_nm`.
- **Montage** `em010160.dme`: 38 parts, 8 montages (ids 0-6 and 10), 5 colour sets.
- **Erosion** `em010160.eroSmall_info`: cancel 480 / 480; `mScaleActiveRate` 1.14; inactive scale 0.85 to 0.92.
- **Collision:** `em010160.col`, `_atk.col`, `_erosion.col`, `_level0.atk` and `_level1.atk`.
- **Parameters:** `.est`, `.prs`, `.rsl`, `.cpe`, `.pep`, `.osp`, `.oIp`, `jnt_info`, `collisionBit` and `montageBit` (`bit_data` 0; the Fighter's is 1024, which is 1<<10, montage 10).
- **Effects:** 22 `.efl`, 8 effect models, 37 effect textures. Only in the infected archive: `l_ecm000_40_03.efl`, `p_em010160.epv`, `m_cm11_00_01`/`_02` with `m_cm11_00_AM`/`_BM`, and `t_cm09_01`.
- **Motions:** the goblin's lists, `em010100_co` (57 motions in 165 slots), `_dm` (43/152), `_np` (29/104), plus `em010103_at` (6/64). This implies the goblin's rig (inferred).
- **Sound:** 120 files.

**Against the healthy hobgoblin (`EM010110`):**
- Its model has 42 primitives and parts 0-17 and 100-102.
- It has an emissive material, `OBJ_EM_High_E__` with `em010110_all_e_MM`. The infected model has none.
- It has a `.ema` (3 material-change records), a `.ele`, and localBit and syncBit tables. The infected archive has none of these.
- The archive diff is in `analysis/em010160-files.txt` and `em010110-files.txt`.

### The dragon: Phantasmic Great Dragon 0x021003
- **Identity.** `EM_WHITE_DRAGON_BATTLE`, 4LEG_FLYL, climbed. Quest 50202000 has the same name.
- **Why this one.** Its name has no season-1 Japanese text, so it came after season 1 (inferred to be season 2); its archive has the season-2 file date, 2016-12-15.
- **Why it is a good test:**
  - It is huge: a 59.6 m wingspan and 42 m long, which tests the scale.
  - It has 196 joints.
  - It has one part (parts_no 0 everywhere; its `.dme` holds 1 part and 1 montage), so it tests LOD and proxies rather than part choice.
  - It has alpha-cut wings and mane, and 4 emissive materials with material animations (`animation_bufsize` 124).

**The tree in `EM021003.arc`, 393 entries:**
- **Model:** 61,568 vertices, 90,378 polygons, 55 primitives (lod masks: 20 at 1, 27 at 14, 4 at 15, 4 at 255).
- **Materials:** 6 in the `.mrl`, 10 in the glTF.
- **Textures:** 19 own `.tex`, including `wing_TM` (thin map), plus `obj_b_BM`.
- **Collision:** `.col`, `_atk.col` (64 KB) and `_shl.col`. Also `em021003.jex2`.
- **Parameters:** `.est`, `.ele`, `.eef`, `.wallmaria`, `em_021003_00.shl` (128 KB), and others.
- **Effects:** 59 `.efl`, 25 effect models, 62 effect textures. **Sound:** 133 files.
- **Motion lists** (left to B46):

| List | Motions | Slots |
|---|---|---|
| `em021003_at` | 51 | 133 |
| `_at_1` | 4 | 53 |
| `_at_2` | 3 | 3 |
| `_co` | 39 | 88 |
| `_dm` | 30 | 152 |

All are rMotionList V67, each with its own `.motparam`.

## 2. Renders (Blender 5.3 headless, EEVEE)
Every render is under `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/enemy-render/renders/`, and each log there holds the bounds lines.
- `goblin.png`, rows top to bottom:
  1. as exported;
  2. cleaned, all parts;
  3. cleaned, parts 0-99;
  4. growths only, parts 18-35;
  5. healthy hobgoblin, parts 0-99.
- `goblin-montage.png`: infected montage 0 + part 100, infected montage 6 + part 100, and healthy montage 2 + part 100, each front, side and three-quarter. **This is the game-like result.**
- `dragon.png`: as exported against cleaned, from the front, side, top and three-quarter.
- `dragon-mats.png`: the materials one at a time.

**Right:**
- With the IBMs fixed (`ibm_fix.py`), each mesh lies inside its bones. The hobgoblin is 1.69 m tall in a T-pose, with bone heads up to 1.53 m. The dragon's mesh is ±29.79 m wide against bones at ±29.37 m.
- Units are centimetres; scaling by 0.01 gives sensible sizes.
- The weapon (part 100) is skinned to the hand.

**Wrong, and the fix I applied (`clean_gltf.py`, then NPC-SAMPLE-2's `fix_normals.py`):**
- **Alpha:** every material is OPAQUE. Setting MASK with cutoff 120/255 from the mrl's `alphatest`/`alphatest_ref` fixes it. Share of texels with alpha under 0.5: attach02 36%, equipment 15.6%, dragon hair 56.6%, dragon wing 6.3%.
- **Shadow proxies:** they were drawn. Dropping meshes whose `draw_mode & 1 == 0` removes 30 of 101 on the infected model, 9 of 42 on the healthy one and 6 of 55 on the dragon. That includes the 0x1020 `IASkinBridge` meshes, which have only the outline and motion-blur bits; I saw no seams at render resolution.
- **LOD:** lower LODs overlapped LOD0. I kept only meshes whose lod mask has bit 0.
- **Part variants:** every part was drawn, which stacks growths, helmets and three weapons. The `.dme` montage selection fixes it.
- **Metallic and normals:** metallicFactor 1.0 made the models look black; I set it to 0. The normals needed the bias fix.
- **Emissive:** no emissive maps are exported. Not fixed here.
- **Untextured weapon materials:** part 101's `OBJ_EM_High__4`/`5` have no albedo and render white. Montage 10 does not show part 101.
- **Extra mesh in the import:** the one unskinned mesh object is Blender's own bone-shape `Icosphere`, not an orphan node.

## 3. The infection's mechanism
- **A separate enemy.** An infected enemy is its own id and model; nothing turns 0x010110 into 0x010160. The link between a healthy enemy and its infected form exists only in the names, so `--state infected` would be a name heuristic. Instead the user exports the infected id, which the base table's erosion category bit marks.
- **Geometry.** Growths are model parts 21-35 with their own textures. Montages 0-6 each show a different growth layout, for example montage 0 → parts [0,1,4,5,6,7,9,10,16,21,22,25,26,29,30,31,32]. Montage 10 → [100], the weapon.
  - Which montage a spawned enemy uses is not traced.
  - The montageBit tables reach montage 10 through `bit_data` 1024 (inferred).
  - The large enemies' erosion montage ids 40-43 (`nErosionEnemy::EROSION_MONTAGE_NO`) are absent from em010160.
- **Size:** while the erosion is active the body is scaled ×1.14 (`mScaleActiveRate`; inferred from the name). Applying it is a root scale.
- **Material.** There is no material table (`.ema`) and no mrl animation. The growth materials have mrl `id` 100 where the others have 110; the dragon's are all 100. Blend, depth and raster states are identical across every material: no blending, alphatest only.
- **What a shader (B65) would need:**
  - the per-material state block (`state_num` 46-53, still an undecoded `data` string in the mrl JSON);
  - the slots `tAlbedoBlendMap` (obj_b_BM), `tAlbedoBurnMap` (damage00_d_MM / burn_e_MM), `tSpecularMap` (CMM/MM channel meaning), `tThinMap` (the dragon's wing membrane) and `tEmissionMap`;
  - the dragon's material animation lists.
- **Effects.** Only the infected archive has the effects listed in §1. That they show the erosion is inferred, not traced.

## 4. The pose's verdict
Dropped by the coordinator's correction: MOTION-CODEC-RESEARCH-1 owns the `.lmt` codecs and the motion-to-glTF route. The dragon's motion lists and counts are in §1.

## 5. The cut, in dependency order

| # | Package | After | First measurable step | Acceptance |
|---|---|---|---|---|
| 1 | Add to P1 MODEL-IBM-1 | — | Over all models, a histogram of `draw_mode` × lod × material name (here: 0xFDF7, 0xE6C8, 0x1020, 0x0) | Meshes without `MODE_DEFAULT` go into a proxies collection outside the scene; MASK from `alphatest`; metallicFactor 0; the S8N bias; `tEmissionMap` written as `emissiveTexture`; LOD0 by default. The 3 models import in Blender with the dragon's wing showing only the tattered membrane |
| 2 | ENEMY-MONTAGE-1 (`.dme` reader, joining P5 PARTS-DISPLAY-1) and EROSION-TABLES-1 (`.eroSmall_info`, `.reg_*`, `.eroSuper_info`) | CRATES-1 | Read all 336 `.dme` files byte for byte; for every kind byte other than 0xff, check that a part of that type exists with group = byte+1 | Round trip of 336/336 and 14+8+8+3 files; the montage → parts function reproduces §3's lists |
| 3 | ENEMY-EXPORT-1: `enemy export <id> [--montage N]…` | B62 RESOLVE-1 (P2), 1, 2 | Resolve each of the 372 ids: id → `EM%06X` → its `.mod` (a variant may carry another id's model, e.g. 0x010161 → em010160) → mrl, textures, `.dme`, motion lists, collisions, effects | One `.gltf` per id with its montage applied (default montage 0 plus the montageBit montages, with a warning that this is inferred); the completeness report lists run-time-only and undecoded nodes; 0x010160 and 0x021003 pass a Blender check in their boxes |
| 4 | INFECTION-MATERIAL-1, with B65 | 1, B65 | Decode the state blocks of the 14 + 6 materials here; diff the attach materials against the body's | The growth materials and the emissive or animated materials render in Blender as B65 translates them; `--erosion active` applies `mScaleActiveRate` (inferred) |
| 5 | B46 MOTION-GLTF-1 | MOTION-CODEC-RESEARCH-1 | (theirs) | Pose the dragon from `em021003_co` |
| 6 | Enemy-specific parts | 2 | Find which montage a spawn picks (the montage controller `cpEmMontageCtrl::setEmMontage`, `cpStatusChange::setEmMotageResource`) | Each variant id's export shows its game look without `--montage` |

## 6. What I am least sure of
- **The montage bytes.** DWARF types `MONTAGE.kind` as u32[8]; I read the 32 bytes as one byte per type with group = byte+1. That rests on 3 files and the renders.
- **Which montage the game uses**, and whether montageBit's bit k means montage k.
- **The draw-mode rule** is checked on 3 models only. Dropping the 0x1020 bridges could leave seams I did not see.
- **The meaning of `mScaleActiveRate`.**
- **The season-2 attribution** of 0x021003.
- **The alphatest comparison.** I assumed `alphatest_func` 4 means greater-or-equal.
- **The infected-only effects** and what they show.

## Files
- **Scripts:** `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/enemy-render-research-1/`: `mesh_table.py`, `mrl_table.py`, `clean_gltf.py`, `blender_views.py`, `blender_orphans.py`, `dme_decode.py`, `motion_lists.py`.
- **Outputs:** `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/enemy-render/`, 274 MiB in all:
  - `arc/`: the extracts;
  - `raw/`: the exports, with each `log.txt`;
  - `fixed/`: the IBM-fixed exports and the `*_clean`, `*_body`, `*_montage*` and `*_n` variants;
  - `json/` and `json-variants/`: the `export` documents;
  - `analysis/`: the mesh, material, montage and motion tables and the file diffs;
  - `renders/`.
- **Stale and needing removal by hand:** `fixed/em010160/em010160_noerosion*` comes from an earlier rule. My `rm` of it was refused by the safety check.
