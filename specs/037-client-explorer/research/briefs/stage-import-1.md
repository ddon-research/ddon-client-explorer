Slots: none.

# Brief: plan-STAGE-IMPORT-1: a moved placement and an edited scenery mesh of stage 200 come back through a mod (037 B82)

Role: implementer, plan-STAGE-IMPORT-1. Backlog B82 (037). Size L, first turn. Time box: 3 hours. At 2 hours 45, commit and end with a handoff (cut short, with what is left).

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. It is 17 on explorer main 667a841. **B82 closes the stage's last four cells: step 3 (edit and write back from Blender), step 4 (import), step 5 (`mod build`) and step 6 (proof): up to +4, to 21.**

- **STAGE-EXPORT-1** (handoff `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/stage-export-1/handoff.md`, read it) built `stage export <n>`:
  - scenery models;
  - object models, each written once and drawn at its places, rotated Z, then X, then Y;
  - collision as layers;
  - a completeness line.
  It does not apply the `.gpl` group offset, and no line marks those placements yet.
- **What exists to reuse:**
  - the model import (`crates/ddon-cli/src/model/import*`, bounds included);
  - `mod build`, `mod diff` and `mod check` (MOD-ROUTE-2's loop; `mod check` prints the distance of each built entry from the edited document);
  - the layout readers and writers the explorer's verify ledger counts as round-tripping.
- The mod-route report (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md`, section 3, package 8) names the two layout edits `check` passes silently today: a record added without raising its count, and a reference to a missing file.

## Do

1. **A moved placement:** `stage import <export dir> <client> --out <mod dir>` (or the shape the existing import commands use; say which) reads the edited scene and writes each placed object's changed transform back into its layout document.
   - It uses the reverse of the export's rotation order and its group offset.
   - An unedited scene writes every layout byte for byte.
2. **An edited scenery mesh** goes through the model import, as `model import` does for one model.
3. **Refused by name:**
   - a new object, or a deleted one (a placement the export did not write);
   - a placement under a `.gpl` group offset the export did not apply, until the export applies it.
4. **LAYOUT-CHECK-1:** `check` refuses a layout record added without raising its count, and a reference to a missing file, each with a row.
5. **Rows** (rstest tables in `tests/`, through public entries):
   - an unedited round trip, byte for byte;
   - one moved object, its layout record changed and nothing else;
   - one edited mesh;
   - each refusal by name.
6. **The real loop on stage 200:**
   - export it;
   - move one object and edit one scenery mesh by a script on the glTF;
   - import, `mod build`, then `mod check`.
   - Say the distances `mod check` prints, and the cells that work.

If the time box ends first, commit what works (step 1 and the unedited round trip first), and say which steps are left.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/model-vertex-1` (STAGE-EXPORT-1's, merged). Start with `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c stage-import-1 main` (main is 667a841 or later).
- **Build:** set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/<your agent worktree>/target/explorer-target` for every cargo call in the lane, the xtask's `check` included. C had about 137 GB free at the last reading. Stop and say so under 90 GB.
- **Exports:** stage 200 only, one export kept at a time (5 GB each), under your agent worktree's `target/scratch/stage-import-1/`. Name them in the handoff for the coordinator to clear.
- **Scratch and handoff files:** anything the handoff cites is committed under `specs/037-client-explorer/research/stage-import-1/` on your agent worktree's branch. No exported game file and no render is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - DME-COLOR-1 (stage-readers-1): `materials.rs`, `client.rs`, `montage_em.rs` and the enemy export;
  - ENRICH-3 (montage-1): export's enrichment.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `cargo xtask conformance stage stage_deps model`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 300 to 450 |
| The real loop on stage 200 | measure it |
| The xtask's `check` | about 530 to 810 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the import, the refusals and LAYOUT-CHECK-1, with their rows;
- the real loop's `mod check` distances;
- the mod route's line before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/stage-import-1/handoff.md`, with each gate's seconds.
