Slots: none.

# Brief: plan-LEDGER-1: `verify` prints the lead numbers and each class's level; the reader lanes' three collision points go (037 B2093; plan-P0 of plan-RETHINK-037)

Role: implementer, plan-LEDGER-1. Backlog B2093 (037). Size L, in turns of 3 hours: at 2 hours 45, commit and end with a handoff; the next turn goes on from it.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 291; 260 today, 31 unread (3,110 files). This package moves it by 0. It is the plan's meter and it clears the way for the lanes that do move it: today the count is read from a conformance constant, "writes back" does not tell a class parsed into fields from one that keeps most of its bytes as a region, and three files make every reader package collide with every other. The plan is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md` (sections 1, 3 and 4, package plan-P0; the measurements in `rethink-037/report.md` and `rethink-037/scripts/plan/`).

Two reader packages run beside you and add 13 classes between them (STREAM-PAYLOAD-1 in lane font-read-1, FIXED-RECORDS-1 in lane montage-1): step 1 is what they wait for, so it goes first and is handed over on its own.

## Do, in this order

1. **The three collision points, first, inside 60 minutes, as commits of their own:**
   - the unread list becomes a file, one class per line, in place of the `UNREAD_CLASSES` constant in `crates/ddon-cli/tests/conformance/main.rs`; the ratchet row reads it and still only falls;
   - `crates/ddon-client/src/lib.rs`'s module list is one module per line, sorted, so two packages' additions merge without a conflict;
   - a schema file's `$defs` are named by their type, so adding a class rewrites no other class's schema file (84820ae rewrote 27 others').
   When these three are committed and your gate is green, tell the coordinator the tip in one line with SendMessage to `main` and go on; the coordinator merges it and tells the reader lanes.
2. **The ledger in `verify`** (`crates/ddon-cli/src/verify.rs`): for each class its level, as the plan's section 1 defines them: carried (a file kept whole under `Unknown`: never counts), framed (header and tables as fields, a region to the file's end kept as bytes: 8 fields in 7 modules today), load-deep. `verify` ends with four lead numbers on one line: classes read of M, classes writing back, files carried, classes framed. For each framed class, the region's bytes over every file of the class.
3. **`export` finds the 5 classes with an uppercase extension** (334 files; `export.rs:128` lowercases the extension before `catalog::by_file_extension`): a row per case through the command's public entry.
4. **The entry census:** `verify` reads every archive entry by class (319,556 entries), so M is confirmed or restated and the 27 classes not yet checked for carried files get their number. **Stop rule:** if this step passes 2 hours of its own, hand back what precedes it and say what the census still needs; it then becomes its own package.

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/core-1` (idle and clean): `git -C D:/ddon-client-explorer-wt/core-1 switch -c ledger-1 main` (main is 9369fe9 or later, with CONFORMANCE-GATE-1 merged). Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1` in every cargo call (warm; no other agent uses it), and run the xtask as `cargo run --target-dir C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1/xtask --locked -p xtask -- <task>` (the `cargo xtask` alias builds into the checkout on D). Scratch goes under your agent worktree's `target/scratch/ledger-1/`; anything a handoff cites is committed under `specs/037-client-explorer/research/ledger-1/` on your agent worktree's branch.

The explorer's `AGENTS.md` binds you (read its Commands and Tests sections as they are on main now): comments state what the code is now, with no reference to the reconstructor, task ids or provenance; development tooling stays out of the product crates; tests sit in `tests/`, as rstest tables, through public entries; no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file. A new test is a unit row or a row over named files; a walk of every file is a milestone row with its reason. An implementer's commit that takes `AGENTS.md` is refused: leave a change to it uncommitted in the lane and name it in the handoff.

## Gates (each with its seconds; say yours in the handoff)

- the xtask's `check`: 146 s warm, about 310 s cold; it runs no client suite;
- the xtask's `conformance <the families you touched>` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`: seconds;
- `verify` from the release CLI over that folder: 85 s before your change; say what it takes after, and keep it under 3 minutes without the entry census (the census may be an option of its own if it costs more).
Never the unfiltered `conformance` (the milestone run, about an hour).

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. The machine may restart at any time: commit after each step and keep the handoff current.

## Done

- step 1 handed over on its own, with its tip;
- `verify`'s last line with the four lead numbers, and the per-class levels (how many load-deep, framed, carried; each framed class's region bytes);
- the 5 uppercase-extension classes exported, with their rows;
- the entry census's numbers, or what it still needs;
- the tip, holding main, with its `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/ledger-1/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit): what is done, each gate with its seconds, what is left, and no proposal that names no count it moves.
