Slots: none.

# Brief: plan-TYPED-STREAM-1: six classes of typed streams read and written back (037 B102; plan-P2 of plan-RETHINK-037)

Role: implementer, plan-TYPED-STREAM-1. Backlog B102 (037). Size L, in turns of 3 hours: at 2 hours 45, commit and end with a handoff; the next turn goes on from it.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 291; 265 since STREAM-PAYLOAD-1 (explorer main 97f3abe), 26 unread (1,509 files). This package moves it by 6, to 271, and takes 731 of the 1,509 unread files: the largest line of the unread list that no lane holds. The plan is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md` (its package plan-P2): the classes already load and write back in the reconstructed engine code, so each reader is port work from the class's own `save` and `load`.

## The classes, in this order

| Class | Files |
|---|---:|
| rkThinkData | 381 |
| rCharParamEnemy | 318 |
| rSoundHitInfo | 17 |
| rStaminaDecTbl | 11 |
| rGUIIconInfo | 3 |
| rNpcLedgerList | 1 |

One mechanism for all six: one typed-stream module per class, written from the game's `save` (a straight line of writes) and checked against its `load`, with no region kept to the file's end. **Stop rule:** a class past 3 hours of its own goes to the handoff with what blocks it, and you take the next.

Facts to work from, each a lead to check against the files: the loads and saves in `D:/ddon-data-s2/recompilation/src/` (read only); the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/`; the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/`; the older brief `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/game-data-1.md` (extensions, magics, versions and source lines; its package cut and its gate are superseded by this brief). The shape to copy is STREAM-PAYLOAD-1's five modules, merged an hour ago (`git -C D:/ddon-client-explorer log --oneline -12 main`; its handoff: `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a8143f3ef107f0b62/specs/037-client-explorer/research/stream-payload-1/handoff.md`), and the section of the explorer's `AGENTS.md` on adding a class.

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/font-read-1` (idle and clean; its build in the lane's own `target/` is warm): `git -C D:/ddon-client-explorer-wt/font-read-1 switch -c typed-stream-1 main` (main is 97f3abe or later). No `CARGO_TARGET_DIR`; D has about 100 GB free, stop and say so under 30 GB. Scratch goes under your agent worktree's `target/scratch/typed-stream-1/`; anything a handoff cites is committed under `specs/037-client-explorer/research/typed-stream-1/` on your agent worktree's branch.

The explorer's `AGENTS.md` binds you (read its Commands and Tests sections as they are on main): the domain takes bytes and reads no file; a layout cites its source by header or function; comments state what the code is now, with no reference to the reconstructor, task ids or provenance; development tooling stays out of the product crates; tests sit in `tests/`, as rstest tables, through public entries; no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file.

**On main now:** the unread list is `crates/ddon-cli/tests/conformance/unread.txt` (a class you add needs no change there; a stale line is reported, not failed); `lib.rs` lists one module per line; `cargo xtask schemas` writes only your class's files. **The PS4 layout:** `Ps4Route::Same` where the class's load reads only fixed-width values with no pointer in the file, said per class with that evidence; otherwise `Refused { what, why }` by name.

## Per class

1. The module, its registry lines, its `rstest` rows (no record, one, many; a count or length past the file refused by name; an unknown version) and one conformance row over named files in its family.
2. Its proof: `verify` over the client reads and writes back every file of the class (N of N).
3. Commit, then the next class.

## Gates (each with its seconds; say yours in the handoff)

- `cargo xtask check`: 146 to 310 s; it runs no client suite;
- `cargo xtask conformance <the families you touched>` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`: seconds;
- `verify` from the release CLI over that folder: 54 to 85 s once built;
- your own rows: seconds.
Never the unfiltered `conformance` (the milestone run, about an hour).

FIXED-RECORDS-1 (lane montage-1) adds eight other classes at the same time: merge main before you hand back.

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. The machine may restart at any time: commit after each class and keep the handoff current.

## Done

- per class: N of N files byte for byte in `verify`, its PS4 route with its evidence, its rows;
- the lead number before and after (265 of 291, then 265 plus the classes done), and the unread files left;
- the tip, holding main, with its `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/typed-stream-1/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit): what is done, each gate with its seconds, what is left, and no proposal that names no count it moves.
