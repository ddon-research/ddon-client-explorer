# Wave 2 Report: `shader_solve` & Expanded `shader_reach` on `root.spkg`

**Client**: `D:\DDON_02030004\nativePC`
**Effect**: `usershader\DDOShaderPackage.mfx`
**Package**: `sa\DX9\root\sc\DX9\root.spkg` (`7,859` requests, `6,738` `SHADER` records, `1,692` VS, `1,412` PS)
**Command**:
```text
RAYON_NUM_THREADS=2 target\release\ddon-client-explorer.exe shader solve \
  D:\DDON_02030004\nativePC\sa\DX9\root\sc\DX9\root.spkg \
  --effect D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx \
  --tier small --tier tier1 --client D:\DDON_02030004\nativePC \
  --budget 100000 -o target\tmp\solve_out
```

## 1. Before / After Coverage Summary

| Metric | Pre-Spec 050 (`small+tier1+reach`) | Wave 1 (`reach` only) | Wave 2 Probe (`--budget 5000`, no `--client`) | Wave 2 Unified (`small+tier1+reach+solve`, `--budget 100000`) |
|---|---:|---:|---:|---:|
| `proven_requests` | `~527` (`329+21+177`) | `178` (`reach` alone) | `361` | **`548 / 7,859`** (`7.0%`) |
| `fully_proven_shaders` | — | — | `355` | **`484 / 6,738`** |
| `partially_proven_shaders` | — | — | `355` | **`512 / 6,738`** (`7.6%`) |
| `proven_vertex` | — | — | `68` | **`140 / 1,692`** (`8.3%`) |
| `proven_pixel` | — | — | `257` | **`292 / 1,412`** (`20.7%`) |
| `candidates_tested` | — | — | `31,789,727` | `617,562,397` |
| Wall time (`RAYON_NUM_THREADS=2`) | — | `718.41s` | `9.28s` | `765.59s` (`~571 MB` peak WS) |

Every single hit passed full `request_words` + `shader_id` 64-bit `(JAMCRC, FNV-1)` verification (`0` false positives).

### Earlier Iteration Comparison (Why the Optimization & 3-Phase Ladder Mattered)

| Run | Budget | Time | Tested | Proven | `candidate space exhausted` | Notes |
|---|---:|---:|---:|---:|---:|---|
| Initial uncached `prioritized_tex_crcs` | `250,000` | killed at `300s` | — | — | — | `O(N²)` allocation inside recursive `test_tex_product` |
| After `TexCrcOrders` + `slot_cache` (`--tier small`, strict-only) | `5,000` | `10.06s` | `31,120,826` | `355` (`329` enum + `26` solve) | `171` | `~3.1M` cands/s |
| After `TexCrcOrders` + `slot_cache` (`--tier small`, strict-only) | `250,000` | `290.57s` | `1,504,187,568` | `355` (`329` enum + `26` solve) | `429` | 50× budget gave `+0` hits because `strict_res` dropped DCE'd branches (`TShadowCast:0` = `116`) |
| Revised 3-phase ladder + `0..16` `encode_targets` + `CTAB`/SM3 scoring (`--tier small --tier tier1`) | `5,000` | `9.28s` | `31,789,727` | `361` (`350` enum + `11` solve) | `35` | `~3.4M` cands/s; `candidate space exhausted` dropped `92%` |
| Revised unified (`--tier small --tier tier1 --client`) | `100,000` | `765.59s` | `617,562,397` | **`548`** (`350` enum + `187` reach + `11` solve) | `105` | `TShadowCast:0` exhausted dropped `116 → 2`; `TDDMaterialStdEstScrWater` reached `10` |

## 2. Hit Breakdown by Source & Technique

### By Source
| Source | Hits |
|---|---:|
| `enum` (`--tier small --tier tier1`) | `350` |
| `reach` (materials + Wave 1 `DrawExtras` + joint `LightMask+Depth24`) | `187` |
| `solve` (per-shader inverse constraint solver) | `11` |
| **Total** | **`548`** |

### By Source × Technique
- **`reach` (`187`):** `TDDMaterialStdEstScr` (`139`), `TDDMaterialStdScrVtxAlpBld` (`27`), `TDDMaterialStdEstScrWater` (`10`), `TDDMaterialStdEstVfx` (`7`), `TDDMaterialStdEstObj` (`4`).
- **`solve` (`11`):** `TSoftBody` (`8`), `TBrowserFont` (`1`), `TDeferredLighting` (`1`), `TGrass` (`1`).
- **Combined `by_technique` (`548`):** `TGUI` (`248`), `TDDMaterialStdEstScr` (`139`), `TRadialBlurFilter` (`39`), `TDDMaterialStdScrVtxAlpBld` (`27`), `TMaterialVelocity` (`18`), `TSky` (`11`), `TDDMaterialStdEstScrWater` (`10`), `TSystem` (`8`), `TSoftBody` (`8`), `TDDMaterialStdEstVfx` (`7`), `TDevelop` (`7`), `TFilter` (`6`), `TBloomFilter` (`5`), `TDDMaterialStdEstObj` (`4`), `TMaterialNull` (`3`), and `1` each of `TOcclusionQuery`, `TDummy`, `TGrass`, `TDeferredLighting`, `TBrowserFont`, `TAppCubeMapFilter`, `TImagePlaneFilter`, `TAntialiasing`.

Note: `TShadowCast` projection in `shader_reach` produced `0` verified hits in this run (`TShadowCast` still has `990` residual shaders across passes `0..3`), indicating a remaining mismatch in shadow-pass runtime draw state or `encode_targets`/material projection that belongs to runtime capture or follow-up `DDO.exe` inspection.

## 3. Residual Taxonomy (`6,254` Unsolved `SHADER` Records)

| Blocking Reason | Shaders | % of Residuals |
|---|---:|---:|
| `budget exhausted` | `6,149` | `98.3%` |
| `candidate space exhausted without matching request_id` | `105` | `1.7%` |

### Top 15 Residual `top_candidate` Passes (All `6,254`)
| Technique:Pass | Shaders |
|---|---:|
| `TDDMaterialStdEstScr:1` | `1,730` |
| `TDDMaterialStdEstScr:0` | `1,368` |
| `TDDMaterialStdEstObj:0` | `1,013` |
| `TShadowCast:1` | `576` |
| `TDeferredLighting:4` | `357` |
| `TPrimitive:0` | `228` |
| `TShadowCast:0` | `170` |
| `TDDMaterialStdEstObj:1` | `167` |
| `TShadowCast:3` | `148` |
| `TMaterialStdCld:0` | `109` |
| `TShadowCast:2` | `96` |
| `TPrimitive2D:0` | `42` |
| `TSystem:18` | `40` |
| `TDeferredLighting:2` | `34` |
| `TGrass:10` | `26` |

### `candidate space exhausted` (`105` Shaders)
`TDeferredLighting:4` (`35`), `TSystem:18` (`17`), `TBloomFilter:4` (`12`), `TImagePlaneFilter:0` (`12`), `TMirage:2` (`4`), `TCollision:0` (`4`), `TShadowReceive:6` (`3`), `TSystem:0` (`2`), `TFilter:0` (`2`), `TSystem:23` (`2`), `TReflectiveShadowMap:1` (`2`), `TShadowCast:0` (`2`), `TSky:0` (`2`), and `1` each of `TSoftBody:21`, `TAntialiasing:0`, `TBloomFilter:3`, `TBloomFilter:1`, `TLightShaft:0`, `TSystem:3`.

## 4. Why Offline Inversion Hits a Mathematical Wall

The `6,149` `budget exhausted` residuals are dominated by `TDDMaterialStdEstScr:0/1` (`3,098`), `TDDMaterialStdEstObj:0/1` (`1,180`), `TShadowCast:0..3` (`990`), `TDeferredLighting:4` (`357`), and `TPrimitive:0` (`228`). Per `specs/037-client-explorer/research/shader-enum-gpu-1/report.md`:
- Those techniques have `10^16` to `10^89` reachable function-slot × texture-CRC combinations even after restricting `head.layouts` to `playout` and `encode_targets` to `0..16`.
- A 64-bit `(JAMCRC, FNV-1)` hash prevents algebraic inversion beyond small active subsets.
- Therefore, offline solving (`enum` + `reach` + `solve`) cleanly captures the tractable corpus (`548 / 7,859` requests, `20.7%` of pixel programs), while the remaining `~7,311` requests require **runtime capture** via the DDON hook library documented in Wave 4 (`runtime-capture-fallback.md`, hooking `sShader2::request` `0x12e59a0` and `sShader2::calcShaderID` `0x12e2330` → `solved.json`).
