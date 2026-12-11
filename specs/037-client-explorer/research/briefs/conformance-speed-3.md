Slots: none.

# Brief: plan-CONFORMANCE-SPEED-3: the explorer's check does less work for the same proof (037 B2079)

Role: implementer, plan-CONFORMANCE-SPEED-3. Backlog B2079 (037). Size M. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: land speed is the top priority. The explorer's `cargo xtask check` with the client folder took 4,116 s on 2026-12-03 (conformance 3,638 s; ddon-cli's 135 tests 2,594 s). Every explorer package pays it at its end, and three packages today stopped it past 45 minutes and ran a subset instead. CONFORMANCE-SPEED-2 (merged, explorer main 7d65663) made the per-file loops parallel; each cut test is faster alone, but the suite is not, because libtest's tests already share the CPU. Only less total work shortens it.

Read first, whole: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/conformance-speed-2/handoff.md` (the solo table, what is already parallel, "Left").

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/core-1` (idle and clean, its target warm): `git -C D:/ddon-client-explorer-wt/core-1 switch -c conformance-speed-3 main` (main is 6cc54ff or later), and build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/core-1`. Scratch goes under your agent worktree's `target/scratch/conformance-speed-3/`. The explorer's `AGENTS.md` binds you.

## Do

1. **Measure first:** the release conformance binary of ddon-cli with `--test-threads 1 --report-time`, one process, on main: the solo wall of every test, as a table committed under `specs/037-client-explorer/research/conformance-speed-3/` on your agent worktree's branch (the earlier full table was scratch and is gone). The earlier top of the table: `archive::every_archive_packs_back_from_its_extraction` 692 s (with the folder walk), `every_loose_file_of_a_known_class_round_trips` 141 s after its cut, `every_loose_file_imports_back_from_its_json_and_yaml_export` 112 s, `texture::every_texture_comes_back_from_its_dds_byte_for_byte` 89 s, the png sample 49 s, `texture_paths::every_model_s_texture_paths_are_found_or_named_by_class` 43 s. Also time the suite as `cargo xtask check` runs it, and say what else runs in that step (the release rebuild, ddon-client-fs's suite at 82 s).
2. **For each test above 60 s solo, say what it proves and cut the work, not the proof.** The order of means:
   - work done twice (an archive extracted by two tests, a file decoded again to compare): share it through the suite's support code, built once per process;
   - work that proves nothing more per file (every archive repacked when the repack's code path depends only on the archive's class set and sizes): a sample chosen by a rule the test states and prints (by class, by size band, every archive holding a class no other holds), never a random one. Every skipped file must still be covered by another row that reads it: show it with a planted failure in a skipped archive that another test catches. If no other row would catch it, the file stays in.
   - the folder walk inside the first test: once per process.
   Keep each test's printed counts honest: a sampled test prints how many it ran of how many exist.
3. **A package mode for the check:** `cargo xtask check --families <name>...` (or the explorer's own spelling for it; find the existing option first) runs schemas, lint, deny, the debug suites, and in release only the named conformance families plus the unread ratchet (`the_classes_with_files_and_no_reader_only_fall`) and the loose-file test (`every_loose_file_of_a_known_class_round_trips`). `cargo xtask check` with no option stays the full run. Document it in the explorer's contributor notes where the check is described. Rows through the xtask's public entry: no family named (full), one family, an unknown family (refused with the list).
4. **The numbers:** the solo table after, the suite's wall after (target: ddon-cli's conformance under 900 s on this machine while other agents run; say what load ran beside it), and the full check's wall.

## Files

`crates/ddon-cli/tests/conformance/**` (the tests named above and `support.rs`), `xtask/src/**` for the package mode, the contributor notes. No reader, writer or CLI behaviour changes. Running beside you, each adding rows to its own conformance file:
- STAGE-RESOLVE-1 (font-read-1; `conformance/stage.rs`, `dependencies.rs`, and shared `pub` items in `deps.rs`);
- EDIT-COLOR-APPLY-2 (nav-read-1; `conformance/edit.rs`);
- MOTION-IMPORT-NODES-1 (stage-readers-1; `conformance/motion_relayout.rs`).

Leave those files' rows alone; if `support.rs` must change under them, keep its public functions' signatures.

## Gates

Before the gate, merge `main` as it then stands and run `cargo xtask schemas`. Then the full `cargo xtask check` once with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, in the background under `tree_timeout.sh 90m`: this package is the one that runs it whole, and its wall is the result. Each cut has its planted failure, proved once and reverted, named in the handoff.

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. C has about 130 GB free and new builds stop under 75 GB. The machine may restart at any time: commit after each step and keep the handoff current.

## Done

- the solo tables before and after, committed;
- each cut with what it still proves and its planted failure;
- the package mode with its rows and its paragraph in the notes;
- the suite's and the full check's wall, before and after;
- the tip, with its `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/conformance-speed-3/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit).
