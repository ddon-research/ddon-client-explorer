# plan-STAGE-2 (037 B2159, B2148): handoff

Implementer, 2026-12-04, 18:19 to 20:25 (WEST, by `date`).
- Lane: `D:/ddon-client-explorer-wt/model-vertex-1`, branch `stage-2`, from explorer main 1f0ea09.
- Commits, all signed (`G`), nothing pushed:
  - `a7bed0a`: the group-offset rule, the scene-mesh check, Blender's step rounding, the glTF scenes with no nodes, the rows;
  - `e82d0f2`: the README's Blender lines for a stage scene;
  - `81cd496`: explorer main 63b737c (render-0, enrich-4) merged in, with no conflict;
  - `cebf438`: explorer main 70627b9 (toc-1) merged in, one conflict resolved in `lib.rs`.
- Build target: the lane's own `target/` on D, no `CARGO_TARGET_DIR`.
- Scripts and logs cited here: `scripts/` and `scripts/out/` beside this file.

## B2159: stage step 3 through Blender 5.3

The loop (`scripts/blender_loop.py`), on stage 200 exported by the tip:
1. `stage export 200` (35 s warm).
2. Blender 5.3 `-b`: import `st0200.gltf`, move `om500011` (record 0 of `st0200_00m00n_s00`) +100 cm on x, move vertex 0 of `lb000_00_md00/primitive_0` +10 on x, export the scene over itself (glTF Separate, Custom Properties, Attributes, Tangents, Include All Bone Influences, no images), then export the 57 objects of `lb000_00_md00` alone (Selected Objects) over the model's own `lb000_00_md00.gltf`.
3. `stage import`, `mod build`, `mod check`.

**The result on the tip** (`scripts/out/stage-import-blender-part.txt`, `mod-build.txt`, `mod-check.txt`):

| Step | Result | Seconds |
|---|---|---|
| Blender import | 7,263 objects | 181 to 304 |
| Blender export, scene | `st0200.gltf` and one 145 MB `st0200.bin` | 42 to 48 |
| Blender export, the model's objects | `lb000_00_md00.gltf` | 0.7 to 1.7 |
| `stage import` | `moved records 0 (mPosition)`; `model … lb000_00_md00.mod edited`; 17 layouts unchanged byte for byte; 2 files | 2.0 |
| `mod build` | 2 archives, 2 files | 4.4 |
| `mod check` | exit 0 | 4.8 |

**The distances `mod check` printed:**
- the layout `st0200_00m00n_s00.lot`: `identical`;
- the model `lb000_00_md00.mod`: 57 primitives, 75,768 vertices (Blender splits vertices: 69,593 before), **largest position distance 0.0000 cm** (tolerance 0.01);
- the other entries: 38 of 38 and 785 of 785 unchanged byte for byte.

**What Blender changes, and what the tip does about each:**

| Blender's change | Measured | The tip |
|---|---|---|
| It includes only the default glTF scene (scenery) in the view layer and **excludes** the other layers' collections (`scripts/out/blender-layers-probe.txt`). An excluded object's world matrix is not evaluated, so its move is not written: runs 1 and 2 moved `om500011` and the exported node kept its place. | The move lost, silently, in two runs | README: tick each layer collection in the Outliner before editing. The loop includes them as that tick does. Not detectable from the document. |
| It writes a place through its parent's matrix (the layer root's 0.01 scale), rounding 8 of 434 translations by one `f32` step (0.00195 cm, past 16,384 cm), over the import's 0.001 cm tolerance: 7 records in 5 layouts came back "moved" (`scripts/out/compare-nodes-run1.txt`, `stage-import-run1.txt`). | 8 nodes, 1 step each; rotations within 3.2e-7 | Fixed: a translation within the larger of 0.001 cm and four `f32` steps of the position is the record's (`place.rs`). On the loop: 0 spurious moves. |
| It writes every mesh into its own buffer and leaves the models' own files alone, so a mesh edited in the scene was lost silently: the scene held the moved vertex (`scripts/out/scene-mesh-run1.txt`: 1 position in each set only) and `stage import` wrote no model. | The edit lost | Refused by name: `stage import` sets each primitive node's mesh read from a buffer of the scene's own beside the model's own document (`scene_meshes.rs`). The refusal names the route that carries the edit, exporting the model's objects alone over its own document; that route is the loop above. On a scene with only the scene edit: 1 finding, for `lb000_00_md00` primitive 0, and no other (`scripts/out/stage-import-scene-only.txt`). |
| A skinned primitive's vertices come back in its armature's space (`om502620`: all 1,002 positions differ with nothing edited, `scripts/out/scene-mesh-om502620.txt`). | 5 false findings in 2 skinned models before the fix | A skinned primitive is not compared; the README says so. |
| It writes a glTF scene with no `nodes` for each scene it holds nothing of. The `gltf` crate required `nodes`, so `stage import` and `mod build`'s model import refused Blender's documents. | `missing field nodes` | Fixed: `gltf_read::from_slice` reads such a document again with an empty `nodes` (model import, model distance, the scene check). |
| Custom Properties are off by default; without them each node loses its record. | By the operator's defaults | The "new object" refusal now names Custom Properties. |

## B2148: the group offset

**The counts** (`scripts/group_census.py`, `scripts/lot_census.py` over `D:/ddon-data-s2/client/02030004`; `scripts/out/group_census.txt`, `lot_census.txt`):
- 2,054 group lists (`.gpl`), 10,412 groups: **0** set `mIsParts` in the file.
- 922 of those lists are parts lists (`scr\pd\pdNNN\etc\pdNNN_AA_s` 754, `_p` 168), held in 153 stages' own archives.
- Layouts: 12,379 in the stages' `lot` archives, which `stage export` places, **0** of them under `scr\pd\`. The 574 parts layouts (7,247 records, `pd000` to `pd011`) are all in `stage/pdNNN/` archives, which no stage export places.
- So the stage export places **0 records under a group offset**, over every season 2 stage. Stage 200: 0 parts layouts (`parts_layouts: []`).

**The rule** (decompiled `.elf.c` of the PS4 ELF, 02020005, corroborating):
- `cGroupParam::load` reads no `mPartsOffset`; the constructor (0x696190) sets it to zero; `cGroupParam::copy` copies it. A stage's own groups therefore add zero, whatever their bit.
- `cPartsGroupList::init` (0x42DF20) is the only code that sets `mIsParts` and a non-zero offset. It loads the parts list `scr\pd\pd%03d\etc\pd%03d_%02d%s`, and on each group sets `mPartsOffset = this->mOffset` and `mDataCommon |= 0x10000000`.
- `uStagePartsCtrl::uStageCustomCtrlSetup` sets `mOffset = (0, idx · rStageCustomParts[+0x7c], area depth · mParam.mDelta)`. The area depth comes from `cStageCtrl::getArea`, known only when the stage is built.
- `sSetManager::createLotPartsSub` loads those groups' layouts as `scr\pd\pd%03d\etc\pd%03d_%02dm00n%s%02d`: the parts layouts. A stage's own groups load `scr\st%04d\etc\st%04d_%02dm%02dn%s%02d`.
- So a layout file belongs to a parts group exactly when its path is under `scr\pd\`.

**What the tip does:**
- The whole-stage refusal is lifted. `groups.rs` reads no `.gpl`: the export names each placed layout under `scr\pd\` (`parts_layouts` in the stage sidecar, replacing `parts_offset_groups`) with a `not-applied group offset` line.
- The import refuses a move only in such a layout, by name.
- The offset the export applies to every layout it places is zero, by the rule; a parts layout's offset has no file value to apply.

**Rows** (`tests/stage_import.rs`, 18 rows, 1.1 s):
- `a_moved_object_changes_its_record_alone::moved_where_a_group_sets_is_parts`: the old refusal's fixture (a `.gpl` group with `IS_PARTS | 5`); the move now builds, checks `identical`, and changes `mPosition` alone.
- `an_edit_a_mod_cannot_carry_is_refused_by_name::a_move_under_a_group_offset`: the layout at `scr\pd\pd001\etc\pd001_00m00n_s00`; refused, `a parts layout`.
- `a_mesh_edited_in_the_scene`, and `an_unedited_scene_gives_each_layout_back_byte_for_byte::its_meshes_written_again_unchanged`: the scenery's meshes moved into a buffer of the scene's own (with a scene with no `nodes`), edited by 2 or unchanged.
- `a_place_within_its_tolerance_leaves_its_layout_unchanged`: 0.0005 cm at x = 100, and 0.002 cm (one step) at x = 20,000.
- `an_edited_scenery_mesh_builds_and_checks_by_its_distance` now also carries a scene with no `nodes` in the model's document.

**Planted mutations**, run once and reverted (`scripts/out/plants-1.txt`, `plants-2.txt`):
- `POSITION_STEPS` 4 to 0, `!= own` to `== own`, and `contains` to `!contains`, together: 8 rows failed. The step row; the scene-mesh rows; the parts-layout row and every move.
- `gltf_read` not retrying: the 3 rows with a scene with no `nodes` failed.

## The mod route

- **Before:** 22 of 24 on explorer main 1f0ea09 (stage step 2 counted on trust, step 3 not counted).
- **Stage step 3 (edit and write back from Blender): works.** A move and a mesh edit made in Blender 5.3 reach the mod, with the README's three Blender lines (tick the layers, Custom Properties on, the model's objects exported over its own document). `mod check`: layout `identical`, mesh 0.0000 cm. A mesh edit by the other route is refused by name.
- **Stage step 2: proven.** The group offset is counted and its rule applied: 0 placed records take an offset, and a parts layout's move is refused by name.
- **After: 23 of 24.**

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Rows, `stage_import` | 18 pass | 1.1 (60 with the rebuild) |
| clippy `-p ddon-cli --all-targets -D warnings` | clean | |
| `cargo xtask conformance stage stage_deps model` on a7bed0a (`scripts/out/conformance.txt`) | 17 pass, 3 ignored (milestone) | 113 (313 with the rebuild) |
| The Blender loop | as above | about 260: Blender 230, the explorer 11 |
| Explorer `cargo xtask check` on 81cd496 | exit 0 | 651 |
| Explorer `cargo xtask check` on cebf438, after main 70627b9 (toc-1) came in (`scripts/out/xtask-check-cebf438.txt`) | exit 0: lint 79, deny 8, coverage 378; ddon-cli 85.0%, ddon-client 90.9%, workspace 88.3% | 611 |

`git merge-tree --write-tree main HEAD` in the lane gives `fca31191b815501f26b676898f068274f7a224c6`, with no conflict (main 70627b9). The second merge of main (`cebf438`) resolved one conflict in `crates/ddon-cli/src/lib.rs` (`mod gltf_read;` beside toc-1's `mod index;`); the rows and clippy passed after it.

## For the coordinator

**Disk:** D at 94 GB free at the start, 76 GB at the end (the lane's release and coverage builds); C at 171 GB.

**Leftovers to clear** in this agent worktree's `target/scratch/stage-2/`:
- `export/`: the stage 200 export, about 5 GB, holding Blender's scene;
- `blender-run3/`, `debug/`: Blender's scene and a probe's export (145 MB each);
- `mod/`, `mod-scene-only/`, `built/`: the mod and its two built archives;
- `explorer-main.exe`, `explorer-tip.exe` and the scratch scripts.

**Open (none moves the count past 23):**
- **Stage step 3 without the Outliner tick.** The export could write the five layers as one glTF scene of five root nodes, so Blender includes them all. That changes the export's documented layout (each layer a scene); proposed, moves none.
- **A skinned object's mesh edited in the scene** is not detected. A comparison in the armature's space would detect it; moves none.
- **A parts layout's offset**: the export draws parts layouts only if a stage's `lot` folder holds one, which none does on this client.
