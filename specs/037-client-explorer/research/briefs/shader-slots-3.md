Slots: none.

# Brief: plan-SHADER-SLOTS-3: the draw-time slot rules from the PC 2.3 client's draw path (037 B2186)

Role: implementer (IDA variant), plan-SHADER-SLOTS-3. Backlog B2186 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff and receipt.

IDA: the PC 2.3 database, read-only, on a private copy.

## Why

**The count:** shader requests reached by the explorer's computed keys, **0 of 7,860** (`sa/DX9/root.spkg`).

SHADER-SLOTS-2's handoff (`specs/037-client-explorer/research/shader-slots-2/handoff.md`, read it whole) found that every nearest shader binds `CBWorld` and `CBScreen`, and no default walk of `TMaterialStd` reaches either:
- `CBWorld` comes only through `FSkinningNone`/`FSkinningPFNone`, so a non-skinned draw probably sets those slots;
- `CBScreen` comes through a function the walk does not reach (`initMaterialContext` holds it).

The PS4 ELF's slot rules (SHADER-SLOTS-0/1) did not reach a request. The PC client's own draw path is the next evidence. The user confirmed that agents read the PC 2.3 database read-only (2026-12-05).

**The database:** `D:/research/DDON-binaries/IDA9.5/PC_DDON_02030004_2017_03_16/DDO_v2.3.0_unpacked.exe.i64` (its README: 131,694 functions; `sShader2`, `rShader2`, `nDraw` and `rTexture` are present).

## Do

1. **The cheap probe first, no IDA** (the handoff's step 3). Rerun SHADER-SLOTS-1's materials harvest with `FSkinningNone`/`FSkinningPFNone` at weights 0, and the forward pass's lights at non-default functions or left out. Report the requests reached. If it reaches some, take that rule into the library, measure, and skip step 2.
2. **The PC draw path.** Open a fresh private copy of the `.i64` under `target/ida/` (`open_database` on the copy, never the original), headless. Find the PC equivalents of the PS4's `uBaseModel::setPrimState` and `MaterialStd::beginDraw`: by their strings, their RTTI or vtables, or by matching the PS4 ELF's function shape. Record where each draw sets a shader slot (FSkinning*, the CBScreen function, the light functions) and the value it sets. Every rule you take names its PC address. An inferred one is marked inferred.
3. **The rules into the library.** Put them into the explorer's `DrawState` choices, with case rows, and measure the requests reached. If still 0, name the first key field that differs (`shader_package::key`), as SHADER-SLOTS-2 did.

## Today's layout

- **Where you work:** the C: lane worktree `C:/ddon-client-explorer-wt/shader-tree-1`, `git switch -C shader-slots-3 main` (main is a28898e or later). Use that lane's target dir as before, and run `cargo clean` with it at the end.
- **Your receipt:** on branch `037-shader-slots-3` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/shader-slots-3/`.
- **Gates:** focused explorer tests, the lane's `cargo xtask check`, and release conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (read-only). Don't rerun a gate on an unchanged tree.
- **Memory:** `CARGO_BUILD_JOBS=8`. Seven other agents are building.
- **Never:**
  - save, rename, retype, comment or patch an IDA database;
  - commit an IDA export or decompile;
  - write into the client folders;
  - unpack the exe (that topic is paused);
  - push.

## Done

- **The handoff** gives:
  - the probe's count;
  - each PC rule with its address;
  - the requests reached before and after;
  - the first differing key field if still 0.
- **The receipt** sets `done = ""` unless the requests reached exceed 0 by a rule taken from the PC code; then `done = "B2186"`.
