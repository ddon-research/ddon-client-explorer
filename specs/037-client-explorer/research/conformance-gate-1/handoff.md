# Handoff: plan-CONFORMANCE-GATE-1 (037 B2089, step 2)

2026-12-03, 21:32Z to 22:03Z (31 of the 100 minutes). State: done but for one file the hook
refuses me (the explorer's `AGENTS.md`, below).

## The tip

- Lane `D:/ddon-client-explorer-wt/core-1`, branch `conformance-gate-1`, tip `9b826b9`, five
  signed commits on main `2d65f6d` (merged first, so the tip holds main).
- `git merge-tree --write-tree main HEAD` = `d56d3a68c3751c6aaacab203ba56044a8939d5ec`, clean.
- **Uncommitted in the lane: `AGENTS.md`.** The implementer hook refuses a commit that takes
  an `AGENTS.md` ("they belong to the coordinator"); it does not tell the explorer's from the
  reconstructor's. The text is in the lane's working tree and as a patch beside this file
  (`explorer-agents-guide.patch`, against `9b826b9`). To land it:
  `git -C D:/ddon-client-explorer-wt/core-1 commit AGENTS.md -m "docs: AGENTS.md names a change's gate, the milestone run and the rule for a new test"`.

| Commit | What |
|---|---|
| `923b9dd` | xtask: `check` runs no client suite; `conformance` takes filters; `ddon-client-fs/tests/conformance.rs` deleted |
| `6c58691` | 44 milestone rows marked; the two other `verify-covers` checks removed |
| `3a00710` | the lint rule `conformance-walk-is-milestone` with its rule tests and allowlist |
| `f12bb37` | 21 package rows read their named files by path, no walk; 2 more milestone rows; allowlist 14 to 3 |
| `9b826b9` | README; `check`'s closing line |

The paused package's edits: its `--families` flag and folder-reading `families()` are replaced
by positional filters over the binary's own `--list`; its scratch test in `archive.rs`
("never committed") was restored away.

## What the gate is now

- `cargo xtask check`: schemas, lint, deny, coverage, then one line naming the conformance
  command. No client suite with `DDON_CLIENT_DIR` set or unset. `cargo xtask test` also runs
  without the client folder now (it inherited the variable before).
- `cargo xtask conformance <filter>...`: lists the suite (`--list`, `--list --ignored`), prints
  `conformance: N of M tests in debug: <filters>; K milestone rows of theirs wait for the run
  with no filter`, and runs `cargo test --locked -p ddon-cli --test conformance -- --nocapture
  <family>:: ...`. A filter is a family (its module, alone: `texture` does not take
  `texture_paths`) or a part of a test's name. A name that is neither is refused with the 32
  families (exit 1).
- `cargo xtask conformance` (no filter): `conformance: every test, the milestone run: 142 tests
  in release, 46 of them milestone rows`, then `cargo test --release ... -- --nocapture
  --include-ignored`. Not run, as briefed.

## Measured (this machine, 2026-12-03, client `D:/DDON_02030004/nativePC`)

| Run | Wall |
|---|---|
| `check`, client folder set, warm builds | 146 s: schemas 0.2, lint 2.4, deny 1.2, coverage 142.1; exit 0, no client suite |
| xtask's tests (`cargo test -p xtask`), 223 rows | 10 s wall; the 20 `check` rows 0.00 s |
| `conformance motion_relayout` (5 rows) | 1.6 s (tests 0.44 s) |
| `conformance` on the 15 changed families (30 rows, 16 milestone rows left out) | 12.1 s with a 6 s rebuild; tests 6.1 s |
| `conformance texture stage` (11 rows, 6 left out) | 8.3 s |
| `conformance shaders` | refused with the list, exit 1 |

**The profile.** Before the milestone marks, in the built debug binary: `model` 7.9 s (1 row),
`stage` 9.6 s (12 rows), `shader_pick` 0.3 s, `texture_paths` 97.8 s (3 rows), `texture`
156.1 s (5 rows). So a whole heavy family does not stay under 60 s in debug; with its walking
rows marked milestone, every filtered run does, by a wide margin. Filtered is debug, the whole
suite release.

**Where a filtered run's seconds go now.** A row over named files takes under 0.6 s
(`font_export::the_named_fonts…` 1.7 s). Listing the folder (370,000 names) costs 6 s warm, once
per run, and only four rows that are no milestone rows still call it: the unread ratchet
(`main.rs`), `stage::every_scheduler_s_data_is_checked`,
`stage::every_navigation_mesh_s_data_is_checked` (both `package` in the table, 0.2 to 0.3 s of
their own) and `font_export::the_browser_font_comes_back…`; `model::every_ranged_file…` does it
through `support::every_file_writes_back_stripped`, which the rule does not see. `motion`'s two
rows take 5.8 s each (loading Leo's body and lists in debug).

## The change list, by verdict

Before: 144 tests (143 in `ddon-cli` on main, 3 of them newer than the table; 1 in
`ddon-client-fs`). After: 142, of which 46 are milestone rows and 96 run with their family.

| Verdict | Tests | Done |
|---|---|---|
| `verify-covers` | 3 | `ddon-client-fs/tests/conformance.rs` deleted: it called `verify_archives(paths, read, cipher, Recompression::Skip)`, the call `verify::report` makes for the `verify` command (`ddon-cli/src/verify.rs:144`); `ddon-client-fs/tests/archives.rs` holds its cases on written archives. `enemy::the_erosion_and_bit_tables_write_back` deleted: per file `info.round_trip(bytes, Pc) == bytes` for catalogued classes, which is `verify.rs`'s `check`. `every_loose_file_of_a_known_class_round_trips`: the `verify::verify` call and its assert removed; the rest kept as one milestone row, `every_class_has_its_files_and_every_file_that_crosses_comes_back` (the families' least class counts and "each class has files", now counted from the folder's names; the version statuses; every PS4 crossing). Run once in debug: passed, 53 s. |
| `milestone` | 42 | All marked `#[ignore = "milestone: <what it walks>"]`, plus `stage_deps::every_stage_s…` and the kept row above (44). |
| `package` | 41 | Stay as family rows, except one I marked milestone after timing it: `edit::the_edit_textures_resolve_through_the_archive_index` (11.9 s solo in debug; it builds the index of every archive and reads every `.edt`). `stage_deps::stage_200_resolves_its_models_and_marks_its_npcs` (not in the table; 12.1 s, the index of every archive) is a milestone row too. With those, `edit` and `stage_deps` have no family row: a package that changes either runs its row by name (below). |
| `unit` | 55 | **All stayed as family rows; none moved.** Each reads named client files: `motion_relayout` (4 rows and a fifth new on main; Leo's lists; 0.44 s together), `pose::a_limb_solves…` (49 cases; the body model and one motion list; 0.03 s together), `motion::a_joint_turned…` (Leo's lists, 5.8 s), `font_export::a_glyph_added…` (a named font, 0.01 s). |

One milestone row alone, for a package whose family has only such rows:
`cargo test --release --locked -p ddon-cli --test conformance -- --ignored <its name>`.

## The lint rule

`.ast-grep/rules/conformance-walk-is-milestone.yml` (6 valid and 6 invalid cases in
`.ast-grep/rule-tests/`, run by `cargo xtask lint`'s `ast-grep test`): a `#[test]` or
`#[rstest]` function under `crates/ddon-cli/tests/conformance/` that calls `walked()` without
`#[ignore = "milestone: …"]` is refused. Allowlist (`.ast-grep/allow/…txt`, the existing
mechanism, which also fails on a listed file that is clean): `font_export.rs`, `main.rs`,
`stage.rs`. This is the repository's guard route (rule, rule tests, shrinking allowlist) in
place of new rows in `xtask/tests`: the judging of findings against allowlists already has its
rows in `xtask/tests/guards.rs`. Its limit: a test that reaches `walked()` through a helper is
not seen (`model::every_ranged_file…`; the `sound` and `stage` rows of that helper are marked).

## The two questions on target folders

- **The alias.** `.cargo/config.toml`'s `xtask = "run --target-dir target/xtask …"` builds into
  the checkout's `target/xtask` whatever `CARGO_TARGET_DIR` says. No one-line change makes it
  honour the variable: an alias cannot read the environment, and it needs a folder apart from
  the one its steps build in (Windows cannot replace a running `xtask.exe`). The form that
  works, used for every run above:
  `cargo run --target-dir <folder>/xtask --locked -p xtask -- <task>`. It is in the
  `AGENTS.md` patch. `.cargo/config.toml` is unchanged (and outside this brief's files).
- **Coverage.** `cargo llvm-cov` follows `CARGO_TARGET_DIR`: its instrumented build landed in
  `C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1/llvm-cov-target` in the
  `check` run above. Only its summary, `target/coverage/summary.json`, is written under the
  checkout.

## What did not run, what is left

- The whole suite (`cargo xtask conformance` with no filter) and `verify`: the coordinator's
  milestone run on main after the merge. Of the 46 milestone rows only the one whose body
  changed was run.
- `AGENTS.md`: commit it (above).
- Open, for a later package if wanted: read the browser font's files by path, and decide
  whether the two `stage::every_…` rows and `model::every_ranged_file…` are milestone rows;
  then only the unread ratchet lists the folder, and every other family runs in about a second.
- My one call of the `cargo xtask` alias, before I knew where it builds, wrote 954 files into
  the lane's `target/xtask` and took `D:` to 331 MB; the coordinator's `cargo clean` has since
  freed it (136 GB free at 21:58Z).
- A build cache this package added on C: `…/stage-readers-1/xtask` (xtask's own build).
