# plan-STAGE-IMPORT-1 (037 B82): handoff

Implementer, 2026-12-04, about 16:37 to 18:30 (WEST, by `date`).
- Lane: `D:/ddon-client-explorer-wt/model-vertex-1`, branch `stage-import-1`.
- Commits:
  - `8f18042`: the import, LAYOUT-CHECK-1, the rows;
  - `517821d`: the group-offset refusal;
  - `423bd37`: explorer main 819641f merged in, with no conflict.
  - All three are signed (`G`). Nothing was pushed.
- Build target: `target/explorer-target` in this agent worktree.

## Result

**The import's shape:** `stage import <scene.gltf> --client <rom> --client-build <build> --out <mod>`.
- It takes the scene `stage export` wrote and writes a mod folder: `mod.json` and the edited files.
- `mod build` and `mod check` then take that folder unchanged.
- This is the shape of `mod diff`: `--client-build`, and a mod folder as the output.

**What `stage export` writes now:** `st<NNNN>.ddon-stage.json` beside the scene. It names:
- each layout whose records the objects layer places, with the `mID`s it places;
- each file drawn, with its archive, entry and base SHA-256, and the SHA-256 of the `.gltf` and `.bin` the export wrote;
- each layout group whose objects take `mPartsOffset`.

**Step 1, a moved placement:**
- Each instance node of the `st<NNNN> objects` layer names its record through `extras.file` and `extras.id`. Its `matrix`, or its translation, rotation and scale, is set beside the record's `T · Ry · Rx · Rz · S`.
- A record whose matrix is unchanged is left alone.
- Otherwise each of `mPosition`, `mAngle` and `mScale` that changed past its tolerance is written from the matrix, and the others keep their bytes. The tolerances are 0.001 cm, 1e-5 per rotation-matrix element, and 1e-5 relative.
- The angles come back through `to_euler(YXZ)`, the inverse of the export's order.
- A layout no node changes is written in memory and must give its entry's bytes back.

**Step 2, an edited mesh:** a scenery or object model whose `.gltf` or `.bin` hash differs from the sidecar's goes into the mod with its sidecar (`<name>.ddon.json`). `mod build` imports it as `model import` does.

**Step 3, refused by name (exit 1, nothing written):**
- a node naming no record (a new object);
- a placed record with no node (a deleted one);
- one record placed by two nodes;
- an edited collision file;
- a client entry that is not the one exported from;
- a record moved in a stage with an `mIsParts` group.
  - The export does not apply that group offset. It now prints a `not-applied … group offset` line for each such group.
  - The refusal covers the whole stage: it does not decide which group a layout file belongs to, because I found no cited rule for that mapping.
  - On stage 200 the stage's `.gpl` files list no such group (`parts_offset_groups: []`). The docs' census says `IsParts` is false in all 10,412 groups of the client.

**Step 4, LAYOUT-CHECK-1:**
- **A record past its reservation.** The new domain rule is `SetInfos::reservation_overruns` (`stage_layout/reserve.rs`).
  - It takes the kind-to-slot map from `rLayout::load`'s `SET_INFO_ALLOC`, as the class pages give it: slots 0 to 20 sized, and six kinds with no slot.
  - It reaches the CLI through one hook, `ClassInfo::findings`, so the CLI holds no class names.
  - `check` refuses a document with an overrun: `records[i]: N cSetInfoX records, past the R mSetInfoNeedNums[s] reserves; raise mSetInfoNeedNums[s] to N`. `mod check`'s read-back refuses the same.
- **A reference to a missing file** (`modding/references.rs`).
  - `mod check` takes the references the built entry names that the client's entry does not (`deps::references`).
  - Only when there are such references does it open the client. It then walks each one's tree and names every absent or unreadable node.
  - Example: `it names obj\om\pmparam.omp #4 (object 4): absent from the records of obj\om\pmparam.omp`.
- On stage 200's built archives the read-back found no finding: 39 of 39 entries of `st0200_00m00n.arc` and 786 of 786 of `st0200.arc`. The 13,648-file census of the draft brief was not run.

**Step 5, the rows** (all through `run`). Each file passed when run alone, in 0.07 to 0.6 s.

| File | Rows |
|---|---|
| `tests/stage_import.rs`, 13 rows | <ul><li>an unedited round trip, byte for byte, and a mod of 0 files;</li><li>a move by translation, a turn and a scale: each is built and checked, its record changes only the field moved, and every other record is equal;</li><li>an edited scenery mesh, which builds, and `mod check` prints its distance;</li><li>the 5 refusals of step 3;</li><li>three `mod check` rows on a layout edited by hand: a moved record passes, a unit with no record and a fifth `cSetInfoOm` past 4 reserved are each one finding</li></ul> |
| `tests/check.rs`, 5 rows | none reserved, within, at, one past the reservation, and a kind with no slot |

**Planted mutations**, each run once and reverted:
- `<=` to `<` in the reservation bound fails the "at" and "one past" rows;
- inverting the `is_parts` filter fails the group-offset row.

**The fixture change:** `tests/stage_client/mod.rs` now reserves the layout it writes (`need_nums[1] = 1`, `[3] = 4`). Before, it reserved 0 for its own records, and the new check refused them.

## Step 6: the real loop on stage 200 (tip 423bd37, release build)

| Step | Result | Seconds |
|---|---|---|
| `stage export 200` | exit 0; the same layers and the same completeness line as STAGE-EXPORT-1 | 43 (283 on the first, cold run) |
| `stage import`, unedited | 18 of 18 layouts `unchanged byte for byte`; 0 files | 1.2 |
| `scripts/edit_scene.py` | `om500011` (record 0 of `st0200_00m00n_s00`) moved +100 cm on x; vertex 0 of `lb000_00_md00` moved +10 on x in its `.bin` | 3 |
| `stage import`, edited | `moved records 0 (mPosition)`, `model … lb000_00_md00.mod edited`, 2 files | 0.5 |
| `mod build` | 2 archives, 2 files | 1.9 |
| `mod check` | exit 0 | 3.8 |

**What `mod check` printed:**
- the layout `st0200_00m00n_s00.lot`: `identical` to the edited document;
- the model `lb000_00_md00.mod`: 57 primitives, 69,593 vertices, **largest position distance 0.0000 cm** (tolerance 0.01);
- each archive's other entries: 38 of 38 and 785 of 785 unchanged byte for byte.

The logs are in `scripts/out/`.

## The mod route

**Before:** 17 of 24 (explorer main 667a841).

**Stage, step 4 (import): works.** One command turns the edited scene into a mod. An unedited scene gives every layout back byte for byte, and each unsupported edit is refused by name.

**Stage, step 5 (`mod build`): works.** The mod builds both archives unchanged.

**Stage, step 6 (proof): works.** `mod check` prints the layout `identical` and the mesh at 0.0000 cm, and every other entry unchanged.

**Stage, step 3 (edit and write back from Blender): not counted.**
- The edit was a script on the export's glTF, as the brief's loop asks; Blender did not run.
- From the code, a Blender re-export of the scene should carry moves: the import reads TRS nodes, and the extras survive with "Include custom properties".
- It should not carry a mesh edit: Blender writes its own buffer, while the import reads each part's own `.gltf`/`.bin`.
- Neither was measured.

**After: 20 of 24.**

## Gates (seconds)

| Gate | Result | Seconds |
|---|---|---|
| Rows (`stage_import` 13, `check` 24, `mod_check` 18, `stage_export` 7, `stage_deps` 5) | all pass | under 1 each |
| clippy `-p ddon-cli -p ddon-client --all-targets -D warnings` | clean | |
| `xtask conformance stage stage_deps model` on 8f18042 (run beside the export) | 17 pass, 3 ignored (milestone) | 425 |
| `xtask conformance stage stage_deps model` on 423bd37 (`scripts/out/conformance.txt`) | 17 pass, 3 ignored (milestone) | 167 |
| The real loop | as above | about 50 warm |
| Explorer `xtask check` on 423bd37 | exit 0; lint 88, deny 7, coverage 284; ddon-cli 84.8%, ddon-client 90.9%, workspace 88.1% (`scripts/out/xtask-check.txt`) | 580 |

`git merge-tree --write-tree main HEAD` in the lane gives `d1aad1beb5bf0cc8323320d760e2daf01eaac74e`, with no conflict (main 819641f).

## For the coordinator

**Disk:** C at 105 GB free at the end (109 GB at the start).

**Leftovers to clear** in this worktree's `target/scratch/stage-import-1/`:
- `export/`: the stage 200 export, about 5 GB, edited by the script;
- `mod/`, `mod-unedited/` and `built/`: the mod and its two built archives;
- the scratch edit scripts.

Also clear the build target `target/explorer-target`.

**Open (none moves the route's count past step 3):**
- **Blender for step 3.** Re-export the scene from Blender 5.3 and import it.
  - For a mesh edit made in Blender, the import would need to read the meshes from the scene's own buffer, or the user exports each part.
- **The group-to-layout mapping.** It would narrow the group-offset refusal from the stage to the group. That needs `rLayout::filePath2LayoutID`'s rule cited.
- **The reservation census.** It is the draft LAYOUT-CHECK-1's census over the 13,648 `.lot` files, a milestone conformance row.
- **The collision staleness check** (`collision/bounds.rs`). It is in the draft LAYOUT-CHECK-1 and not in this brief. Here an edited collision file is refused at import instead.

**No `receipt` ledger:** the gates are the explorer lane's, listed above, as in STAGE-EXPORT-1's handoff.
