Slots: none.

# Brief: plan-FIXED-RECORDS-1: eight classes of a header record and counted fixed records read and written back (037 B101; plan-P3 of plan-RETHINK-037)

Role: implementer, plan-FIXED-RECORDS-1. Backlog B101 (037). Size L, in turns of 3 hours: at 2 hours 45, commit and end with a handoff; the next turn goes on from it.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 291; 260 today, 31 unread (3,110 files). This package moves it by 8, to 268 (733 files). The plan is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md` (its package plan-P3; the measurements in `rethink-037/report.md`): 30 of the 31 unread classes already load and write back in the reconstructed engine code, so each reader is port work from the class's own `load` and `save`.

## The classes, in this order

| Class | Files | Note |
|---|---:|---|
| rOccluder (`.occ`) | 46 | first, and the plan's experiment: a 12-line save. Note your minutes from start to its `verify` line: past 90, the plan's estimate for all 31 classes doubles |
| rSoundReverb | 354 | |
| rVibration | 165 | |
| rEffect2D | 92 | |
| rEffectStrip | 72 | |
| rFreeF32Tbl | 2 | |
| rSoundEQ | 1 | may be drafted from rSoundReverb's module once that is in |
| rLanguageResIDConverter | 1 | |

One mechanism for all eight: a header record and counted fixed records read from one buffer, one module per class written from its `save` and checked against its `load`. **Stop rule:** a class past 3 hours of its own goes to the handoff with what blocks it, and you take the next.

Facts to work from, each a lead to check against the files: the loads and saves in `D:/ddon-data-s2/recompilation/src/XFramework/` (read only); the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/`; the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/`; the older briefs `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/fx-sound-1.md` and `scenery-image-1.md` (extensions, magics, versions and source lines; their package cuts and their gates are superseded by this brief).

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/montage-1` (idle and clean): `git -C D:/ddon-client-explorer-wt/montage-1 switch -c fixed-records-1 main` (main is 2d65f6d or later). Build in the lane's own `target/` (no `CARGO_TARGET_DIR`; D has about 130 GB free, stop and say so under 30 GB). Scratch goes under your agent worktree's `target/scratch/fixed-records-1/`; anything a handoff cites is committed under `specs/037-client-explorer/research/fixed-records-1/` on your agent worktree's branch.

The explorer's `AGENTS.md` binds you: the domain takes bytes and reads no file; a layout cites its source by header or function; comments state what the code is now, with no reference to the reconstructor, task ids or provenance; development tooling stays out of the product crates; tests sit in `tests/`, as rstest tables, through public entries; no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file. The shape to copy is the newest merged reader (`git -C D:/ddon-client-explorer show --stat cb827a1`, TABLES-REST-1) and the section of `AGENTS.md` on adding a class.

**The PS4 layout:** a new class's PS4 route is `Refused { what, why }` by name unless one of the existing crossings applies as it is; list each refused class in the handoff (the user's ruling on this is open).

## Per class

1. The module, its registry lines and its `rstest` rows (no record, one, many; a count past the file refused by name; an unknown version).
2. Its proof: `verify` over the client reads and writes back every file of the class (N of N), and the unread count falls by one. Lower the unread ratchet in `crates/ddon-cli/tests/conformance/main.rs` by one.
3. Commit, then the next class.

## Gates (each with its seconds; say yours in the handoff)

- `cargo xtask check` with `DDON_CLIENT_DIR` **unset**: about 310 s (lint 39 s, deny 6 s, coverage 265 s). Never set the variable for this command or for a whole-workspace `cargo test`: on main as it stands that runs the whole-client suite, about 68 minutes, which no package runs.
- `verify` from the release CLI over `D:/DDON_02030004/nativePC/rom`: about 85 s once built.
- your own rows: `cargo test --locked -p ddon-client --test <your test files>`, seconds.
- CONFORMANCE-GATE-1 is taking the whole-client suite out of the check; when it is on main, merge main and use its `cargo xtask conformance <family>` for a family row you added.

Another package (STREAM-PAYLOAD-1, lane font-read-1) adds five other classes at the same time: the registry lines in `lib.rs` and the catalog and the ratchet constant are one-line changes both of you make; merge main before you hand back and resolve them there.

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. The machine may restart at any time: commit after each class and keep the handoff current.

## Done

- per class: N of N files byte for byte in `verify`, its PS4 route, its rows; rOccluder's minutes;
- the lead number before and after (260 of 291, then 260 plus the classes done), and the unread files left;
- the tip, holding main, with its `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/fixed-records-1/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit): what is done, each gate with its seconds, what is left, and no proposal that names no count it moves.
