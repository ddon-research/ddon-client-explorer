Slots: none.

# Brief: plan-SKINNED-BOUNDS-1: an edited skinned model's per-joint boundaries and joint radii are recomputed on import (037 B2139)

Role: implementer, plan-SKINNED-BOUNDS-1. Backlog B2139 (037). Size S. Time box: 2 hours. At 1 hour 45, commit and end with a handoff.

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. B2139 is the character import cell's (step 4) last wall: **+1**.

SKINNED-BOUNDS-0 (report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/skinned-bounds-0/report.md`, read it) read the PS4 ELF and found:
- The client only **reads** `BOUNDARY_INFO` (`rModel::load` 0x11d7a80); nothing computes one from vertices.
- On a skinned primitive the stored boundary is used **only for the sort depth** of transparent "sort" primitives: its sphere centre, times the joint's world matrix (joint space; joint 255 is model space). Its aabb, obb and radius are never read on the skinned path.
- **Skinned culling** comes from each joint's world position plus `JOINT_INFO.radius` (`uModel::updateBoundary` 0xf2a610), which import does not compute again today. That is the real culling risk after an edit.
- No exact rule exists to infer: 0 of 295,956 match; the nearest form (the AABB of the stored positions · `mImat` over the vertices with any weight on the joint) is within 1e-3 in 94,238 of 295,956 (MODEL-IMPORT-FOLLOWUPS-1, `research/model-import-followups-1/measure.txt`).

**The route (b), a conservative recomputation**, which the client accepts given how it uses the values.

## Do

1. **Per-joint boundaries:** in `crates/ddon-cli/src/model/import/bounds.rs`, when an edit moves a skinned primitive's vertices past the stored extent, recompute the boundary of each joint other than 255 the way the rigid ones are done now:
   - the AABB of the primitive's positions · that joint's `mImat`, over the vertices with any weight on the joint;
   - a sphere at the box's middle with the farthest vertex's radius;
   - an identity OBB over the box.
   An unedited primitive keeps its stored bytes.
2. **Joint radii:** grow `JOINT_INFO.radius` so it covers each edited vertex's distance from the joints that weight it, in the same space `uModel::updateBoundary` uses (the report's answer 2). Never shrink a stored radius.
3. **Rows** (`crates/ddon-cli/tests/model_import.rs`, rstest, through public entries):
   - an edit moving a skinned vertex past its joint's stored boundary: the boundary and the joint radius both cover it;
   - an edit inside the stored extent: every boundary and radius byte for byte;
   - an unedited import: byte for byte.
4. **The real loop:** export a character model with skinned primitives to glTF, move one skinned vertex outward by a scripted edit, import it, and run `mod check` on the result. Say the distance it prints and which joint's radius grew.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/stage-readers-1` (MODEL-IMPORT-FOLLOWUPS-1's, merged). Start with `git -C D:/ddon-client-explorer-wt/stage-readers-1 switch -c skinned-bounds-1 main` (main is 7e043b0 or later).
- **Build:** set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/<your agent worktree>/target/explorer-target` for every cargo call in the lane, the xtask's `check` included. Stop and say so if C has under 100 GB free.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/skinned-bounds-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/skinned-bounds-1/` on your agent worktree's branch. No exported game file is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - ENEMY-EXPORT-1 (model-vertex-1): the NPC assembler and the `.dme` edges;
  - ENRICH-2 (montage-1): export's enrichment;
  - MOTION-RELAYOUT-2 (font-read-1): rMotionList and the conformance ratchet.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `cargo xtask conformance model model_gltf`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | measure it; say so past 300 |
| The xtask's `check` | about 600 to 750 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the boundaries and joint radii recomputed past the stored extent, with their rows;
- `mod check`'s distance on the real loop, and the grown joint;
- the mod route's line before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/skinned-bounds-1/handoff.md`, with each gate's seconds.
