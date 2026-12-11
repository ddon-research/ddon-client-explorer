Slots: none.

# Brief: plan-MOD-CHECK-1: `mod build` takes the edited glTF itself, and `mod check` proves the result is the edit (037 B2098; the mod route's package 2)

Role: implementer, plan-MOD-CHECK-1. Backlog B2098 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

The mod route is a table of four object kinds by six steps of a modder's loop (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md`). Its number: cells that work without a limit, 7 of 24 since BLENDER-LOOP-1 (explorer main 6fd9ab2). This package closes step 6, the proof, for the character, the motion and the enemy (three cells from "missing" to "works"), and makes step 5 one command. It moves no class of the round-trip count (260 of 291).

What the research measured: a mod is built today in three commands (`replace`, `mod diff`, `mod build`); the built archive is identical to the replaced one, its entries read back, and the unchanged entries equal the client's. A mod folder holds a model as a JSON document that is mostly base64, never the glTF, so the glTF needs `model import` and `replace` first. No command compares the built entry's re-export with the edited document; the research and the packages did that with scratch scripts (`research/mod-route-1/scripts/compare_positions.py`, `run_mod_chain.sh`, `run_mod_chain_motion.sh`; MOTION-IMPORT-NODES-1's `research/motion-import-nodes-1/scripts/compare.py`).

## Do

1. **A mod folder may hold the edited file itself:** a glTF with its sidecar (a model, a motion list, a camera list) or a PNG, beside the documents it holds today. `mod build` imports each through the importer that `model import`, `motion import` and the others already use (one route: the command's own function, no copy), and refuses by name what an importer refuses.
2. **`mod check <mod> <built archives>`:** for each built entry, re-export it and print its distance from the edited file in that kind's own unit (a model: the largest vertex position distance in centimetres and the primitive and vertex counts; a motion: the largest joint rotation in degrees and translation over the sampled frames; a texture: differing texels), with exit 1 past a tolerance the command states and takes as an option; then that the archive's entries read back and that every entry the mod does not name equals the client's, byte for byte.
3. **Rows** through the two commands' public entries with synthetic files: a mod with a document only (as today), with a glTF model, with a glTF motion, with a PNG; an edit past the tolerance (exit 1, the entry named); an unchanged entry that differs (exit 1); an importer's refusal carried through by name.
4. **The measured loop,** with your build: the moved arm armour of Leo (BLENDER-LOOP-1's `out/run_loop.txt` has the export options and the 1 cm move) and one edited motion of `np400000_co` (MOTION-IMPORT-NODES-1's edit), each from the edited glTF to a built archive and a `mod check` line, in one `mod build` and one `mod check`.
5. **The README:** the loop for a model and a motion in the commands a modder types.

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/model-vertex-1` (idle and clean, its build warm): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c mod-check-1 main` (main is 6fd9ab2 or later). Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` in every cargo call, and run the xtask as `cargo run --target-dir C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1/xtask --locked -p xtask -- <task>`. Blender 5.3 is `C:/Tools/blender-5.3`, headless with `-b`. Scratch goes under your agent worktree's `target/scratch/mod-check-1/`; anything a handoff cites is committed under `specs/037-client-explorer/research/mod-check-1/` on your agent worktree's branch. Exported game data stays in scratch and is never committed.

The explorer's `AGENTS.md` binds you (read its Commands and Tests sections as they are on main): comments state what the code is now, with no reference to the reconstructor, task ids or provenance; development tooling stays out of the product crates; tests sit in `tests/`, as rstest tables, through public entries; no Python in the product, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file. A new test is a unit row or a row over named files. An implementer's commit that takes `AGENTS.md` is refused: leave a change to it uncommitted in the lane and name it in the handoff.

## Gates (each with its seconds; say yours in the handoff)

- the xtask's `check`: 146 s warm, about 310 s cold; it runs no client suite;
- your own rows: seconds;
- the measured loop of step 4: a few minutes;
- the xtask's `conformance <family>` only for a family whose row you changed. Never the unfiltered `conformance` (the milestone run).

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. The machine may restart at any time: commit after each step and keep the handoff current.

## Done

- `mod build` from a glTF model, a glTF motion and a PNG; `mod check` with its three facts and its tolerance;
- the rows; the README's loop;
- the measured loop's two `mod check` lines;
- the three cells of the table, each "works" or still "missing" with what is missing;
- the tip, holding main, with its `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-check-1/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit): what is done, each gate with its seconds, what is left, and no proposal that names no cell or class it moves.
