Slots: none.

# Brief: plan-STAGE-READERS-1: the stage's hub files read byte for byte: rStageInfo, rOmParam, rStageList, and rScheduler's tracks as typed values (037 B79)

Role: implementer, plan-STAGE-READERS-1. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user, 2026-12-02: "What about scene / map exports and reconstructions? … the white dragon temple city should be a suitable example." SCENE-EXPORT-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scene-export-research-1/report.md` §1) traced stage 200 (the White Dragon Temple) with Python scripts through four links the explorer cannot read: the hub `st0200.sti` (24 references), the object catalogue `pmparam.omp` (unit id → model), the stage list `stage_list.slt` (number → name), and the scheduler's resource values (86 scenery model paths, 129 light units), which today stay bytes. rNavigationMesh, B79's fourth class, is its own package (NAV-READ-1): 438 files, 91,616,023 bytes (measured: `research/prep4-readers/census.md`), too large for this box beside the others.

## Where you work

A new explorer worktree, disjoint from every running package (MODEL-IBM-1 in `core-1`, PARTS-DISPLAY-1 in `montage-1`): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/stage-readers-1 -b stage-readers-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1` in every cargo and xtask call. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-readers-1/`. Work only in your worktree, with absolute paths; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; a layout cites its source by header or function (`rStageInfo::load`, `rOmParam::load`); comments state what the code is now (no reconstructor, task id, count or provenance); tests live in `tests/`, drive public entries and are rstest tables; no Python. Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

How a class is added (after CRATES-1): a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]`, one line in `crates/ddon-client/src/catalog.rs`'s `resources!` table, a module line in `lib.rs`, its `Ps4Route`, its conformance family. Shapes to copy: `stage_adjoin.rs`, `scheduler.rs` with `pc32/scheduler.rs`, `tests/conformance/stage.rs`. Facts: the class pages `D:/ddon-data-s2/docs/reference/resource-classes/stage-and-map/{rStageInfo,rStageList}.md`, `game-data-tables/rOmParam.md`, `event-and-camera/rScheduler.md` (each names its load, save and read order), the reconstruction sources `D:/ddon-data-s2/recompilation/src` and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (read only). Write hand modules, **not** through the tbl2 generator: PREP4-READERS' FRAMED-1 and TABLES-REST-1 own `xtask/src/tbl2/**`, and FRAMED-1 skips `sti`.

## Do

1. **Measure first** (a conformance print): the loose files per class, 0 read today: `.sti` 293, `.omp` 2, `.slt` 1, `.sdl` 2,476 (measured: `research/scripts/prep4-scene/counts.sh`, 2026-12-02).
2. **rStageInfo** (`ddon_client::stage_info`, `.sti`, magic `sti\0`, `DATA_VERSION` 81 (measured: `rStageInfo.md`, Version row)): every reference member (`mprModel` @0x78 and the rest, by the page's table) typed as a class and a path, the type RESOLVE-1's `ResourceKey::Path { path, type_id }` will take (define a small `ResourcePath { type_id, path }` in the domain if RESOLVE-1 has not landed, and say so in the handoff). 293 of 293 byte for byte.
3. **rOmParam** (`ddon_client::om_param`, `.omp`, 351-byte records (measured: scene research §1)): a `cResPath` is one `u64`, the class's DTI id in the high word and jamcrc of the path in the low word (`0x58a15856 << 32 | jamcrc(path)` for rModel: 83 of 83 of stage 200's non-zero ids hash to an entry (measured: scene research §1, `omparam_probe.py`)); type it as a resource id (`ResourceId(u64)` with accessors `type_id()` and `path_crc()`). Accessor `by_om_id(id)`. 2 of 2 byte for byte. If PREP4-READERS' TABLES-REST-1 lands first and has taken rOmParam (its draft says it may), add only the accessor and the id type.
4. **rStageList** (`ddon_client::stage_list`, `.slt`): 1 of 1 byte for byte; accessor stage number → `{ message index, type }`. Stage 200 has message index 1 and `STAGE_TYPE_LOBBY` (measured: scene research §1, through ddon-extractor's JSON: the explorer's reader now decides).
5. **rScheduler values:** a read accessor over today's `Scheduler` (`scheduler.rs`, new `scheduler/tracks.rs`), no change to the write: `units()` gives each `UNIT`/`SYSTEM` track's name and DTI id, and its child property tracks with name and typed values (int, float, vector, bool, matrix, string, and resource as `(type_id, path)`). The PC layout is a 0x18-byte header and 32-byte tracks, a resource value a `meta_data` offset to a `u32` DTI id then the path (`rScheduler.h`; `pc32/scheduler.rs` already places them). **Data checks reported as warnings** over all 2,476 `.sdl`: each offset inside the block, each string NUL-ended, each resource DTI id a known class.
6. **Tests:** rstest tables per class: empty and one record; each reference member null and set; a `cResPath` of 0; each scheduler value type; an offset past the block (refused by name); an unknown version kept as `Unknown`.

## Files

New `crates/ddon-client/src/{stage_info,om_param,stage_list}.rs`, new `crates/ddon-client/src/scheduler/tracks.rs`, `scheduler.rs` (its `mod`/`pub use` lines), `lib.rs` and `catalog.rs` (lines), new `crates/ddon-client/tests/{stage_info,om_param,stage_list,scheduler_tracks}.rs`, `crates/ddon-cli/tests/conformance/stage.rs` (its class lines and the stage-200 checks).

## Never

- A model chosen by a file-name rule: 3 of stage 200's 83 object units break it (`om502612` → `om522612.mod`; measured: scene research §1).
- B38 MOD-BYTES-1's decoding of the scheduler's data: if it lands first, keep its API.

## Done

- `.sti` 293 of 293, `.omp` 2 of 2, `.slt` 1 of 1 byte for byte, and crossed PC → PS4 → PC where the route says so.
- **Stage 200 in the conformance test, on named files:** `st0200.sti`'s 24 references, each class and path as the research's §1 lists them; rOmParam unit 502612's model id resolving to `om522612`; `stage_list.slt` record 200 → message 1; the scheduler accessor on `lb000_m00.sdl` gives 925 tracks, 90 units and the 86 model paths (74 `lb000_00_mdNN`, 3 water, 9 shadow) and on `lb000_l00.sdl` 129 light units (99 BlinkPointLight, 19 DayNightPointLight, 5 PointLightExt, 5 SpotLightExt, 1 Shadow) (measured: scene research §1). Stage 200's files lie loose beside their archives (`stage/st0200/st0200/scr/lb/lb000/sdl/lb000_m00.sdl`, `stage/st0200/lot/`; measured: `counts.sh`), so the test reads them as the whole-folder walk does.
- **The event canary** (EVENT-RESEARCH-1, B1981 builds the edit half on this accessor): the accessor on `rom/event/st0120/st0120ev045.arc`'s timeline `st0120ev045.sdl` gives its uOfsMotionCamera unit (keys `mpCameraList`, `mCut`, `mFrame`), its uGUITelop unit (`MessageResource`, `MessageIndex`) and its uDDOActorModelPl units (`mpMotionList`, `mOffsetPos`), matching `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/scene-export-research-1/sdl_probe.py`; the warnings run over the 538 event `.sdl` as well (report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/event-research-1/report.md` §1).
- Step 5's warnings with counts.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
