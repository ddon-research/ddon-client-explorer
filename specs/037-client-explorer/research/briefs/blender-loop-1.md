Slots: none.

# Brief: plan-BLENDER-LOOP-1: a model edited in Blender comes back whole (037 B2097; the mod route's package 1)

Role: implementer, plan-BLENDER-LOOP-1. Backlog B2097 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

The mod route is measured as a table of four object kinds (character, stage, motion, enemy) by six steps of a modder's loop: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md`. Its number: 4 of 24 cells work without a limit, 9 with a named limit. This package closes the character's steps 3 (edit and write back from Blender) and 4 (import), and the enemy's step 3: three cells from "limit" to "works". It moves no class of the round-trip count (260 of 291); it is the one lane beside that plan.

What the research measured on Leo (n0005), with its scripts under `research/mod-route-1/scripts/` (`run_blender_model.sh`, `blender_edit_model.py`, `model_counts.py`, `compare_positions.py`; outputs in `out/`):

- Blender's default glTF export is refused twice by name: first "primitive N: no _OCCLUSION attribute, which the input layout needs", then "no TANGENT attribute". With `export_attributes`, `export_all_influences` and `export_tangents` the import succeeds. No refusal names the option, and the README names none.
- The import then drops, with no line, every primitive the view does not draw: the body goes from 29 primitives to 19 (5,141 vertices to 3,997) and the arm armour from 6 to 5. The sidecar marks exactly those (7 `lower_lod` and 3 `not_in_default_pass` on the body, 1 on the arm). Blender imports no mesh that no node names, and `import/buffers.rs` drops a primitive the document lacks.
- The drawn primitives survive, and a 1 cm move comes back as 0.9993 cm.
- The explorer's own Blender test (`tests/model_blender.rs`) passes `export_attributes` and `export_all_influences` and no `export_tangents`, so it does not cover a layout with tangents.

## Do

1. **Nothing is dropped without a line.** A primitive the sidecar marks as not drawn (`lower_lod`, `not_in_default_pass`) whose mesh the document lacks is kept as the original model holds it; if the original is not at hand, the import is refused by name. A drawn primitive the document lacks is reported by name (a deletion the modder made), never silently. Find first how the import reaches the original's bytes today (the sidecar, the `--client` folder, the effect file it already needs) and extend that route; add no second one.
2. **Each attribute refusal names the Blender export option it needs:** `_OCCLUSION` and the other custom attributes (`export_attributes`), `TANGENT` (`export_tangents`), the joint influences (`export_all_influences`).
3. **The README** names the three options for models and the 30 frames a second for motions (Blender's default 24 is refused by name).
4. **The Blender test** runs on a layout with tangents and on a model with a primitive the view does not draw: the unedited round trip keeps every primitive, and one moved mesh comes back moved.
5. **Rows** through the import's public entry: a document lacking a not-drawn primitive (kept), lacking it with no original at hand (refused by name), lacking a drawn primitive (reported), each attribute absent (its refusal names the option).

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/model-vertex-1` (idle and clean): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c blender-loop-1 main` (main is 2d65f6d or later). Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` in every cargo call. The `cargo xtask` alias builds into the checkout's own `target/xtask` whatever that variable says: run the xtask as `cargo run --target-dir C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1/xtask --locked -p xtask -- <task>`. Blender 5.3 is `C:/Tools/blender-5.3` and runs headless with `-b`. Scratch goes under your agent worktree's `target/scratch/blender-loop-1/`; anything a handoff cites is committed under `specs/037-client-explorer/research/blender-loop-1/` on your agent worktree's branch. Exported game data (glTF, textures) stays in scratch and is never committed.

The explorer's `AGENTS.md` binds you: comments state what the code is now, with no reference to the reconstructor, task ids or provenance; development tooling stays out of the product crates; tests sit in `tests/`, as rstest tables, through public entries; no Python in the product, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file.

## Gates (each with its seconds; say yours in the handoff)

- `cargo xtask check` (through the `cargo run ... -p xtask -- check` form) with `DDON_CLIENT_DIR` **unset**: about 310 s. Never set the variable for this command or for a whole-workspace `cargo test`: on main as it stands that runs the whole-client suite, about 68 minutes, which no package runs.
- your own rows and the Blender test: seconds to a few minutes.
- the measured loop on Leo, from the research's scripts with your build: the body and the arm armour, each unedited and with one mesh moved 1 cm.
- CONFORMANCE-GATE-1 is taking the whole-client suite out of the check; when it is on main, merge main and use its `cargo xtask conformance model_gltf` only if you changed a row there.

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. The machine may restart at any time: commit after each step and keep the handoff current.

## Done

- Leo's body, moved 1 cm in Blender 5.3 and imported, keeps 29 of 29 primitives; the arm armour 6 of 6; the unedited round trip of each keeps every primitive;
- Blender's default export is refused with the option named, for each of the three;
- the rows, the Blender test on tangents and a not-drawn primitive, the README lines;
- the three cells of the table, each "works" or still "limit" with the limit named;
- the tip, holding main, with its `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/blender-loop-1/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit): what is done, each gate with its seconds, what is left, and no proposal that names no cell or class it moves.
