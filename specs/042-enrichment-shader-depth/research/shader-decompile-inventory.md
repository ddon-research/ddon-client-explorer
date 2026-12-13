# Shader Decompilation Inventory: `DDOShaderPackage.mfx`, `root.spkg`, `launcher.spkg`

Measured on 2026-12-13 against `D:\DDON_02030004\nativePC` using Windows Kits `10.0.26100.0\x64\fxc.exe` and `ddon-client-explorer`.

## Client Shader Assets

| Asset | Path | Scope |
| --- | --- | --- |
| Master Effect | `usershader\DDOShaderPackage.mfx` | 70 techniques, 496 pass stages, 300 distinct pass programs, 1,815 functions, 247 structs, 202 constant buffers |
| Main DX9 Package | `sa\DX9\root\sc\DX9\root.spkg` | 3,104 compiled SM3 shader programs |
| Launcher DX9 Package | `sa\DX9\launcher\sc\DX9\launcher.spkg` | 36 compiled SM3 shader programs |

## 1. `DDOShaderPackage.mfx` (`shader programs --dialect d3d9 --fxc --package root.spkg`)

- **Pass generation:** `496` pass stages -> `300` distinct programs written, `0` refused.
- **`fxc.exe` compile results:** **`249 / 300` compiled (`83.0%`)**, **`51 / 300` failed across 24 techniques**.
- **`root.spkg` match parity:** **`17 / 300` instruction-identical** (`8 / 3,104` package programs).

### Compile Failures (51 programs across 8 `fxc` error classes)

| Error Code | Count | Affected Techniques (sample) | Root Cause in `ddon-schema/src/shader/source/` |
| --- | --- | --- | --- |
| `error X5622` | 14 | `TMaterialConstant`, `TMaterialDummy*`, `TMaterialNull`, `TMaterialSSS`, `TMaterialStd*`, `TModelFog`, `TReCalcNormal`, `TShadowReceive`, `TWater` | VS declares 12 `o#` outputs when `PSIZE0` semantic is used/omitted (`11` limit without `PSIZE0`) |
| `error X5631` | 13 | `TDDMaterial*`, `TMaterialStd*` | `vPos` input declared with `.zw` mask in `ps_3_0` (only `.xy` exists in SM3 `VPOS`) |
| `error X5629` | 7 | `TDDMaterial*`, `TMaterialStdEst`, `TGrass*`, `TPrimitive` | Output register `o#` exceeds SM3 maximum `11` (`o12+` emitted) |
| `error X3014` | 4 | `TInfParticle`, `TSoftBody` | Vector constructor argument count mismatch in expression lowering |
| `error X4579` | 4 | `TGrass`, `TLightShaft` | Emitted NaN/infinity float literals disallowed by SM3 `fxc` |
| `error X3548` | 3 | `TDevelop`, `TMaterialDebug` | Unsigned `uint` arithmetic/comparisons emitted inside SM3 `vs_3_0`/`ps_3_0` (`int` required) |
| `error X3000` | 2 | `TDDMaterialWaterDepth`, `TWater` | Syntax error (`unexpected token '{'`) on statement/block formatting |
| `error X4541` | 2 | `TGPUParticle`, `TPrimitive` | VS does not unconditionally initialise all four components of `POSITION0` |
| `error X4000` | 1 | `TMirage` (`VS_MirageSect`) | Local output struct variable (`O`) read or returned partially uninitialised |
| `error X4501` | 1 | `TPrimitive2D` (`VS_Primitive2D`) | Duplicate output `TEXCOORD` semantic assignment without distinct index |

### Package Parity Gap (`17 / 300` -> higher `root.spkg` match rate)

- Most `.spkg` permutations specialise function slots (`sShader2::calcShaderID` resolves dynamic `FUNCTION` slot swaps + `DrawState` variants), whereas `shader programs` currently compiles default pass function bindings without variant specialisation or per-pass draw-state permutation testing.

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
