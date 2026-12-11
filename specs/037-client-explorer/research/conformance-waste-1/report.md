
1. EDIT-COLOR-APPLY-2's gate took 4,399 s; 4,080 s was the conformance step and 310 s everything else (recorded, `gate.log`).
2. Cost: 256 runs with the client folder set took 72.1 wall-hours from 11-30 to 12-03 (measured from transcripts).
3. Verdicts for 141 tests: 3 verify-covers, 55 unit, 42 milestone, 41 package.
4. The package gate is `cargo xtask check` with no client suite, plus the touched family's rows.
5. Cause: the coordinator's briefs made the whole suite each package's gate and asked each feature for another whole-client row.

## Timeline (`timeline.tsv`)
- **Start:** first test at 0603799, 11-30 12:56Z.
- **Growth, 11-30 to 12-03:** 4, 16, 42, 88 test functions at each day's end (141 libtest names); `every_` walks 2, 11, 21, 36.
- **Decision points:**
  - `e1-containers.md:13` (11-30): "unit tests … plus conformance tests on the real client folder".
  - `xfs-1.md:13` and `texture-1.md:13` (12-01): "its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR`", the first unconditional line.
  - 87a4157 (12-03 06:38Z) made it a release step of `check`.
- **Briefs:** 87 of 151 name the variable; 71 of 151 ask for a conformance row, test or print.
- **Largest adders:** 9ac99eb collision-gltf-1 (+3 `every_`); abca1aa, 02e6b64 and 3a8989d (+2 each); six at +1 (`scripts/out/timeline_summary.txt`).

## Cost (`runs.tsv`, measured)
| day | runs | wall h | runs past 20 min (median s) | gate share of agents' span | merges |
|---|---|---|---|---|---|
| 11-30 | 32 | 4.1 | 4 (1,543) | 29% | 5 |
| 12-01 | 64 | 16.9 | 26 (1,532) | 45% | 19 |
| 12-02 | 46 | 13.1 | 15 (1,655) | 55% | 15 |
| 12-03 | 114 | 38.0 | 47 (2,193) | 49% | 35 |

- Merges per day did not fall, because more lanes ran.
- Median gate time per agent rose from 25 to 82 minutes.
- 19 runs have no end found and are not in the hours.

## Verdicts (`tests.tsv`)
| verdict | tests | recorded solo wall |
|---|---|---|
| verify-covers | 3 | 179 s (635 s before the speed cuts) |
| unit | 55 names, 7 functions | none recorded |
| milestone | 42 | 1,255 s over the 15 with a wall |
| package | 41 names, 33 functions | 4.2 s over the 4 with a wall |

All three verify-covers bodies were read against `verify.rs`. Leaving the package gate frees the whole 4,080 s step.

## Gate
- **Package:** `cargo xtask check` = schemas 0.5 s, lint 38.5 s, deny 5.6 s, coverage 265 s (239 s is its instrumented build): 310 s recorded under load.
- **Family rows:** `cargo xtask conformance <family>` for non-ignored rows.
- **Reader packages:** add `verify` (85 s, recorded by RETHINK-037).
- **Milestone, on main only:** `check`, `verify`, and the suite with `--include-ignored`.

## Cause
The briefs made "check with `DDON_CLIENT_DIR` set green" every package's Done line and asked each feature for a conformance row or print, so each added an `every_` walk. When the wall hurt, the coordinator filed speed packages (B119, B2045, B2051, B2079) instead of applying the existing rule: no whole run per package, tests well under a second. The explorer's `AGENTS.md` calls `check` "the whole gate" and has no package or milestone split.

**Rule for a hook:** `lint` refuses a conformance test that calls `walked()` without `#[ignore = "milestone: <reason>"]`, with an allowlist that only shrinks.

## Not verified
- The 29 canary rows' solo walls: "under 5 s" is an estimate.
- Whether an existing unit row matches each `unit` verdict; only the files exist.
- The gate share is an upper bound, since background runs overlap other work.
- A debug `cargo xtask test` wall.
- Step 6 was not done: the `steps.json` wall units are inconsistent.

## Change list (explorer main 4242782)
1. **Delete:**
   - `crates/ddon-client-fs/tests/conformance.rs`, whole.
   - `enemy.rs::the_erosion_and_bit_tables_write_back`.
   - In `main.rs::every_loose_file_of_a_known_class_round_trips`, the `verify::verify` half. Keep `cross_every_file` and the family counts as one ignored test.
2. **Mark `#[ignore = "milestone: …"]`:** every `milestone` row of `tests.tsv`.
   - All tests in `archive`, `dependencies`, `item`, `material`, `modding`, `model_gltf` (with `colors`), `shader`, `sound`, `text`, `texture`, `texture_paths`, `vertex`.
   - The `every_` and over-5 s rows in `camera`, `collision`, `edit`, `enemy`, `font_export`, `gui`, `montage_color`, `motion`, `parts`, `pose`, `scheduler`, `stage` (`every_ranged…`), and `main.rs` (json/yaml).
   - `stage_deps::every_stage_s…`, which is on main but was not in the judged run.
3. **Move to unit tests, or ignore until moved:**
   - `motion_relayout.rs` (4) to `ddon-client/tests/motion_relayout.rs`.
   - `pose::a_limb_solves…` (49 cases) to `tests/pose.rs`.
   - `motion::a_joint_turned…` to `tests/motion_codec.rs`.
   - `font_export::a_glyph_added…` to `ddon-cli/tests/fonts.rs`.
4. **Keep as package rows:** the rest. They take the rom from `ClientFolder`, never `walked()`, except the four recorded ones: unread ratchet, `model` ranged, `stage` scheduler and navigation.
5. **xtask:**
   - `main.rs` `Task::Check` drops the `("conformance", …)` step.
   - `check.rs::conformance_step` takes filters, uses `-p ddon-cli` only, and passes `--include-ignored` only with no filter.
   - Add the lint rule above.
6. **`AGENTS.md`:**
   - Lines 8-12: `check` is the package gate with no client suite; `conformance <family>` and `verify` are named, each with its seconds.
   - Lines 88-92: a conformance row reads named files or a stated sample; a walk of every file is `#[ignore]` with its reason and runs at a milestone.

Files are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/conformance-waste-1/`:
- timeline.tsv
- runs.tsv
- tests.tsv
- scripts/
