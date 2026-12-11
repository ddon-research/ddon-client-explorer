# plan-STREAM-PAYLOAD-1 (037 B103, plan-P4): handoff

State: done. All five classes read and write back byte for byte; nothing is left in this package.

## The lead number

Classes read and written back byte for byte, of 291: **260 before, 265 after** (`verify`: `classes read: 265 with files; classes with files and no reader: 26 (1509 files); extensions with no class: 4 (74 files)`). The unread files fall from 3,110 to 1,509.

## Per class

`verify` is `target/release/ddon-client-explorer.exe verify D:/DDON_02030004/nativePC/rom`, at the tip 8f6f4ea (exit 0).

| Class | `verify` (files, read, round trip) | PS4 route | Rows (`crates/ddon-client/tests/`) | Commit |
|---|---|---|---|---|
| rGrassWind (`.grw`) | 179, 179, 179 | `Same` | `grass_wind.rs`, 16 | 89ac4d8 |
| rGrass (`.grs`) | 429, 429, 429 | `Same` | `grass.rs`, 20 | b906c90 |
| rSwingModel (`.swm`) | 206, 206, 206 | `Same` | `swing_model.rs`, 16 | be19f96 |
| rDeformWeightMap (`.dwm`) | 759, 759, 759 | `Same` | `deform_weight_map.rs`, 24 | 8a3550e |
| rSoundSubMixer (`.smxr`) | 28, 28, 28 | `Same` | `sound_sub_mixer.rs`, 12 | 584c685 |

- rGrassWind was first: 179 of 179 at 22:13Z, 15 minutes after the start (21:58Z). All five passed their first `verify` (22:28Z). No class met the stop rule: no payload had to be decoded.
- The mechanism: `ddon_client::core::Payload` (a buffer the load copies whole, its length given by the fields before it; a length past the file is refused by the buffer's name, and a buffer of another length is not written) and `core::SizedPayload` (a buffer after its own `u32` size, which the writer computes). `crates/ddon-client/src/core/payload.rs`.
- `HEADER::dummy` is a named field kept as read in rGrassWind, rGrass and rSwingModel (0xCDCD in stage 200's three `.grs`, 0 in the `.grw` and `.swm` read by name).
- Each module is written from the class's `save` and checked against its `load`; rSwingModel has no save and is written from its `load`.

## The PS4 route: none refused, for the coordinator to rule on

The brief asks for `Refused` unless an existing crossing applies as it is. All five take `Ps4Route::Same`, the existing route for a file whose layouts do not differ: each load reads only values of a fixed width (no pointer, no `size_t`, no record with a pointer member in the file). **No PS4 file was read**: the evidence is the loads' reads alone. If the ruling wants `Refused` until a PS4 file is read, it is one `ps4 =` line per class, their rows' `round_trip` helper (which crosses both layouts) and the `same_crossed` lines of the four conformance families.

## Gates, with their seconds (tip 8f6f4ea)

| Gate | Result | Seconds |
|---|---|---|
| `cargo xtask check`, `DDON_CLIENT_DIR` unset | exit 0 | 174 (schemas 0.3, lint 33.5, deny 3.7, coverage 135.1); 280 on the first run, before the merges |
| `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC cargo xtask conformance effect stage model sound` | 17 rows passed, 5 milestone rows left out | 10.6 of tests; 111 with the debug build |
| `verify` over `D:/DDON_02030004/nativePC/rom` | exit 0, the table above | 54 at the tip (134 on the run before the merges); the release build before it 331 (751 after the first change to `ddon-client`) |
| `cargo test --locked -p ddon-client --test grass_wind --test grass --test swing_model --test deform_weight_map --test sound_sub_mixer` | 88 rows passed | under 0.01 each suite; 70 for the first debug build |

No whole-client suite ran: `DDON_CLIENT_DIR` was set only for `cargo xtask conformance <families>`.

Added beyond the brief's list, because main's `AGENTS.md` now names `conformance <the families it touched>` as part of a change's gate: one row over named files per class (2abb510), in `effect.rs` (a `.grw`'s four sets by name), `stage.rs` (stage 200's three `.grs`), `model.rs` (one `.dwm`, one `.swm`) and `sound.rs` (one `.smxr`), and the five classes in those families' `versioned` and `same_crossed` lists.

## The tip

- Lane `D:/ddon-client-explorer-wt/font-read-1`, branch `stream-payload-1`, tip **8f6f4ea** (signed, clean, nothing pushed). It holds main 410ec5d (LEDGER-1 step 1), merged as asked: the unread list is main's file, `lib.rs` has one doc line per new module, the schemas are main's with the five classes' regenerated.
- Main moved to 6fd9ab2 (BLENDER-LOOP-1: ten files, `README.md` and the model import and export under `crates/ddon-cli`, none of them this package's) after the tip was made. `git merge-tree --write-tree main HEAD` gives **c10a7af709208f1c495c1a53793398557ba328b1** with no conflict; the tip's own tree is 360009913cad. The gates above ran on the tip, not on that merge.
- Commits 89ac4d8 to 584c685 hold a class each (module, rows, registry lines); their schemas came in one commit after them (164d976), so `schemas --check` passes from there on and at the tip, not on those five alone.

## For the coordinator

- `crates/ddon-cli/tests/conformance/unread.txt` still names the five classes (lines 3, 9, 10, 26, 28): left as told; the row reports them stale without failing.
- `crates/ddon-client/tests/catalog.rs`: the row for an extension with no reader named `.dwm`; it names `.vib` now.
- rDeformWeightMap's flags are `Bool32` (0 or 1, another value refused) and rSoundSubMixer's padding is `Align<4>` (zeros, another byte refused): every file of both passes.
- D has 101 GB free. The lane's `target/` now holds a release build beside its debug and coverage builds.
- No receipt was recorded with the reconstructor's `receipt` tool: the package changed nothing in the reconstructor, and its gates are the explorer's, above.

No proposal for further work.
