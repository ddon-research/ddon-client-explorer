# CONFORMANCE-SPEED-2 (037 B2051): handoff

Tip: `conformance-speed-2` at 4d5ac54 in `D:/ddon-client-explorer-wt/stage-readers-1`: the
cut (55f8698, 8493f84), main 7050c64 merged (d7d4213), then main 7332310 (MOTION-RELAYOUT-1)
merged (4d5ac54), both clean and signed. Nothing pushed.

`cargo xtask check` with the client folder **passed on d7d4213** (17:50 to 18:59, 4,116 s):
schemas 0.3 s, lint 80 s, deny 4 s, coverage 288 s, conformance 3,638 s (ddon-cli's suite 135
tests in 2,594 s, ddon-client-fs's 82 s, the rest the release rebuild after the merge). On
4d5ac54 the delta alone runs (the coordinator's ruling): `cargo check --workspace
--all-targets`, `cargo xtask schemas`, `cargo xtask lint`, and the cut tests with the unread
ratchet in release (`target/scratch/conformance-speed-2/delta.sh`). **All passed on 4d5ac54**: check 259 s,
schemas 235 s (no file changed), lint 171 s, and the 18 cut, unread and shader_pick tests in
release (`--test-threads 1`), with these solo times: round trip 161.6 s, Leo 138.7 s, shader
6.9 s, model 3.0 s, stage's scheduler 0.10 s, its navigation meshes 0.15 s, unread 0.15 s.
Leo's 139 s against 50 s at 55f8698 is the machine's load (the code is the same).
`git merge-tree --write-tree main conformance-speed-2` against main 7332310: clean, tree
ee38812.

## What changed

Every loop below now maps its files on rayon into an ordered `Vec` (rayon's `collect` keeps the
input's order), then replays the original counts, prints and assertions serially in that order:
the same lines, the same messages, the first failure the first in path (or list) order.

- `crates/ddon-cli/src/verify.rs` (product code): `classes` (the per-file round trip behind
  `verify` and `report`) and `unread_extensions` (the size read per unread file). The report's
  rows and `first_failure` are unchanged; the CLI's tests are green in the check.
- `tests/conformance/main.rs`: `version_statuses` (each versioned file read again).
- `tests/conformance/shader.rs`: the archive's packages read and written in parallel; each
  package's `shader extract`/`pack` and `shader hlsl` in parallel (`check_packages`, a `Checked`
  result replayed in archive order); the models' input-layout resolution (`resolve`) in
  parallel.
- `tests/conformance/stage.rs`: `every_scheduler_s_data_is_checked` and
  `every_navigation_mesh_s_data_is_checked`.
- `tests/conformance/dependencies.rs`: `leo_s_models_export_with_the_client_alone`, its 15
  exports in parallel (`export_with_the_client`).
- `model.rs` was already parallel (`every_file_writes_back_stripped`): 4.5 s solo, untouched.

## Step 1: solo walls, before (main 23a68b7)

The release binary, `--test-threads 1 --report-time`, one process, the board's agents running
beside it. The folder walk is in the first test (archive). 120 tests, 2,104 s in all.

| solo s | test |
|---:|---|
| 692.0 | archive::every_archive_packs_back_from_its_extraction (with the walk; already parallel) |
| 596.2 | every_loose_file_of_a_known_class_round_trips |
| 173.1 | dependencies::leo_s_models_export_with_the_client_alone |
| 111.8 | every_loose_file_imports_back_from_its_json_and_yaml_export (already parallel) |
| 89.2 | texture::every_texture_comes_back_from_its_dds_byte_for_byte |
| 49.2 | texture::a_sample_of_each_format_comes_back_from_its_png_within_its_tolerance |
| 48.8 | model_gltf::every_model_round_trips_through_gltf_byte_for_byte |
| 42.7 | texture_paths::every_model_s_texture_paths_are_found_or_named_by_class |
| 32.9 | motion::leo_s_lists_come_back_byte_for_byte_on_his_body |
| 32.7 | shader::the_shader_files_round_trip_and_the_models_layouts_resolve |
| 30.6 | dependencies::every_model_s_dependencies_resolve_through_the_index |
| 23.5 | texture_paths::leo_s_models_find_every_texture_with_the_client_alone |
| 22.9 | model_gltf::every_model_exports_to_gltf_that_validates |
| 20.9 | texture_paths::an_effect_model_finds_its_textures_in_its_archive_and_in_index_order |
| 17.3 | motion::every_motion_list_s_tracks_read_decode_and_encode_back |
| 16.4 | modding::a_sample_of_archives_round_trips_an_edit_through_mod_build_and_mod_diff |
| < 11 | the other 104 tests |

The whole table: `target/scratch/conformance-speed-2/solo-table.md` in agent worktree
a835b6e7764a3684f.

Shader's 980 to 1,513 s in the suite is not its own cost (33 s solo): its serial loop waited
behind the other tests' rayon jobs.

## Before and after, solo

The after binary ran the cut tests in one process with `camera::every_camera_list…` first to
take the walk (10 s), so neither side's figures below hold the walk.

| test | before s | after s |
|---|---:|---:|
| every_loose_file_of_a_known_class_round_trips | 596.2 | 140.8 |
| dependencies::leo_s_models_export_with_the_client_alone | 173.1 | 49.9 |
| shader::the_shader_files_round_trip_and_the_models_layouts_resolve | 32.7 | 6.7 |
| model::every_ranged_file_writes_back_without_its_derived_fields (untouched) | 4.5 | 3.0 |
| stage::every_scheduler_s_data_is_checked | 1.2 | 0.2 |
| stage::every_navigation_mesh_s_data_is_checked | 1.0 | 0.3 |
| the_classes_with_files_and_no_reader_only_fall | 2.0 | 0.7 |

The after run's 329 stderr lines all appear, in the same order, in the before run's
(`subseq.py`): no printed line changed.

## Plants (temporary, reverted with `git restore`, never committed)

- verify: the test's `Files::read` cut `st0200_s.gpl` and `st0200_p.gpl` (rLayoutGroupParamList)
  to half: the test failed with rLayoutGroupParamList's `first_failure`
  `stage\st0200\st0200\scr\st0200\etc\st0200_p.gpl: … runs past the end`, the first of the two
  in path order, as the serial walk reports it.
- Leo: models 2 and 9 pointed at a missing file: the failure lists bd110000.mod then
  wp300014.mod, LEO's order.
- shader: the first package's magic flipped: the test failed with
  `sc\DX9\root: Err(Refused("…in.spkg: the magic is 4935852 at byte 0x0"))`, after that
  package's report line.
- stage's scheduler and navigation checks name no file in their messages (`expect("reads")`),
  before or after; they replay in path order, so the first failure is the same one.

## Gates on 8493f84 (before the merges)

schemas, lint, deny and coverage passed (workspace 86.8%); the conformance step was stopped
for an announced restart that did not come, then the whole check passed on d7d4213 (above).

## Suite wall

Before: the conformance step on main's recent packages (the brief): 2,022 s (SCENERY-READ-1)
to 2,866 s; the serial sum of the before binary (120 tests), 2,104 s.

After, on d7d4213: ddon-cli's suite 2,594 s for 135 tests (SHADER-PICK-1 and COLLISION added
15), inside a 3,638 s step that holds the rebuild. **The suite's wall did not fall.** I did not
measure the machine's load, so it may not match step 1's: other agents' checks and builds ran
beside it, and the parallel suite took longer than the before binary's own serial sum. The cut tests lose 616 s of solo work
(596 + 173 + 33 → 141 + 50 + 7), but in the suite every test shares one rayon pool and the CPU,
so the wall is the pool's total work; parallelising a loop that was already alone on its
libtest thread only moves its work into the shared pool. What the suite's wall needs is less
work: archive's repack (692 s solo, half the suite's CPU) and the round trip's 141 s.

## Next, for a fresh agent

```sh
git -C D:/ddon-client-explorer-wt/stage-readers-1 switch conformance-speed-2
# in that folder, with the lane's target:
DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom \
CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1 \
cargo xtask check
```

Its last step (`conformance`) is the one still to pass, and its time is the suite's after wall.
Merge main (7050c64, clean) first if the landing wants the merged tree gated.

## Left

- archive (692 s solo with the walk) is parallel already; its cost is the CLI's extract and
  pack per archive. every_loose_file_of_a_known_class_round_trips still holds 141 s.
- SHADER-PICK-1 landed on main meanwhile; merge-tree is clean, but its shader family has not
  run beside this cut.
