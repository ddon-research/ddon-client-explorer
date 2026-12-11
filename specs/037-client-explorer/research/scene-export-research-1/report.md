
# SCENE-EXPORT-RESEARCH-1: the White Dragon Temple (stage 200) to glTF and back (037 B64)

Summary:
- Stage 200 is the White Dragon Temple. The stage list's record 200 has message index 1, and `stage_list.gmd` names message 1 "The White Dragon Temple". The whole city is one layout split (`st0200_00m00n`) over room `lb000`, so the trial exports all of it.
- `model export` exported 169 models: 86 scenery and 83 objects. One script assembled them into `target/explorer-samples/scene-st0200/scene-st0200.glb` (582 MB) with four layers: collision, navigation, lights and NPC marks.
  - Blender headless imports it. Scenery, objects, collision and navigation share one frame: the median ground distance under 388 placed objects is 0.082 m, and the placement checks show a position error of 0.
  - The top-down render of scenery plus objects is right once the 2 skinned objects are left out; they explode through B63's inverse bind matrices. The perspective render is still wrong.
- Byte for byte today:
  - `pack` of both stage archives;
  - `import` of 51 layout, scheduler, collision, zone and occluder documents;
  - 4 terrain models through `model import`.
  - Moving an object changes 2 bytes.
  - Two edits pass silently: `check` accepts an added layout record whose `need_nums` count was not raised, and a moved collision vertex with a stale BVH.
- The explorer cannot read the hub (rStageInfo), the object catalogue (rOmParam), the stage list or the navigation mesh, and the scheduler's values stay as bytes. A placed object reaches its model through rOmParam's `u64` id, `0x58a15856<<32 | jamcrc(path)`, which is NPC-EXPORT-PREP-1's `ResourceKey::Id`. All 83 ids match an entry, measured.
- The cut is five CLI packages: STAGE-READERS-1, STAGE-RESOLVE-1 (on RESOLVE-1), COLLISION-GLTF-1 (export half), STAGE-EXPORT-1, then STAGE-IMPORT-1 (not ready). Drafts are beside the report. The 2D map is out of scope, per the user's ruling.

## 1. The stage tree for stage 200

**How the stage number was found:**
- Data: `base/scr/stage_list.slt` (371 records). Record StageNo 200 has MessageId 1 and type STAGE_TYPE_LOBBY. This record is read through ddon-extractor's JSON (`D:/ddon-data-s2/client/02030004/base/scr/stage_list.slt.json`), because the explorer has no rStageList reader.
- The name: message 1 of `ui/00_message/common/stage_list.gmd`, from the explorer's own `export --to json`, is "The White Dragon Temple".

**Archives:**
- `stage/st0200/st0200.arc`: 786 entries;
- `stage/st0200/lot/st0200_00m00n.arc`: 39 entries.

Extracted to `target/scratch/scene-export-research-1/arc/`. Below, **(read)** means the explorer reads the file today and **(NO)** means it does not.

**`scr\st0200\etc\st0200.sti`** (rStageInfo, version 81, 1,159 bytes) **(NO; decoded through ddon-extractor's JSON)**. It holds 24 references, each a class and a path. The edge's field name comes first in each entry:

- **SchedulerModel** → `scr\lb\lb000\sdl\lb000_m00` (rScheduler) **(read, but values kept as an offset byte block)**.
  - It holds 925 tracks and 90 units. `sdl_probe.py` measured the PC layout: a header of 0x18 bytes, then 32-byte tracks; a resource value is a `meta_data` offset to a `u32` DTI id followed by the path.
  - Edge: the unit's `mpModel` track, of type RESOURCE, DTI 0x58a15856 (rModel). 86 models, every unit with no transform (vertices in stage space):
    - 74 `lb000_00_mdNN` (unit DTI 0x1ed52eb1; `md30` is 0x131980d4, with `mNightColor`);
    - 3 water `w00`/`w01`/`w03` (DTI 0x5fbf562b, with explicit `mPos` 0 and `mScale` 1);
    - 9 shadow proxies `lb000_00_shadow00`-`08`, which are units like the scenery.
  - The models are rModel + rMaterial (`.mod`/`.mrl`) **(read)**.
  - 3 `SkyGrass` units (DTI 0x72199a12) point through `mpGrass` to `model\grass\lb000_0N.grs` (rGrass) **(NO)**.
- **SchedulerStageLightSchdl** → `lb000_l00` **(read, bytes)**: 129 units.
  - 99 BlinkPointLight, 19 DayNightPointLight (on/off hours, night colour), 5 PointLightExt, and 5 SpotLightExt (`mDir`, `mCone`, `mSpread`).
  - Each has `mPos`, a colour, and `mStart`/`mEnd` ranges.
  - 1 Shadow system unit.
- **The other schedulers:**
  - SchedulerEffectSchdl → `effect\sdl\li\s_li_cm`: InfiniteLight plus an `mpEnvCubeTexture` unit;
  - SchedulerLanternSchdl → `s_la_cm`: 1 system unit;
  - SchedulerFilter → `lb000_f00`: 1 track, empty;
  - the sky's `scr\sky\st_model_sdl`: 10 units (filters and lights);
  - sky models: `sky_cloudy`, `sky_fineday`, `star_all`.
- **Collision** (rCollision) **(read)**:
  - CollisionScrSbc0/1 → `lb000_00_h00` (3,216 vertices, 4,418 triangles) and `h01` (7,375 / 9,782);
  - CollisionEffSbc0/1 → `lb000_00_e00` (14,826 / 22,021) and `e01` (9,530 / 12,867);
  - a triangle's `vert_index` is relative to its part's `vertex_index`: 4,418 of 4,418 triangles in `h00`, against 74 for absolute indices.
- **NavigationMeshNaviMesh** → `lb000_nav` (rNavigationMesh) **(NO; ddon-extractor's JSON)**: 3,817 vertices and 5,370 polygons.
- **OccluderExOCC** → `lb000_occ00.oce` (rOccluderEx) **(read)**, which names 8 `lb000_occ00_N.occ` (rOccluder) **(NO)**.
- **Zones** (rZone, 8 files) **(read)**:
  - ZoneList[0]: `effect\zon\st\c_st0200_00`;
  - ZoneIndoorScr: `lb000_indoor00`;
  - ZoneUnitCtrl[0..2]: `lb000_om00`, `lb000_light00`, `lb000_scr00`;
  - SoundZone[0..2]: `occ_`, `seg_`, `tri_st0200`.
- **Weather and sky:**
  - WeatherStageInfo → `scr\sky\w_st_def.wsi` (rWeatherStageInfo) **(NO)**;
  - WeatherParamInfoTbl → `w_param_def` **(read)**;
  - WeatherParamEfcInfo → `effect\wep\w_sky_0200` **(in the schema)**;
  - `st_all_sky_F.sky` (rSky) **(NO)**;
  - 3 `.wtf` files (rWeatherFogInfo) **(read)**.
- **The rest:**
  - StartPos → `st0200.stp` **(read)**;
  - CameraParamListEvt **(read)**;
  - EffectProvider → `p_st0200_00` **(read)**;
  - LocationData → `st0200.lcd` **(NO)**;
  - SoundAreaInfo → `st0200.sar` **(NO)**.

**The layouts:** 39 `.lot` files (rLayout) **(read)**, 648 records (`layout_probe.py`):
- 10 `_s` files: 374 Om;
- 15 `_p` files: 193 Om, 18 OmWarp, 6 OmBoard, 4 OmText;
- 14 `_n` files: 53 Npc;
- no `_e` or `_t` files.

Each record's `coord` holds a name, a unit id, a position (cm), an angle (radians) and a scale. 80 records have a non-zero x or z angle; no scale differs from 1. The positions span x -14,319 to 11,033, y 0 to 14,691, and z -15,675 to 22,092. The 595 object records name 88 units, and the name is "om" followed by the unit id in 595 of 595.

**From a placed object to its model** (`omparam_probe.py`, measured):
- **The chain:** `coord.unit_id` → rOmParam `mOmID` in `game_common/obj/om/pmparam.omp` (1,943 records of 351 bytes; the `base` copy is identical by `cmp`) **(NO)** → `mrModel` (`u64`) = `0x58a15856<<32 | jamcrc(path without extension)` → an entry of `om/om<id>.arc`.
- **The result:** 83 of 83 non-zero ids hash to an entry. A rule based on the file name fails on 3: `om502580` → `om502580_00.mod`, `om502581` → `om502581_00.mod`, `om502612` → `om522612.mod`.
- **5 units have `mrModel` 0:**
  - `om511150`, `om511158`, `om522570`, `om522590` have only an `mrObjCollision` (`.col`), resolved by the same hash;
  - `om511151` has neither and no archive;
  - together they hold 161 records; `om522590` alone has 140.

**Textures:** 1 unresolved over the 169 exports: `scr\sky\DDCube4_CM`, named by `lb000_00_w03.mrl` ("no scr\sky\DDCube4_CM.tex under the texture root").

**The explorer, file by file:**
- **Classes with no reader, met on this stage:** rStageInfo, rStageList, rOmParam, rNavigationMesh, rLocationData, rOccluder, rGrass, rSky, rWeatherStageInfo, rSoundAreaInfo, rLayoutGroupParamList (`.gpl`).
- **Read, but only as bytes:** rScheduler's values.

## 2. The trial export

**Commands** (scripts in `specs/037-client-explorer/research/scripts/scene-export-research-1/`):
1. `extract` of the two stage archives, plus 87 `om/<unit>.arc`. `om511151.arc` does not exist.
2. `export --to json` of the stage folders.
3. `sdl_probe.py` and `layout_probe.py`.
4. `export_models.py`: 169 calls of `model export --effect … --mrl <same stem>.mrl`, each exiting 0. The output is 5.1 GB of `.glb` files plus per-model PNGs. The manifest is `target/explorer-samples/scene-st0200/manifest.json`.
5. `assemble_scene.py` in Blender 5.3 headless:
   - 77 scenery models at identity;
   - 9 shadow proxies hidden;
   - 434 object placements as linked copies (Euler XYZ in MT space, then (x, y, z) → (x, -z, y));
   - 53 NPC marks;
   - 4 collision meshes (49,088 triangles);
   - the navigation mesh;
   - 123 point and 5 spot lights;
   - 161 records unplaced: units with no model;
   - images deduplicated by content: 342 kept, 2,191 duplicates removed;
   - root scale 0.01 to metres.
6. `render_scene.py`: a fresh import plus the checks. The log is `target/explorer-samples/scene-st0200/render.log`.

**Renders** (`target/explorer-samples/scene-st0200/renders/`):

| Render | Verdict |
|---|---|
| `top-scenery.png` | **Right:** the temple's cross plan, the round central hall, the town to the south, the bridges; matches the collision |
| `top-noskin.png` (scenery + objects, the 2 skinned objects left out) | **Right:** objects stand in the plazas and streets |
| `top-collision.png` | **Right:** the same plan; scenery `_h` meshes red, effect `_e` blue (the `_e` meshes are wider and enclose the rock) |
| `top-navigation.png` | **Right:** the walkable graph, the same plan |
| `top.png`, `top-objects.png` | **Wrong:** `om502620` and `om522120` (34 meshes, the only skinned models, 2 joints each) explode to as much as 28 km |
| `persp.png` | **Wrong:** the camera sits inside geometry and the frame is dark (placement not fixed in the box) |

On the exploding objects: removing the armature modifier in the assembly did not help, because the export writes the skin and the re-import applies it. This is B63's inverse-bind-matrix fault. Textures render dark everywhere, as in B63's unexplained dark render.

**Checks:**
- **Bounds in metres:**
  - collision: x -154.8 to 185.0, y -271.2 to 182.0, z 24.8 to 237.6;
  - navigation: inside the collision;
  - scenery: up to 10 km, from backdrops measured with `glb_bounds.py`. `lb000_00_w01` is 1,000,000 cm wide, `md05` 357,990 cm, `w00` 268,750 cm.
  - 32 meshes more than twice the collision's width were left out of the renders.
- **Ground:** 388 objects have ground below. Median 0.082 m, 90th percentile 4.52 m, maximum 15.7 m. 172 are more than 0.5 m above ground or have none below: props in `_s10`, `om5000xx`, plausibly on walls and roofs.
- **Placement:**

  | Record | Position error | `angle.y` | Node z rotation |
  |---|---|---|---|
  | `om502620` p01#0 | 0.0000 m | 0.4745 | 0.4745 |
  | `om508133` s03#6 | 0.0000 m | 3.0929 | 3.0929 |
  | `om502610` s12#0 | 0.0000 m | 0 | 0 |

  The other two sampled records are `om522590`, which has no model.
- **World-space object models:** 4 object models (`om522110`-`om522113`) are modelled in stage space; their y is around 12,000 cm.

## 3. The way back

`way_back.sh`; log at `target/scratch/scene-export-research-1/way_back.log`.

| Edit | Command | Result |
|---|---|---|
| none | `pack` of `st0200.arc` (786 entries) and `st0200_00m00n.arc` (39) | **byte for byte** (`cmp`) |
| none | `import` of 51 documents (39 rLayout, 3 rScheduler, 4 rCollision, 4 rZone, 1 rOccluderEx) | **51 of 51 identical** |
| move an object (`s00` record 0, x + 100) | `check`, `import`, `replace` | 2 bytes at 0xa1; the replaced entry reads back as written |
| add an object, `need_nums` raised | `check`, `import` | 5,500 → 5,600 bytes; 1 byte changes at 0x14 and 1 at 0x60 |
| add an object, `need_nums` **not** raised | `check` | **accepted**, although `rLayout::load` sizes its buffer from these counts |
| terrain model `md00`, `md30`, `w00`, `shadow00` | `model export` → `model import` | **byte for byte** |
| collision vertex 0 y + 1000 | `check`, `import` | accepted; 2 bytes change, the BVH and part boxes stay stale (B38) |

**Not possible today:**
- **New scenery:** no writer for scheduler tracks and metadata.
- **A new object kind:** no rOmParam reader or writer, and a new om archive is needed.
- **Navigation edits:** no reader.
- **NPCs:** NPC-EXPORT-1's.

## 4. The cut

All drafts are in `specs/037-client-explorer/research/scene-export-research-1/`.

| # | Package | After | First measurable step | Acceptance (each includes Blender headless) |
|---|---|---|---|---|
| S1 | STAGE-READERS-1 (`brief-draft-stage-readers-1.md`, ready) | CRATES-1 | Counts per class: rStageInfo 293 files, rOmParam 2, rStageList 1, rNavigationMesh; plus the scheduler accessor | Byte for byte over every file; the scheduler accessor gives the 86 paths |
| S2 | STAGE-RESOLVE-1 (`brief-draft-stage-resolve-1.md`) | RESOLVE-1 (P2), S1 | The tree's statuses over 293 stages through the index | `stage deps 200` as in §1; the 5 model-less units without a model edge; 53 NPC NotApplied |
| S3 | COLLISION-GLTF-1, export half (`brief-draft-collision-gltf-1.md`, B47) | MODEL-IBM-1 | Index and part counts over every `.sbc` | The 4 st0200 meshes import inside the measured bounds; validator clean |
| S4 | STAGE-EXPORT-1 (`brief-draft-stage-export-1.md`) | S2, S3, P1 | Distinct images by hash, model and placement counts | Validator clean; `render_scene.py` median ≤ 0.1 m, placement error 0; completeness lists only the named NotApplied |
| S5 | STAGE-IMPORT-1 (`brief-draft-stage-import-1.md`, NOT READY) | S4; step 1 (`need_nums` derived) can land first | `need_nums` = records per kind over 13,648 files | Byte for byte with no edit; move, add and remove each change only their records |

**Shared with NPC-EXPORT-1 / RESOLVE-1:**
- `ResourceKey::Id`: rOmParam's `cResPath` is the same `u64` as the weapon table's;
- `Node`, `Edge`, `Status`, the completeness lines, and `--strict` (D3 applies).

**Shared with TEXTURE-RESOLVE-1's index:** the om archives and the split `lot` archives are found by the id key (A1), not by archive names.

**Terrain specifics** are folded into S4: backdrops, water, shadow proxies (M5's data marker), and grass, sky and weather as NotApplied.

**Larger stages** need a later package (STAGE-GRID-1): rStageCustom/Parts (159 stages) and rStageJoint (8 fields).

## 5. What I am least sure of

1. **The Euler order of `angle`.** XYZ was assumed; only the yaw is checked (3 records), and 80 records have pitch or roll.
2. **The archive a unit loads from.** `om/<name>.arc` was assumed; rOmParam's `mArcTagID` may decide it.
3. **The skinned explosion as B63 alone.** Not re-checked after MODEL-IBM-1.
4. **The backdrops.** `md05` and the water planes are called backdrops by size only; a data rule is needed.
5. **The shadow proxies,** marked only by name here (M5).
6. **`DDCube4_CM` as run-time only.**
7. **The light intensity mapping,** an arbitrary display choice in the trial.
8. **The meaning of the `_e` (effect) collision meshes.**

**A side bug:** with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`, `model export` looks for `D:/DDON_02030004\usershader/DDOShaderPackage.mfx` and fails. The file is in `nativePC/usershader/`, so the trial passed `--effect` by hand.

## Files

- Drafts:
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scene-export-research-1/brief-draft-stage-readers-1.md`
  - `.../brief-draft-stage-resolve-1.md`
  - `.../brief-draft-collision-gltf-1.md`
  - `.../brief-draft-stage-export-1.md`
  - `.../brief-draft-stage-import-1.md`
- Scripts, in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/scene-export-research-1/`: `sdl_probe.py`, `layout_probe.py`, `omparam_probe.py`, `export_models.py`, `assemble_scene.py`, `render_scene.py`, `glb_bounds.py`, `way_back.sh`, `edit_layout.py`, `bytediff.py`.
- Outputs:
  - `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/scene-st0200/`: `scene-st0200.glb`, `models/`, `manifest.json`, `renders/`, `assemble.log`, `render.log`. 5.1 GB of model exports; the coordinator may trim them.
  - `C:/ddon-dwarf-reconstructor-rust/target/scratch/scene-export-research-1/`: the archives, the documents and `way_back.log`.

No git state, code or client folder was changed, and no model was called.
