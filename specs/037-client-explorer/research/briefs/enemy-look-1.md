Slots: none.

# Brief: plan-ENEMY-LOOK-1: the goblin's last look lines: the eyelids clause and the burn-map albedo (037 B2150, B2151)

Role: implementer, plan-ENEMY-LOOK-1. Backlog B2150 and B2151 (037). Size S to M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. It is 19 on explorer main 819641f (MOD-ROUTE-RECOUNT-1, with the coordinator's ruling in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-recount-1/ruling.md`). **Enemy step 2 ("opens in Blender") holds on two lines that are not permanent; both go here: +1.**

1. **B2150, the eyelids clause.**
   - `enemy export` prints the montage-70 eyelids clause for every enemy.
   - EYELIDS-0 (`research/eyelids-0/report.md`, read it) found the game can set `mFlgEyelidsMontage` only for the 4 of 386 ids whose `EM_BASIC_INFO` flag has 0x400 (0x015720, 0x015721, 0x080600, 0x070950). The source is PS4 `i_6` at 0x1befe40, written by `uEnemy::update` at 0x8f53f9; the table is in `research/scripts/enemy-evidence-1/em_basic_info.txt`.
2. **B2151, the burn-map albedo.**
   - The goblin's colour set writes albedo 0.8 to `OBJ_EM_High__`, whose program `FBurnSimpleAlbedoMapAddBurnMap` no bake reads, so the export names it rather than shows it.
   - DME-COLOR-1's handoff (`research/dme-color-1/handoff.md`) has the details.

## Do

1. **The eyelids:**
   - First check that the PC build carries the same 4 ids with flag 0x400. If no PC file holds `EM_BASIC_INFO`, say so, and keep the PS4 table as the source.
   - Then print the clause only for those ids, from a table that cites its source address. Never a hand-picked list.
   - Rows: 0x010100 without the clause, 0x015720 with it.
2. **The burn-map bake:**
   - Read the program's albedo formula from the shader package. The explorer's shader reader, and `research/shader-pick-2-prep/` beside it, have the PC package's programs and slots; never commit decompiled shader text.
   - Bake `fAlbedoColor` into that program's base colour, the way `edit_colors::bake` does for the programs it reads.
   - Rows: the goblin's `OBJ_EM_High__` base colour with the set's 0.8, and a material on that program with no set, byte for byte.
3. **The goblin:**
   - export again, and say which look lines are left (the permanent ones: the 12 view-dependent `tAlbedoBlendMap` lines and the run-time `tEnvMap`);
   - import into Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b`) and render one front view with EEVEE;
   - `npc export 5` byte for byte against main's build.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/stage-readers-1` (DME-COLOR-1's, merged). Start with `git -C D:/ddon-client-explorer-wt/stage-readers-1 switch -c enemy-look-1 main`.
- **Build on D this time:** C is short, so use the lane's own `target/` on D, with no `CARGO_TARGET_DIR`. D had about 120 GB free; stop and say so under 60 GB.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/enemy-look-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/enemy-look-1/` on your agent worktree's branch. No exported game file, decompiled shader or render is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of STAGE-IMPORT-1's files (model-vertex-1: the stage import, the layouts and `check`'s layout rules). Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `cargo xtask conformance model model_gltf enemy`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 310 plus a rebuild |
| The xtask's `check` | about 530 to 810 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- both lines gone or named as permanent, with their rows;
- the goblin's look lines left, and the render;
- the mod route's line before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-look-1/handoff.md`, with each gate's seconds.
