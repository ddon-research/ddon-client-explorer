# Runtime Capture Fallback Design (`DDO.exe` Hook Library → `solved.json`)

## 1. Why Offline Solving Stops Short of `100%`

Across `DDOShaderPackage.mfx` and `root.spkg` (`7,859` unique requests across `6,738` `SHADER` records, `1,692` vertex programs, and `1,412` pixel programs):

- Static unified solving (`shader solve --tier small --tier tier1 --client --budget 100000`, `research/shader-solve-report.md`) cryptographically proves **`548 / 7,859` requests** (`350` `enum` + `187` `reach` + `11` `solve`; `484` full and `512` partial shaders; `140 / 1,692` VS, `292 / 1,412` PS).
- **`6,149` of `6,254` residuals (`98.3%`)** exhaust budget inside techniques whose function-slot × texture-CRC spaces reach `10^16`–`10^89` combinations (`TDDMaterialStdEstScr:0/1` = `3,098`, `TDDMaterialStdEstObj:0/1` = `1,180`, `TShadowCast:0..3` = `990`, `TDeferredLighting:4` = `357`, `TPrimitive:0` = `228`).
- In `shader_reach`, `176 / 187` (`94%`) real client hits land on G-buffer passes (`pass=1` / `pass=2`, `encode_targets = 0`), while shading-pass `TDDMaterialStdEstObj:0` and `TDDMaterialStdEstScr:0` depend on dynamic scene state (light masks, depth targets, morph/skin flags, fog, shadow cascades) not present in static `.mrl` files alone.
- Because the 64-bit key is `(CRC-32 JAMCRC, FNV-1)`, algebraic inversion cannot scale to those spaces offline. Runtime capture closes the remaining `~7,311` requests directly from live engine draws while feeding the exact same `solved.json` contract already consumed by `shader programs --proven --solved` and `shader reverse --solved`.

## 2. PC 2.3 `DDO.exe` Hook ABI

All addresses and offsets come from the PC build `02030004` (`research/ida-draw-states.md`):

- **Calling convention:** 32-bit x86 `__thiscall` (`ECX = sShader2* this`, callee cleans stack).
- **Primary request entry — `sShader2::request` (`0x12e59a0`, `retn 0x18`):**
  - Called when the engine resolves a `(technique, pass, input_layouts, encode_targets)` draw request against the active `sShader2` state vector.
  - Captures the technique/pass identity alongside the resulting `request_id` (64-bit return/lookup key) and `shader_index`.
- **Hash builder — `sShader2::calcShaderID` (`0x12e2330`, `retn 0x14`):**
  - `ECX = sShader2* this`.
  - `this + 0x24`: object table base (`nDraw::OBJECT*[]`), indexed by the effect object index.
  - `this + 0x39`: loose cache flag (`u8`).
  - `this + 0x83100`: override-list active flag (`u8`).
  - State array entries have **8-byte stride**, with the live 32-bit `SHADER_STATE::crc` word at **`states + 8 * slot + 4`**.
- **Hook choice:** Detouring `sShader2::calcShaderID` (or capturing the `calcShaderID` input state vector from inside a `sShader2::request` detour) gives the exact `head.layouts[4]`, `head.encode_targets`, non-default `fn_choices`, non-zero `tex_choices`, `technique`, `pass`, and computed 64-bit `request_id` with zero guesswork.

## 3. Exact `solved.json` Output Contract

The hook exporter writes the exact `SolveReportDoc` schema enforced with `#[serde(deny_unknown_fields)]` in `crates/ddon-cli/src/shader/solve.rs`:

- Top-level `SolveReportDoc`:
  - `summary`: `{ total_requests, proven_requests, total_shaders, fully_proven_shaders, partially_proven_shaders, total_vertex, proven_vertex, total_pixel, proven_pixel, candidates_tested }`
  - `by_technique`: `BTreeMap<String, usize>` (unique `request_id` count per technique)
  - `hits`: `Vec<SolvedHitDoc>`
  - `residuals`: `Vec<UnsolvedShaderDoc>` (may be `[]` for capture-only files)
- Per-hit `SolvedHitDoc`:
  - `request_id`: `u64`
  - `shader_index`: `usize`
  - `technique`: `String`
  - `pass`: `usize`
  - `layouts`: `[u32; 4]` (masked with `0xffff_f000 | slot` or raw stream handle)
  - `encode_targets`: `u32`
  - `fn_choices`: `Vec<(usize, u32)>` (non-default `(effect_object_slot, state_crc)` pairs sorted by slot)
  - `tex_choices`: `Vec<(usize, u32)>` (non-zero `(effect_object_slot, state_crc)` pairs sorted by slot)
  - `source`: `"runtime"`

Example record:

```json
{
  "request_id": 12345678901234567890,
  "shader_index": 42,
  "technique": "TDDMaterialStdEstObj",
  "pass": 0,
  "layouts": [3626594304, 0, 0, 0],
  "encode_targets": 6,
  "fn_choices": [[1024, 305419896], [1390, 2271560481]],
  "tex_choices": [[1612, 1174122506]],
  "source": "runtime"
}
```

### Verification & CLI Consumption

Before merging a runtime capture into an offline `solved.json`:

1. Replay each hit through `ddon_client::shader_package::key::request_words` + `shader_id` against `DDOShaderPackage.mfx` and assert `shader_id(&words) == hit.request_id` (rejecting any mismatched or stale-build capture record).
2. Feed the verified file straight into existing CLI commands:
   - `ddon-client-explorer shader programs DDOShaderPackage.mfx --package root.spkg --proven --solved runtime-solved.json --ctab-align --fxc -o out/proven`
   - `ddon-client-explorer shader reverse root.spkg --effect DDOShaderPackage.mfx --solved runtime-solved.json -o out/reverse`

## 4. DDON Hook Library Architecture

1. **Inline detour + minimal critical path:** Hook `sShader2::calcShaderID` (`0x12e2330`) inside the DDON hook DLL. On the first observation of a `(request_id, pass_idx)` key (checked via a fixed-size open-addressed atomic hash set keyed by `request_id`), copy:
   - `layouts[4]` and `encode_targets`
   - `technique` index/name and `pass` index
   - sparse diff of `(slot, crc)` where `states + 8 * slot + 4` differs from the effect's default vector (partitioned into `fn_choices` for `FUNCTION` objects and `tex_choices` for `TEXTURE` objects).
2. **Lock-free ring buffer:** Push each newly observed record into a bounded SPSC/MPSC ring buffer without heap allocation or file I/O on the render thread. Drops on overflow increment an atomic counter logged during flush.
3. **Async background writer:** A dedicated low-priority worker thread drains the ring buffer, deduplicates by `(request_id, shader_index)`, resolves object names/indices against the loaded effect table if needed, and atomically writes `runtime-solved.json` (temp file + rename) on:
   - scene/zone transition,
   - manual hotkey trigger, and
   - clean process exit.

## 5. In-Game Capture Coverage Checklist

To sweep the highest-volume residual buckets (`TDDMaterialStdEstScr`, `TDDMaterialStdEstObj`, `TShadowCast`, `TDeferredLighting`, `TPrimitive`, `TMaterialStdCld`), exercise each scenario with the hook enabled:

- [ ] **Town hub (day & night):** static masonry/timber (`TDDMaterialStdEstScr`), NPCs, weapons, armor, emissives (`TDDMaterialStdEstObj`), shop/UI overlays (`TGUI`, `TBrowserFont`).
- [ ] **Open field & foliage:** instanced grass/trees (`TGrass`, `FInstancingEnable`), terrain blend layers (`TDDMaterialStdScrVtxAlpBld`), distant uber fog (`FFogUber`), shadow cascades (`TShadowCast:0..3`).
- [ ] **Interior / dungeon:** point/spot deferred lights (`TDeferredLighting:2/4`), ambient mask targets (`FAmbientMaskEnable`), half-Lambert surfaces.
- [ ] **Weather & time-of-day transitions:** rain/wetness, fog density switches, sky dome (`TSky`), cloud materials (`TMaterialStdCld`).
- [ ] **Water & transparency:** rivers/lakes/coastline (`TDDMaterialStdEstScrWater`), pass-17 transparent objects (`FDeferredLightingSamplingLight*`, `FLightMaskShadowMultiRT*`, `tDSFBuffer`).
- [ ] **Cutscenes & character editor:** morph-target facial meshes (`FMorphPosition`, `BRIDGE_LAYOUT`, `NONSKIN_MORPH_LAYOUT`), two-sided cloth/hair (`FFrontFaceNormalTwoSidedLH`), alpha-to-coverage (`FAlphaToCoverageROP`).
- [ ] **Combat & VFX:** weapon trails, spells, hit sparks, dissolve transitions (`FDissolveTexture`), velocity/motion blur (`TMaterialVelocity`), soft-body cloth (`TSoftBody`), post-FX (`TBloomFilter`, `TRadialBlurFilter`, `TAntialiasing`).
- [ ] **Merge & verify:** replay all captured hits through `request_words` + `shader_id`, merge with the offline `solved.json` (`enum`/`reach`/`solve` + `runtime`), and re-run `shader programs --proven --solved ... --ctab-align --fxc`.
