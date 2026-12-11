# plan-MOD-CHECK-1 (037 B2098): handoff

Implementer, 2026-12-03 22:51 UTC to 2026-12-04 00:15 UTC (1 h 24 of the 3 h box; ended on the coordinator's wrap-up, with the package's Done list complete).

## What moved

The mod route's table (four object kinds by six steps): cells that work without a limit, **7 of 24 to 10 of 24**. The three cells are step 6, the proof:

| Cell | State | Evidence |
|---|---|---|
| Character, step 6 | **works** | `mod check` on Leo's arm armour, exit 0: `largest position distance 0.0007 cm` over 1,358 vertices of 5 primitives |
| Motion, step 6 | **works** | `mod check` on motion 6 of `np400000_co`, exit 0: `largest rotation 0.1312 degrees`, `largest translation 0.0000 cm` over 60 channels |
| Enemy, step 6 | **works** | `mod check` on the goblin's model and motion 1 of `em010100_co`, exit 0: 0.0042 cm over 7,774 vertices; 0.0560 degrees over 48 channels; 255 of 255 entries read back, 253 of 253 unchanged byte for byte |

Step 5 is one command: `mod build` takes the edited glTF or PNG itself (it was `replace`, `mod diff`, `mod build`). The character's and the motion's step 5 cells already counted as "works"; the enemy's step 5 was "unavailable (not run)" and now ran (exit 0), which I leave to the coordinator to count: its motion edits meet step 4's limits (below), so I count it in none of the 10.

No class of the round-trip count moves.

## The explorer branch

`D:/ddon-client-explorer-wt/model-vertex-1`, branch `mod-check-1`, tip **63ef475** (signed, lane clean), which holds main 388a6f2 (FIXED-RECORDS-1): `git merge-tree --write-tree main HEAD` = `e2fccee2795df8568c4c7ca4a621b83b6e8e69ed`, the tip's own tree, no conflict.

| Commit | What |
|---|---|
| 13ed13c | `mod build` takes the edited file itself, and `mod check` proves the built archives |
| db3046a | `mod check`: a camera by where its eye and target are; the README's loop from Blender to a checked archive |
| 63ef475 | Merge of main (FIXED-RECORDS-1) into the branch; no file in common |

Nothing pushed. No change to the explorer's `AGENTS.md`.

### The commands

- **`mod build <mod> --client <rom> --out <dir> [--effect <mfx>]`**: a manifest entry's `document` may be the edited file: a glTF or GLB for a model (`rModel`), a motion list (`rMotionList`) or a camera list (`rCameraList`), chosen by the entry's class; a PNG for a texture (`rTexture`); or the JSON or YAML document as before. An optional `sidecar` key names the sidecar; without it the importer's default name beside the document is read. Each file goes through its importer's own function (`model::ImportFiles::import`, `motion::import_files`, `camera::import_files`, `texture::import_files`, which the importer commands call too): one route. The importer's notes print as `note\t<document>\t<note>`; a refusal is a finding by name and exit 1.
- **`mod check <mod> <built archives> --client <rom>`** with `--position-tolerance` (0.01 cm), `--rotation-tolerance` (0.5 degrees), `--translation-tolerance` (0.01 cm), `--texel-tolerance` (32 of 255): per file one line with the distance in the kind's unit; per archive `read-back N of M entries` and `unchanged S of T entries byte for byte`; exit 1 with one finding per entry past its tolerance, entry that does not read back, or unnamed entry that differs from the client's.
  - model: the largest distance between a vertex of the edited document and the same vertex of the built model's re-export;
  - motion: the largest rotation angle and translation at each frame of 30 a second, over the channels both documents drive;
  - camera: the eye's and the target's translations (the camera's rotation follows from the two);
  - texture: the differing texels and the largest channel difference;
  - document: identical or not.

### The rows

`crates/ddon-cli/tests/mod_check.rs`, 18 rows through `ddon_cli::run`, on a synthetic client (no game file): five kinds built and checked (document, glTF model, glTF motion, PNG, glTF camera); eight failures naming the entry (a vertex, a rotation, a texel and an eye past tolerance; a document that differs; an unchanged entry that differs; an archive never built; a named entry that cannot be compared, one finding); five refusals carried through by name (a `D_MOTION` track not applied, a model without its sidecar, a glTF for a table's entry, a PNG of another size, a motion sidecar for a model).

### The README

`README.md`: `mod build`'s and `mod check`'s rows, and the section "A mod from an edit in Blender": the export commands, Blender's three export options, the mod's folder and manifest, `mod build`, `mod check` and its lines, for a model and a motion.

## Gates

| Gate | Seconds | Result |
|---|---|---|
| `cargo run … -p xtask -- check` on db3046a | 522 in its steps (schemas 1.0, lint 20.8, deny 3.7, coverage 496.8), and 124 building the xtask | exit 0; ddon-cli 84.4 %, workspace 87.7 % |
| the same on the tip 63ef475 (merged main) | 530 in all (schemas 0.3, lint 95.3, deny 3.5, coverage 249.3, the rest building the xtask) | exit 0; ddon-cli 84.4 %, ddon-client 90.4 %, workspace 87.8 % |
| `cargo test -p ddon-cli --test mod_check` | 0.24 | 18 passed |
| `--test modding`, `--test camera` | under 1 each | 14 and 4 passed |
| the measured loop (`scripts/run_loop.sh`) | first run: exports 57, Blender 6, `mod build` 1, `mod check` 0; second run: Blender 16, `mod build` 7, `mod check` 2 | both exit 0; the control exit 1 |
| the enemy loop (`scripts/run_loop_enemy.sh`) | about 75 a run | motion 1: exit 0; motion 0: `mod build` exit 1 by name |

No conformance family's row changed, so no `conformance <family>` ran. The unfiltered `conformance` did not run.

## The measured loop

`scripts/run_loop.sh` (output: `out/run_loop.txt`), a release build of the branch from before the merge and before the fix named below (built 23:29 UTC), Blender 5.3, the client `D:/DDON_02030004/nativePC/rom` read only. One `mod build` (exit 0, `built 2 archives 2 files`) and one `mod check` (exit 0):

```
model	armor/aa200000_00.arc	obj/aa/aa200000/model/aa200000_00.mod	primitives 5	vertices 1358	largest position distance 0.0007 cm	tolerance 0.01 cm
read-back	armor/aa200000_00.arc	9 of 9 entries
unchanged	armor/aa200000_00.arc	8 of 8 entries byte for byte
motion	npc/npc_co_full.arc	obj/np/np400000/motion/np400000_co/np400000_co.lmt	animations 1	channels 60	largest rotation 0.1312 degrees	tolerance 0.5 degrees	largest translation 0.0000 cm	tolerance 0.01 cm
read-back	npc/npc_co_full.arc	18 of 18 entries
unchanged	npc/npc_co_full.arc	17 of 17 entries byte for byte
checked	2 archives	2 files
```

The control, the client's own archives given as the built ones: exit 1, `a rotation lies 19.9999 degrees from the edited document's, past the 0.5 degrees of --rotation-tolerance` and `primitive 0 has 558 vertices in the document and 551 in the model`.

The enemy (`scripts/run_loop_enemy.sh`, output: `out/run_loop_enemy.txt`), the goblin `EM/EM010100.arc`, its largest mesh moved 1 cm and the bone `joint_20` of motion 1 turned 10 degrees, one `mod build` and one `mod check`, both exit 0:

```
model	EM/EM010100.arc	obj/em/em010100/model/em010100.mod	primitives 33	vertices 7774	largest position distance 0.0042 cm	tolerance 0.01 cm
motion	EM/EM010100.arc	obj/em/em010100/motion/em010100_co/em010100_co.lmt	animations 1	channels 48	largest rotation 0.0560 degrees	tolerance 0.5 degrees	largest translation 0.0000 cm	tolerance 0.01 cm
read-back	EM/EM010100.arc	255 of 255 entries
unchanged	EM/EM010100.arc	253 of 253 entries byte for byte
```

## What was not measured, and the limits

- **The loops ran on the build before the merge of main and before one fix.** The tip adds main's eight classes (which `read-back` would now also round-trip where an archive holds them) and the fix that keeps a named entry out of the unchanged count when its comparison fails (in the control's armour archive the old build printed `unchanged 9 of 9`; the tip's row `a_named_entry_that_cannot_be_compared` covers it). A release build at the tip was started and stopped at the wrap-up; the loops were not run again. One run of each script on a tip build (about 8 minutes to build, 30 and 75 seconds to run) is the measurement left open; until then the lines above are the earlier build's.
- Nothing ran in the game: `mod check` proves the archive against the edit, not the game's display of it.
- The manifest, with each `base_sha256`, is still written by hand (the scripts use `sha256sum`).
- The default position tolerance of 0.01 cm can lie under a large model's quantisation step; the option raises it. The goblin's 0.0042 cm is within it.
- A PNG gives a texture's first layer and its colour only.
- A camera is compared by its eye's and target's translations; the field of view is not compared.
- A motion is compared over the channels both documents drive; scale is not compared.
- The enemy's motion edits meet the importer's own limits, which are step 4's cell and stay a limit: motion 0 of `em010100_co` shares tracks (`D_MOTION`), so `mod build` exits 1 with 22 findings by name; turning the root `joint_0` of motion 1 made one limb not-applied. A bone without children built and checked.

## Leftovers (nothing deleted by hand)

- `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-af467455e2509b0d3/target/scratch/mod-check-1/`: the loops' exports and built archives (game-derived, gitignored, not committed), the gates' logs `check-1.log` and `check-2.log`, one-off edit scripts.
- `C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1/release/`: the release build of before the merge; the stopped build may have left partial artefacts that the next `cargo build --release` completes.

## Proposals

None. The one open step above (the loops on a tip build) moves no cell: it measures the three already counted on the tip's build.
