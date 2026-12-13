# Shader Decompilation Inventory: `DDOShaderPackage.mfx`, `root.spkg`, `launcher.spkg`

Measured on 2026-12-13 against `D:\DDON_02030004\nativePC` using Windows Kits `10.0.26100.0\x64\fxc.exe` and `ddon-client-explorer`.

## Client Shader Assets

| Asset | Path | Scope |
| --- | --- | --- |
| Master Effect | `usershader\DDOShaderPackage.mfx` | 70 techniques, 496 pass stages, 300 distinct pass programs, 1,815 functions, 247 structs, 202 constant buffers |
| Main DX9 Package | `sa\DX9\root\sc\DX9\root.spkg` | 3,104 compiled SM3 shader programs |
| Launcher DX9 Package | `sa\DX9\launcher\sc\DX9\launcher.spkg` | 36 compiled SM3 shader programs |

## 1. `DDOShaderPackage.mfx` (`shader programs --fxc --package root.spkg`)

- **Pass generation:** `496` pass stages -> `300` distinct programs written, `0` refused.
- **`fxc.exe` compile results:** **`300 / 300` compiled (`100.0%`)**, **`0 / 300` failed** (improved from `249 / 300` compiled and `51 / 300` failures across 8 error classes).
- **`root.spkg` match parity:** **`24 / 300` instruction-identical** (`9 / 3,104` package programs, up from `17 / 300` / `8 / 3,104`) with `DrawState` + function-slot specialization matching in `shader programs --package`.

### Lowering Fixes Applied (`ddon-schema/src/shader/source/` + `ddon-cli/src/shader/source/`)

| Error Code | Baseline | Post-Fix | Fix Summary |
| --- | --- | --- | --- |
| `error X5622` | 14 | 0 | Vertex entry wrapper trims unreferenced output fields or packs into `TEXCOORD0..9` (`<= 11` registers) |
| `error X5631` | 13 | 0 | Pixel entry wrapper narrows `VPOS` inputs (`float3`/`float4`) to `float2 : VPOS` and widens to `(xy, 0, 1)` |
| `error X5629` | 7 | 0 | Vertex output struct packing into `TEXCOORD0..9` + `PSIZE` (`<= 41` live scalars) |
| `error X3014` | 4 | 0 | `1D` texel offsets use `.x` instead of `.xy`; 1-arg numeric vector/matrix constructors lower to casts in `d3d9` |
| `error X4579` | 4 | 0 | Specializing stub slots (`FSampleCount` -> `FSampleCount1..`, `FGrassPosition` -> `FGrassBillboardPosition`) avoids compile-time `1/0` and `normalize(0)` |
| `error X3548` | 3 | 0 | `Statement::Switch` lowers to scoped `if`/`else if`/`else` chains in `d3d9` (without `[branch]` to avoid `X3528`); VS wide scalar-array inputs pack into `float4` chunks (`<= 16` `v#` inputs) |
| `error X3000` | 2 | 0 | `Statement::Return` brace literals (`{0, 0, 0, 0}`) lower to numeric type constructors (`float4(0, 0, 0, 0)`) |
| `error X4541` | 2 | 0 | Vertex `POSITION` outputs narrower than `float4` widen to `float4(..., 1.0)` in the entry wrapper |
| `error X4000` | 1 | 0 | Uninitialized local struct variables zero-initialize via `= (Struct)0` in `d3d9` |
| `error X4501` | 1 | 0 | Eliminated via vertex output struct trimming/packing |

### Package Parity Gap (`24 / 300` matched in `root.spkg`)

- `DrawState` presets and function-slot specialization matching in `shader programs --package` increase matches from `17 / 300` (`8 / 3,104`) to `24 / 300` (`9 / 3,104`) in `~15s` (debug build).
- Remaining `276 / 300` MFX pass programs differ from `root.spkg` primarily because Capcom's DX9 shader bridge injects runtime transforms not present in `.mfx` ASTs: `fScreenHalfPixelOffset` and `playout` vertex decompression (`v * 2 - 1`) in every VS, and `texture_crc` sRGB decode (`r * r`), `encode_targets` sRGB encode (`sqrt(r)`), `vPos + 0.5`, and `COLOR0.xy` linear depth packing in material/post-process PS.

## 2. `root.spkg` & `launcher.spkg` (`shader hlsl --fxc` + `shader naga`)

- **Naga validation (`shader naga`):** **`3,104 / 3,104` (`100%`)** on `root.spkg` and **`36 / 36` (`100%`)** on `launcher.spkg`.
- **`fxc.exe` recompilation (`shader hlsl --fxc`):**
  - **`root.spkg`:** `3,104 / 3,104` compile (`0` failures, `0` refusals), **`178 / 3,104` instruction-identical (`5.7%`)**, `2,926` `differs`.
  - **`launcher.spkg`:** `36 / 36` compile (`0` failures, `0` refusals), **`20 / 36` instruction-identical (`55.6%`)**, `16` `differs`.

### Root Causes of `differs` in `.spkg` HLSL Reconstruction

- **`def` operand/register ordering dominates:** **`1,749 / 2,926` (`59.8%`)** of `root.spkg` diffs fail immediately at **instruction 0 (`1,395`) or instruction 1 (`354`)** with `the operands of def` (and `4 / 16` in `launcher.spkg`). Inline float literals (`float3(...)`) get re-allocated/packed into `def c#` constants by `fxc` in a different order or component permutation than the original binary's `def` table.
- **High-frequency algebraic/intrinsic diffs:** After `def`, top instruction mismatches are:
  - `mul` / `add` / `mad` operand ordering or `mov` vs `mul` (`dp3`, `mul`, `add`, `mad`)
  - `rcp` / `rsq` decomposition patterns (`launcher.spkg` has `rcp where the original has rsq`)
  - `dp3` / `nrm` reconstruction (normalise idiom recognition)
  - `texld` / `texldl` / `cmp` / `lrp` / `max` operand folding and predicate/clamp idioms (`saturate`, `lerp`, `max`/`min`)
