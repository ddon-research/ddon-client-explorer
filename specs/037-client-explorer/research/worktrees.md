# The explorer's worktrees

The explorer's worktrees live under `D:/ddon-client-explorer-wt/`, outside this repository's pool, so the coordinator tracks them here (the user, 2026-12-01: "In D you have started spawning worktrees for the explorer which you must check and track like you do here"). Check at every explorer landing and at every spawn: `git -C D:/ddon-client-explorer worktree list`, `dust -P -b -c -d 1 D:/ddon-client-explorer-wt`, `df -h /c /d`.

## Rules

- **Disk.** D was at 98% (26 GB free) on 2026-12-01. No new target/ on D: a new explorer worktree builds with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/<name>`; scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/<name>/`. A kept worktree keeps its warm target/ on D only while D has over 20 GB free.
- **Pool.** One kept worktree per active area, reused by the next package in it (`git switch -c <branch> main`). At its branch's merge, judge it: the next package in its area takes it, or it goes (`git worktree remove`; the branch stays until merged or ruled dead).
- **Never** remove a worktree under a live agent, or one with uncommitted changes.

## Now

State on 2026-12-02 ~07:45Z.

| Worktree | Branch | Agent / package | target/ | State |
|---|---|---|---|---|
| `D:/ddon-client-explorer-wt/core-1` | model-effect-path-1 (merged 062746f) | free; the core lane's next package (MATERIAL-STATES-1, B69) takes it | on D, in the worktree: release only (8.6 GB) after 2026-12-02 ~07:55Z, when D fell to 18 GB free and its debug, xtask and llvm-cov caches (79 GB) were deleted | kept |
| `D:/ddon-client-explorer-wt/montage-1` | montage-color-1 (merged 444c651) | free; ENEMY-MONTAGE-1 (B74) takes it | 13 GB on C: `target/explorer/montage-1` | kept |
| `D:/ddon-client-explorer-wt/model-vertex-1` | motion-codec-1 (from main 062746f); `texture-import-1` (4c6119b, not merged, paused lane) kept as a branch | free: MOTION-GLTF-1 merged (1b85930, B46) | 24 GB on C: `target/explorer/model-vertex-1` (warm) | kept |
| `D:/ddon-client-explorer` | main | none (the merge checkout) | on D | — |

C also holds `target/explorer/main` (7.4 GB), `main-release` (1 GB) and `mod-refs-dev` (1.9 GB).

## Removed

- 2026-12-06 (the user: "run a full clean up on C and D"): `core-1`, `font-read-1`, `montage-1`, `nav-read-1`, `stage-readers-1`, `verify-unread-1` removed (each clean and merged into main, idle 33 h+; their merged branches deleted). Kept: `C:/ddon-client-explorer-wt/shader-tree-1` (shader-slots-3, for SHADER-SLOTS-4, B2311) and `D:/ddon-client-explorer-wt/model-vertex-1` (gui-render-3, the GUI lane), its target cleaned (8.5 GB). D 146 -> 155 GB free.

- 2026-12-02 `arc-1` (arc-manifest-1, merged into main): worktree removed and its 17 GB target on C deleted, to free room for the full corpus (036 B1895).

- 2026-12-01 `shader-1` (merged 9a98aa3): worktree removed, its target and scratch on C deleted.

- 2026-12-01 `sound-1` (MOTION-1, merged 7ba53f3): worktree removed.

- 2026-12-01 `stage-1` (merged 49a917b): worktree removed, its targets on C (stage-1, stage-1-dev) deleted.

- 2026-12-01 `sngw-1` (merged b1e5c24) `model-1a` (merged b66645d) and `texture-1` (merged 9bdb14d): worktrees removed, their targets on C deleted.

- 2026-12-01 `e3g-classes` (3dc55a2, clean, 3.4 GB target): paused since TABLE-1's redesign; B21's redo starts from main after STAGE-1. The branch `e3g-classes` is kept for reference.
