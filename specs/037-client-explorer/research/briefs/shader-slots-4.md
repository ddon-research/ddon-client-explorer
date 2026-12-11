Slots: none.

# Brief: plan-SHADER-SLOTS-4: TMaterialStd's CBScreen gap, and the 10 reached requests compiled and matched (037 B2311)

Role: implementer (IDA variant), plan-SHADER-SLOTS-4. Backlog B2311 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff and receipt.

IDA: the PC 2.3 database, read-only, on a private copy.

## Why

**The count:** shader requests reached by the explorer's computed keys, **10 of 7,860** (`sa/DX9/root.spkg`) since SHADER-SLOTS-3 (explorer main, merged; its rule: a weightless draw's `FSkinning=FSkinningNone`, PC `uBaseModel::setCommonState` 0x12bd695). The 10 are TMaterialNull pass 0 and passes 1-2 of TDDMaterialStdEstVfx/EstObj. **TMaterialStd reaches none:** its nearest shaders bind `CBScreen`, which comes through a function the default walk does not reach (`initMaterialContext` holds it; 93 functions hold `CBScreen`).

Read SHADER-SLOTS-3's handoff whole first: `specs/037-client-explorer/research/shader-slots-3/handoff.md` (its PC rules table, the crc-store scan `pc_crc_stores.py` beside it, and its Next section). Also the explorer's `AGENTS.md` at its main.

**The database:** `D:/research/DDON-binaries/IDA9.5/PC_DDON_02030004_2017_03_16/DDO_v2.3.0_unpacked.exe.i64`.

## Do

1. **The 10 compiled and matched (cheap, no IDA):** run SHADER-TREE-3's fxc compile and match (`compile.py`/`proven.py`, as SHADER-SLOTS-1's `ss1` harvest did) on the 10 reached requests' programs. Report the byte-identical program count (from 10 of 3,104).
2. **CBScreen:** find where the PC draw path sets the `CBScreen` slot and the states that select it (`initMaterialContext` and the functions that call it on a TMaterialStd draw; SHADER-SLOTS-3's crc-store scan for the slot's stores). Record each rule with its PC address; an inferred one is marked inferred.
3. **The two PC rules SHADER-SLOTS-3 found but did not take:** `FFrontFaceNormal=FFrontFaceNormalTwoSidedLH` with no culling (`setupDraw` 0x12b402c) and deferred lighting on pass 17 (`setDeferredLightingState` 0x13ef560): take each when a request needs it, with its rows.
4. **The rules into the library** (`DrawState` choices, case rows), and measure the requests reached. If TMaterialStd still reaches none, name the first key field that differs (`shader_package::key`).

## Today's layout

- **Where you work:** the C: lane worktree `C:/ddon-client-explorer-wt/shader-tree-1`, `git switch -C shader-slots-4 main` (explorer main f813433 or later). Use that lane's target dir as before, and run `cargo clean` with it at the end.
- **Your receipt:** on branch `037-shader-slots-4` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/shader-slots-4/`.
- **Gates:** focused explorer tests, the lane's `cargo xtask check`, and release conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (read-only). Don't rerun a gate on an unchanged tree.
- **Memory:** `CARGO_BUILD_JOBS=8`. Seven other agents are building.
- **Never:**
  - save, rename, retype, comment or patch an IDA database;
  - commit an IDA export or decompile;
  - write into the client folders;
  - unpack the exe (that topic is paused);
  - push.

## Done

- **The handoff** gives the byte-identical count of the 10, each PC rule with its address, the requests reached before and after, and the first differing key field if TMaterialStd still reaches none.
- **The receipt** sets `done = "B2311"` only if TMaterialStd reaches a request by a rule taken from the PC code; otherwise `done = ""` with what is left.
