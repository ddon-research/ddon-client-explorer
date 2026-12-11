Slots: none.

# Brief: plan-LEO-LOOK-1: Leo in Blender as the game draws him: the weapons placed, the look lines applied (037 B2130; the mod route's package 4)

Role: implementer, plan-LEO-LOOK-1. Backlog B2130 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: read-only through scripted idalib on a private copy, if a weapon offset's rule needs the code. Never save a database.

## Why

The mod route's number: cells that work without a limit, of 24. NPC-EXPORT-1 (explorer main 143ed91) brought it to **11**. **This package moves it to 12:** the character's step 2, Blender.

NPC-EXPORT-1's handoff (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-1/handoff.md`; read it whole) left that cell at "limit" for three reasons:
1. **The weapon offsets are inferred.** Their row index and rotation order are guesses, so in the render the sword lies level at the hip and the shield shows edge-on across the chest.
2. **12 look lines are not applied** (mod-route package 4): the eye colour bake and the detail normal power, among others.
3. **The face shape** is a not-applied line: its code is stubs.

## Do, in this order

1. **The weapon offsets.** Read the `WeaponOffset` table's row selection and the attach transform from the code:
   - the PS4 ELF export `D:/research/DDON-binaries/IDA9.3/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.c`;
   - the recompilation sources `D:/ddon-data-s2/recompilation/src/`.

   Apply them, and render Leo again: the sword in its scabbard as the game holds it, the shield on the back. Add a row with the transform's numbers.
2. **The look lines:** apply each of the 12 the code gives a rule for, or name what blocks it.
3. **The face shape:** if its rule is readable in the ELF in under one hour, apply it; otherwise leave it as a not-applied line and say what the code does.
4. **The cell:** character step 2 is "works" when Blender's import of `npc export 5` shows Leo as the game draws look 00, with only permanent limits left, each named.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/model-vertex-1` (NPC-EXPORT-1's lane, merged, its build warm). Start the branch there: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c leo-look-1 main` (main is 143ed91 or later).
- **Builds on C:**
  - add `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` to every cargo call;
  - run the xtask as `cargo run --target-dir C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1/xtask --locked -p xtask -- <task>`.
- **Blender:** Blender 5.3 is `C:/Tools/blender-5.3`, run with `-b`. Render with EEVEE, using NPC-EXPORT-1's `blender_npc.py`.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/leo-look-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/leo-look-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python in the product, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.

## Gates

| Gate | Seconds |
|---|---|
| The xtask's `check` | about 400 |
| Your rows | seconds |
| `npc export 5` and the Blender import and render | a few minutes |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/research`. Never delete files by hand.

## Done

- the weapon transform, with its citation and row;
- the look lines applied, or named;
- the face shape's state;
- the render's path;
- the cell's verdict;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/leo-look-1/handoff.md`, with each gate's seconds;
- no proposal that names no cell or class it moves.
