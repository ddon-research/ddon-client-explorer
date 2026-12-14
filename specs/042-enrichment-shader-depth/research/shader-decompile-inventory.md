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
  - **`root.spkg`:** `3,104 / 3,104` compile (`0` failures, `0` refusals), **`280 / 3,104` instruction-identical (`9.0%`)**, `2,824` `differs` (up from `178 / 3,104`, `+102` programs, `0` regressions).
  - **`launcher.spkg`:** `36 / 36` compile (`0` failures, `0` refusals), **`23 / 36` instruction-identical (`63.9%`)**, `13` `differs` (up from `20 / 36`, `+3` programs, `0` regressions).

### `.spkg` HLSL Reconstruction Fixes (`ddon-schema/src/shader_package/hlsl/`)

- **`def` allocation & literal sign (`B2936`):**
  - Dependency-preserving straight-line statement scheduling (`schedule_for_def`) orders independent `def` literal reads by `(c#, lane)` first-use order.
  - `add_expression` emits `other - positive_literal` for negated positive `def` constants (matching `mad_expression`).
  - `def` diffs in `root.spkg` dropped from `1,761` to `1,680` (`-81`); `launcher.spkg` remains `4 / 13` (caused by `fxc 10.1` vs `9.29` compiler differences: `-0.0` literal packing, component swizzle-reversal, and `o0.zw` vs `o1` scheduling).
- **SM3 idiom reconstruction (`B2937`):**
  - Scope-aware liveness (`temps_dead_after`) collapses `sincos` range reductions inside `rep` loops and `if` branches (`the operands of frc`: `95 -> 0` in `root.spkg`).
  - `(mul +) frc + add + slt + slt + mad` reconstructs scalar/vector `trunc(...)` (`mad where the original has add`: `85 -> 2` in `root.spkg`).
  - `(mul +) frc + add` reconstructs `floor(...)`.
  - `dp3 + rsq + mul` writing an output `.xyz` reconstructs `normalize(...)`, and `rcp + mul` reconstructs `num / denom` (`the operands of mul`: `414 -> 235` in `root.spkg`, `3 -> 0` in `launcher.spkg`).
- **Remaining `differs` breakdown (`root.spkg` `2,824`, `launcher.spkg` `13`):**
  - `root.spkg` top buckets: `the operands of def` (`1,680`), `ifc where the original has breakc` (`243`), `the operands of mul` (`235`), `the operands of add` (`133`), `the operands of mov` (`132`), `the operands of dp3` (`102`), `the operands of rcp` (`72`), `the operands of min` (`29`), `mul where the original has texld` (`26`), `mov where the original has mul` (`25`).
  - `launcher.spkg` buckets: `the operands of def` (`4`), `the operands of add` (`3`), `mul where the original has mov` (`2`), `mad where the original has add` (`1`), `mad where the original has mul` (`1`), `rcp where the original has rsq` (`1`), `the operands of mad` (`1`).
