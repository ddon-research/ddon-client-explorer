Slots: none.

# Brief: plan-ENEMY-EXPORT-1: `enemy export <id>`, the goblin with its montage's parts and its motions (037 B75)

Role: implementer, plan-ENEMY-EXPORT-1. Backlog B75 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. It is **12** on explorer main c032f5d, since BODY-EDIT-1 finished Leo's look. **This package moves the enemy's cells 1 and 2 (export by the object's name; opens in Blender) from limit and unavailable to works: 12 to 14 of 24.**

**The plan:** the mod route's package 5 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md`, section 3; read its table and section 2's enemy rows). Its enemy row today:
- **Export:** the goblin `em010100`'s model exports by path, and re-imports identical. No command takes the enemy id, and the `.dme` montage is not an edge, so there is no part choice.
- **Blender:** unavailable; only research scripts render it.

**What to build on:**
- `npc export <id>` (NPC-EXPORT-1, LEO-LOOK-1, FACE-SHAPE-1, BODY-EDIT-1) is the assembler: one skeleton, the parts, the weapons, the completeness line. Read NPC-EXPORT-1's handoff (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-1/`) and LEO-LOOK-1's.
- rDDOModelMontageEm (`.dme`) reads as fields since REGIONS-SMALL-1: PARTS, mindex, MONTAGE and cindex.
- The briefs `enemy-montage-1.md` and `enemy-evidence-1.md` in `research/briefs/` hold what earlier packages found about the montage's part choice. Read them; they are evidence, not instructions.

## Do

1. **The edges:** from the enemy id, the enemy's model, its `.dme` montage, its motion lists and its textures, all from the client alone (`D:/DDON_02030004/nativePC/rom`).
   - Each edge cites the class or table that names it.
   - An edge found only at run time is a completeness line, never guessed.
2. **`enemy export <id> --out <dir>`**, on the NPC assembler, shared rather than copied:
   - the model with the parts its montage draws (the default montage, or one chosen by `--montage <n>`);
   - its motions as glTF animations;
   - the completeness line in the same form as `npc export`'s.
3. **Rows (rstest tables in `tests/`, through public entries):**
   - an enemy id with its montage gives the parts the montage names;
   - an unknown id is refused by name;
   - a montage index past the table is refused by name.
4. **The check in Blender** (`C:/Tools/blender-5.3`, `-b`, EEVEE; LEO-LOOK-1's `blender_npc.py`):
   - `enemy export 0x010100` imports with no error;
   - render front and left;
   - say how many meshes, joints and actions arrive.

## Where you work

- **The lane:** the explorer is its own repository. Use `D:/ddon-client-explorer-wt/model-vertex-1` (BODY-EDIT-1's lane, merged; its D target is cleaned). Start the branch there: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c enemy-export-1 main` (main is c032f5d or later).
- **Build:** set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/<your agent worktree>/target/explorer-target` for every cargo call in the lane, the xtask's `check` included. D is short of space; C has room. Stop and say so if C has under 100 GB free.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/enemy-export-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/enemy-export-1/` on your agent worktree's branch. Renders and exports stay in scratch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a rule cites its source by header or function;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of `export`'s enrichment and the verify ledger's tests.
  - ENRICH-1 (montage-1): `export`'s enrichment;
  - REGIONS-MOTION-1's last step (font-read-1): the verify ledger's tests.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The xtask's `check` | about 500 to 850 |
| `enemy export 0x010100` and `npc export 5` (unchanged) | about 45 to 230 each |
| Blender import and renders | about 40 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- `enemy export <id>` with its rows;
- the goblin in Blender, with the renders' paths;
- `npc export 5`'s output unchanged;
- the mod route's line before and after (12 to 14 of 24), or the wall named;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-export-1/handoff.md`, with each gate's seconds.
