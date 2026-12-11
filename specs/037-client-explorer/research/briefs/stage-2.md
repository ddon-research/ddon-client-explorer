Slots: none.

# Brief: plan-STAGE-2: stage step 3 through Blender, and the `.gpl` group offset applied (037 B2159, B2148)

Role: implementer, plan-STAGE-2. Backlog B2159 and B2148 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. It is 22 on explorer main 1f0ea09.
- STAGE-IMPORT-1 (handoff `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/stage-import-1/handoff.md`, read it) made stage steps 4 to 6 work. It edited the glTF by script, so **step 3 (edit and write back from Blender) is unmeasured: +1**.
- STAGE-EXPORT-1 does not apply the `.gpl` group offset (`mPartsOffset`, SCENE-EVIDENCE-1's rule 3). So STAGE-IMPORT-1 refuses any move in a stage that has an `mIsParts` group. That holds stage step 2 on trust (MOD-ROUTE-RECOUNT-1's ruling, `research/mod-route-recount-1/ruling.md`).

## Do

1. **B2159, step 3 in Blender:**
   - Export stage 200.
   - In Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b`), move one object and edit one scenery mesh by a Blender script, and export with the README's options.
   - Run `stage import`, `mod build` and `mod check`, and say the distances.
   - By the code, moves survive Blender but mesh edits may not, because the import reads each model's own files. Measure both. Fix what Blender's export changes, or refuse it by name with the option that avoids it, and add the README line.
2. **B2148, the group offset:**
   - Count the stages and placements under an `mIsParts` group, over the season 2 stages.
   - Find the rule that says which group a layout file belongs to, citing the reader code or SCENE-EVIDENCE-1.
   - Apply `mPartsOffset` in `stage export`, and its inverse in `stage import`, then lift the whole-stage refusal for the groups the rule covers.
   - Rows: a placement under a group offset round-trips, and a stage with an uncovered group is still refused by name.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/model-vertex-1` (STAGE-IMPORT-1's, merged). Start with `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c stage-2 main` (main is 1f0ea09 or later).
- **Build on D:** use the lane's own `target/` on D, with no `CARGO_TARGET_DIR`. D had about 95 GB free; stop and say so under 60 GB.
- **Exports:** stage 200, one kept at a time (5 GB), under your agent worktree's `target/scratch/stage-2/`. Name them in the handoff for the coordinator to clear.
- **Scratch and handoff files:** anything the handoff cites is committed under `specs/037-client-explorer/research/stage-2/` on your agent worktree's branch. No exported game file and no render is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python in the explorer, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
  - The Blender script is research, kept under your research folder.
- **Other lanes:** keep out of these lanes' files.
  - ENEMY-LOOK-1 (stage-readers-1): the enemy export and the material bakes;
  - ENRICH-4 (montage-1): export's enrichment;
  - RENDER-0 (nav-read-1): the new `ddon-render` crate and the `render` command.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `cargo xtask conformance stage stage_deps model`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 170 plus a rebuild |
| The Blender loop | measure it |
| The xtask's `check` | about 580 to 810 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the Blender loop's distances, and what Blender changes;
- the group offset's counts, rule, rows and the lifted refusal;
- the mod route's line before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/stage-2/handoff.md`, with each gate's seconds.
