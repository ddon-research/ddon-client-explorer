Slots: none.

# Brief: plan-SHADER-PICK-1: the shader package's SHADER records typed and a material pass's program picked by the game's own id (037 B55)

Role: implementer, plan-SHADER-PICK-1. Backlog B55 (037). Size M. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: Leo (n0005) must look right, and which program draws each layer is the game's choice. EDIT-COLOR-APPLY-2 (B2031) needs the program that draws the makeup model's material (id 10) proven, and RENDER-D3D9-1 (B72) needs each pass's program. PREP11-037-SHADER-PICK (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep11-037-shader-pick/report.md`; read §1, §2 and §5 whole) found the rule: `sShader2::requestShader` hashes a word list (input layouts, `encode_targets`, then `addShaderCRC`'s walk of each pass handle's dependencies through the shader states) into a 64-bit id (CRC-32 high half, FNV-1 low half), and `rShaderPackage::getShader(u64)` finds it through `SHADER_TABLE` (bucket `id & 0xfff`, then `next`). Reimplemented in Python (`scripts/walk_core.py`), it gives 9 exact hits in the PC `root.spkg` with default states.

Measured on explorer main 408745f (refreshed from the 2026-12-02 draft):

- **Still open:** `crates/ddon-client/src/shader_package.rs` keeps `Package::shaders` as `Vec<u8>` (line 95; written back whole at 420); `shader_package/key.rs` has `RequestHead::words` (26) and `shader_id` (46), no walk.
- **Settled since, by MATERIAL-BLEND-1 (fa7a8fb, B1970):** `crates/ddon-client/src/shader/states.rs` reads `BLEND_DESC` and `DEPTHSTENCIL_DESC` as typed records and finds an object by its handle: `Effect::object_by_handle(handle)` (states.rs:469, the 20-bit id as `sShader2::remapObjectHandle` does) and `object_id(name)` (443). The walk's handle-to-object step uses these; never a second lookup. The makeup composite (BSBlendAlpha over the face, DSZTest) is drawn by `model/materials.rs` since then: out of scope here.
- **Settled by EDIT-COLOR-APPLY-1 (e7cfacc, B1931):** `model export --edit` bakes `FAlbedoMap` (`a.rgb^2 * fAlbedoColor`) for 59 of 65 programs it names and the skin's `FEditSimpleAlbedoMapAlphaMap`; the makeup's material (id 10) is listed `not_applied`. The three programs that can draw `mk120000` (input layout 17) are 1835, 2007 and 1879 (PREP12-037-MAKEUP-BLEND §3, PREP11 §3); which one the game picks is this package's canary.

## Where you work

The core lane (`D:/ddon-client-explorer-wt/core-1` by reuse after RESOLVE-1 merges, or a worktree the coordinator names), a new branch `shader-pick-1` from main. `CARGO_TARGET_DIR` and scratch as the coordinator names. The explorer's `AGENTS.md` is binding (domain on bytes, comments as the code is now, tests through public entries, rstest tables, no Python, no `unwrap`, no `#[cfg(test)]` in `src/`). Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Measure first** (a conformance print, receipt only): the SHADER record count of `root.spkg` (6,738) and `launcher.spkg` (25), their `pvs`/`pps`/`playout` index ranges against `vs_list`/`ps_list`/`ia_list`, and the 9 ids of `prep11-037-shader-pick/scripts/out/scan_defaults.xor.out.txt` found through the table.
2. **SHADER records:** the PC `nDraw::SHADER` (36 bytes: `desc`, `params`, two param-info words kept raw, `pvs`, `pps`, `playout`, `resources`, `resource_num`) and the PS4 form (0x70 bytes, PREP11 §1) as typed records; `Package::shader(id: u64) -> Result<&Shader, Error>` through `SHADER_TABLE`; the round trip byte for byte.
3. **The walk's inputs** (`shader.rs`): a FUNCTION's `depend_num` and its `depends`/`objects` lists, and a technique's PASS records (40 bytes on the PC: vs and ps handles, the four other stage handles, states; words 7-9 kept raw), written back byte for byte.
4. **The request words:** `key::request_words(effect, pass, states, head)`: `addShaderCRC`'s walk (PREP11 §2) with `rMaterial::load`'s state rule for functions (`((slot ^ function) & 0xfffff000) | function_index`), each handle resolved through `Effect::object_by_handle`.
5. **The makeup canary:** `mk120000.mrl` material 0 (id 10, technique `TDDMaterialStdEstObj`, its three passes) through `request_words` and `Package::shader`: name the program each pass picks with default states, or the step that misses, in the handoff. Out of scope: draw-time slots, texture `getCRC` and `encode_targets` beyond 0.

## Tests (rstest tables through public entries)

- `crates/ddon-client/tests/shader_package.rs`: SHADER records read and written back (PC and PS4 synthetic packages: zero, one, many shaders; a `next` chain of two in one bucket); an id the table lacks refused by name.
- `crates/ddon-client/tests/shader_pick.rs` (new): the 9-hit table, first row the canary (TSystem pass 1, `encode_targets` 0, head `[0x7fa75000]`, default states → shader 5362); a handle whose id names no object refused by name.

## Files

`crates/ddon-client/src/shader_package.rs`, `shader_package/key.rs`, `shader.rs` (FUNCTION and PASS records), maybe a new `shader_package/shader.rs`; tests above; a `conformance/shader.rs` row. **Overlap:** RESOLVE-1 (B107, running: `crates/ddon-cli/src/model*`, `ddon-client/src/deps.rs`, `ddon-client-fs/src/resolve.rs`) and EVENT-LIST-1 (B2009, running) touch none of these files; `crates/ddon-client/src/lib.rs` only if a module is added (one line). Start after RESOLVE-1 merges if the core lane is the worktree.

## Never

No second object lookup beside `object_by_handle`; no program chosen by name or count; no change to `model/*` (the makeup's program enters the export in EDIT-COLOR-APPLY-2).

## Done

The typed records round-trip 6,738 + 25 shaders byte for byte; the 9 hits found by `Package::shader`; the makeup canary's three passes named (program or the missing step); `cargo xtask check` with `DDON_CLIENT_DIR` set green (its conformance step included); the handoff with the tip and the follow-ups (draw-time slots, `encode_targets`, texture `getCRC`).
