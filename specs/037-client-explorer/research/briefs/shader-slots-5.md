Slots: none.

# Brief: plan-SHADER-SLOTS-5: TDDMaterialStdEstScr's 29,002 materials reach their shader requests (037 B2373)

Role: implementer (IDA variant), plan-SHADER-SLOTS-5. Backlog B2373 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff and receipt.

IDA: the PC 2.3 database, read-only, on a private copy.

## Why

**The count:** shader requests reached by the explorer's computed keys, **10 of 7,860** (`sa/DX9/root.spkg`). SHADER-SLOTS-4 (handoff `specs/037-client-explorer/research/shader-slots-4/handoff.md`, on develop: read its sections "4. The first differing key field" and "Next" first) found `TMaterialStd` is 1 of 50,270 materials and `CBScreen` is not a key field. The largest class is `TDDMaterialStdEstScr`: 29,002 materials, collapsing to 21 distinct state sets, reaching 0 requests. No single key element reaches one (its `vary3`/`vary4`), so either two elements differ together, or the head or draw differs, or the PC `.mrl` states carry more than the V34 reader returns (5,116 texture states name a missing file), or the `EstScr` draw sets slots at draw time through a non-constant store (the constant-store scan finds none).

**The database:** `D:/research/DDON-binaries/IDA9.5/PC_DDON_02030004_2017_03_16/DDO_v2.3.0_unpacked.exe.i64`.

## Do

1. **The PC draw of `DDMrlStdEstScr`:** from `sub_8E22E0` (EstObj's `setDrawState`) and its class neighbours, find EstScr's `setDrawState`/`beginDraw` vtable entries; record every slot store that is not a constant (register values, tables, values read from the material), with its PC address. An inferred rule is marked inferred.
2. **The `.mrl` state count:** for one EstScr material, compare the V34 reader's states with what the PC loader reads (the loader's address, the count, the field widths); a difference is a reader finding, recorded with its bytes.
3. **The rules into the library** (`DrawState` choices, case rows), and measure the requests reached. If EstScr still reaches none, name the first key field that differs (`shader_package::key`) for one material, with both values.

## Today's layout

- **Where you work:** the C: lane worktree `C:/ddon-client-explorer-wt/shader-tree-1`, `git switch -C shader-slots-5 main` (explorer main f813433 or later). Use that lane's target dir as before, and run `cargo clean` with it at the end.
- **Your receipt:** on branch `037-shader-slots-5` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/shader-slots-5/`.
- **Gates:** focused explorer tests, the lane's `cargo xtask check`, and release conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (read-only). Don't rerun a gate on an unchanged tree.
- **Memory:** `CARGO_BUILD_JOBS=8`. Other agents are building.
- **Never:**
  - save, rename, retype, comment or patch an IDA database;
  - commit an IDA export or decompile;
  - write into the client folders;
  - unpack the exe (that topic is paused);
  - push.

## Done

- **The handoff** gives each PC rule with its address, the `.mrl` comparison, the requests reached before and after, and the first differing key field if EstScr still reaches none.
- **The receipt** sets `done = "B2373"` only if EstScr materials reach requests by a rule taken from the PC code; otherwise `done = ""` with what is left.
