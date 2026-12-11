Slots: none.

# Brief: plan-STAGE-EXPORT-1: `stage export <n>` places the resolved tree as one scene that opens in Blender (037 B81)

Role: implementer, plan-STAGE-EXPORT-1. Backlog B81 (037). Size L, first turn. Time box: 3 hours. At 2 hours 45, commit and end with a handoff (cut short, with what is left).

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. It is 13 after ENEMY-EXPORT-1's merge. **This package closes the stage's steps 1 and 2 (export by number, opens in Blender 5.3): +2.**

- RETHINK-037's mod-route report (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md`, its table and section 3, package 7) measured `stage deps 200` at explorer 2d65f6d: it resolved 3,703 files, 1 run-time only and 90 not applied (37 of them `.swm`, `.dwm` and `.grs`, which have read since STREAM-PAYLOAD-1), and it wrote no scene.
- **What exists to reuse:**
  - the resolver (`ddon_client::deps`, `ddon_client_fs::Resolver`), which serves `stage deps`;
  - the glTF writer (`crates/ddon-cli/src/gltf_builder.rs`) for models and collision;
  - the scene assembler NPC-EXPORT-1 built (`crates/ddon-cli/src/scene.rs`), which ENEMY-EXPORT-1 moved into shared files.

  Extend these; never copy them.
- Read first:
  - ENEMY-EXPORT-1's handoff, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-export-1/handoff.md`, for how the assembler is shared and how a completeness line reads;
  - the research script that made a stage sample earlier, named in the mod-route report, for the layouts and placements it read.

## Do

1. **Measure first:** run `stage deps 200` on explorer main and record the resolved, run-time-only and not-applied counts by cause. The 90 is from an older build.
2. **`stage export <n> --out <dir>`:**
   - the tree `stage deps` resolves, placed as one glTF scene, with each distinct model written once and instanced at each placement (the layout's transform);
   - collision (`.sbc` and the rest the resolver reaches) as separate layers (collections) the user can hide;
   - every edge or placement that cannot be applied gives a not-applied line by cause, never a silent drop;
   - the run ends in a completeness line, as `npc export` and `enemy export` do.
3. **Rows** (rstest tables in `tests/`, through public entries):
   - a placement's transform on an instanced model;
   - one model placed twice, written once;
   - a collision layer;
   - a missing file, named in a not-applied line;
   - `stage deps` unchanged.
4. **Blender:** import stage 200's export headless with Blender 5.3 (`C:/Tools/blender-5.3`, `-b`, the glTF importer), with no error. Render it with EEVEE from above and from one ground view, and name the renders in the handoff. Say how many objects, instances and collision layers Blender reports.

If the time box ends first, commit what works and say which of steps 2 to 4 are left.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/model-vertex-1` (ENEMY-EXPORT-1's lane, merged). Start with `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c stage-export-1 main`, after the coordinator has merged enemy-export-1.
- **Build:** set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/<your agent worktree>/target/explorer-target` for every cargo call in the lane, the xtask's `check` included. Stop and say so if C has under 100 GB free.
- **Exports:** only stage 200, and never the whole client. Write them under your agent worktree's `target/scratch/stage-export-1/`, and name them in the handoff for the coordinator to clear.
- **Scratch and handoff files:** anything the handoff cites is committed under `specs/037-client-explorer/research/stage-export-1/` on your agent worktree's branch. No exported game file and no render is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - SKINNED-BOUNDS-1 (stage-readers-1): model import's bounds;
  - ENRICH-2 (montage-1): export's enrichment;
  - MOTION-RELAYOUT-2 (font-read-1): rMotionList and the conformance ratchet.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `cargo xtask conformance stage stage_deps`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | measure it; say so past 300 |
| `stage export 200` and the Blender import | measure them |
| The xtask's `check` | about 600 to 810 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- `stage export 200`, its completeness line and its not-applied lines by cause;
- Blender's import, its counts and the renders;
- the mod route's line before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/stage-export-1/handoff.md`, with each gate's seconds.
