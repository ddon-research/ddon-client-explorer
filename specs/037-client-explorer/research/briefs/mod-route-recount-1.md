Slots: none.

# Brief: plan-MOD-ROUTE-RECOUNT-1: the mod route's 24 cells on explorer main today, and the shortest path to 24 (037)

Role: researcher, plan-MOD-ROUTE-RECOUNT-1. Read-only. Time box: 45 minutes.

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. The merges' own lines give 17 on explorer main a78819e. Two running packages claim more:
- DME-COLOR-1: enemy step 2, +1;
- STAGE-IMPORT-1: stage steps 3 to 6, up to +4.

That would make 22. Nobody has re-measured the table since RETHINK-037's mod-route report (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md`, its table; 4 cells worked at 2d65f6d). The coordinator needs the real table and the cells left after those two packages, to order the next packages.

## Do

1. **The table today:** for each of the 24 cells (character, stage, motion and enemy, against steps 1 to 6), give its state on explorer main (`git -C D:/ddon-client-explorer log -1 main`): works, works with a named limit, missing, or unavailable.
   - Cite the merge or handoff that moved it. The handoffs are under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/*/handoff.md`, and the merges are in the explorer's `git log --first-parent main`.
   - Where a handoff's claim is unproven (a cell counted from a scratch script rather than a command), say so.
   - Run a command only when no handoff settles a cell, with explorer main's release CLI at `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release` (build it with that `CARGO_TARGET_DIR` if it is behind main). Write outputs under `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-route-recount-1/`.
2. **After DME-COLOR-1 and STAGE-IMPORT-1** (their briefs are in `research/briefs/dme-color-1.md` and `stage-import-1.md`): name the cells still not at works, each with its limit.
3. **The shortest path to 24:** one package per remaining cell or group. Give each its size and what it waits on, and drop any cell whose limit is permanent by the user's bar (a look line the client itself shows the same way), saying why.

## Rules

- Read-only: no repository change outside `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-recount-1/`, and no git change.
- Never write into `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/ddon-client-explorer`. Never delete files by hand.
- Say "N of M" with M stated.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 500 words:
- the 24-cell table with each cell's evidence;
- the cells left after the two running packages;
- the ordered packages to 24.
