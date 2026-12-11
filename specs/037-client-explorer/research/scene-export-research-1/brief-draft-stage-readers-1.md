Slots: none.

# Brief: plan-STAGE-READERS-1: the stage's own files read and written byte for byte: rStageInfo, rOmParam, rStageList, rNavigationMesh, and the scheduler's tracks as values (037 B64)

Role: implementer, plan-STAGE-READERS-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: SCENE-EXPORT-RESEARCH-1 (`research/scene-export-research-1/report.md` §1) traced stage 200, the White Dragon Temple, from its stage number to every file it needs. Five links of that tree go through files the explorer cannot read today:
- `st0200.sti` (rStageInfo) is the stage's hub: 24 references to the schedulers, collisions, navigation, zones, weather and start positions.
- `pmparam.omp` (rOmParam, 1,943 records) maps a layout's object unit id to its model and collision. The research proved this on all 83 object models of the stage.
- `stage_list.slt` (rStageList, 371 records) maps a stage number to its name.
- `lb000_nav.nav` (rNavigationMesh) is the walkable mesh.
- The model and light schedulers (`.sdl`) are read today, but their values stay as offsets into a byte block. The 86 scenery models and 128 lights are reachable only through a research script (`scripts/scene-export-research-1/sdl_probe.py`).

## Where you work

The explorer's readers lane. Take a new worktree from `main`: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/stage-readers-1 -b stage-readers-1 main`, after CRATES-1 has merged. If CRATES-1 is still open, work in `ddon-schema` and let CRATES-1's rename carry the files. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-readers-1/`.

The explorer's `AGENTS.md` is binding. Its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Readers are binrw over bytes, each field cited to its load (the class pages in `D:/ddon-data-s2/docs/reference/resource-classes/` name the load and save addresses and the read order). Comments state what the code is now, and tests drive public entries. Never push; never write into the client folders.

## Do

1. **Measure first:** count every PC file of each class, and how many each layout reads today (0 for the four new classes). That is the done line's baseline.
2. **rStageInfo** (`.sti`, version 81; `rStageInfo.md` Inner workings gives the order): the `cResPath`-style references are a class and a path. Type each one as a resource reference, the same type RESOLVE-1's `ResourceKey::Path` takes. Check all 293 files byte for byte.
3. **rOmParam** (`.omp`, an `rTable`, 351-byte records, `rOmParam.md`):
   - a `cResPath` is one `u64`, the class's DTI id in the high word and jamcrc of the path in the low word (NPC-EXPORT-PREP-1 fact 2). Type it as `ResourceKey::Id`;
   - check both files byte for byte;
   - add an accessor by `mOmID`.
4. **rStageList** (`.slt`, version 34): check 1 file byte for byte, with an accessor from stage number to message index.
5. **rNavigationMesh** (`.nav`, version 33; `rNavigationMesh.md`): vertices, nodes (polygons with links), the quad tree and the path base, checked byte for byte over every file. If it is too large for the box, it is the first item of the handoff.
6. **rScheduler values:** an accessor over today's reader, with no change to its write. For each `UNIT`/`SYSTEM` track it gives the unit's name and DTI id, and for each child property track its name and typed values: int, float, vector, bool, matrix, string, and resource as (DTI id, path). The research decoded the PC block as a header of 0x18 bytes and 32-byte tracks, with resource values as `meta_data` offsets to a `u32` DTI id followed by the path (`sdl_probe.py`). Prove it on every `.sdl`: each offset lands inside the block, each string ends with a NUL, and each resource DTI id is a known class.

## Files

New `stage_info.rs`, `om_param.rs`, `stage_list.rs`, `navigation.rs` beside `stage_adjoin.rs` in the schema crate, plus their registry lines; `scheduler.rs` (the accessor only); `crates/ddon-cli/schemas/` (generated); `tests/conformance/` (one file per class).

## Done

- Each new class round-trips byte for byte over every PC file, with the counts.
- `export` and `import` cover them. For st0200, `export --to json` shows the 24 references of `st0200.sti`, and rOmParam record 502612's model id.
- The scheduler accessor's resource paths for `lb000_m00.sdl` are the 86 model paths the research listed.
- `cargo xtask check` is green, and the handoff is written.

Hand back the tip; the coordinator reviews and merges.
