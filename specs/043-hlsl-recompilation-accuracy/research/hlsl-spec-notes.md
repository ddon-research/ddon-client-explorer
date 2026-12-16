# Official Microsoft HLSL / DX9 / SM3 / FXC Reference Notes (Spec 043)

Research notes distilled from the official Microsoft documentation converted and cloned under `D:\research\hlsl-docs\`.

## Corpus Inventory (`D:\research\hlsl-docs\`)

| Artifact | Source | Size / Scale | Notes |
| --- | --- | --- | --- |
| `hlsl.md` | `C:\Users\morph\Downloads\hlsl.pdf` | 60 pages, 2,599 lines (158,553 B) | HLSL Working Draft Specification (2026-11-10) |
| `windows-win32-direct3dhlsl.md` | `C:\Users\morph\Downloads\windows-win32-direct3dhlsl.pdf` | 2,780 pages, 63,223 lines (1,920,045 B) | Win32 Direct3D HLSL reference (SM1–SM5, DX9 asm, FXC errors, preprocessor) |
| `cpp-build-msvc-170.md` | `C:\Users\morph\Downloads\cpp-build-msvc-170.pdf` | 1,891 pages, 50,425 lines (2,315,034 B) | MSVC 17.0 compiler/build CLI reference (`/E`, `/EP`, `/Zc:preprocessor`) |
| `HLSLChanges.rst` | `microsoft/DirectXShaderCompiler` `main/docs/HLSLChanges.rst` | 253 lines (11,788 B) | DXC architecture / LLVM-Clang fork & `d3dcompiler_47.dll` transition design |
| `hlsl-specs/` | `https://github.com/microsoft/hlsl-specs` (`--depth 1`) | Shallow clone | LaTeX language specs (`specs/language/*.tex`), proposals (`proposals/*.md`) |
| `DirectX-Specs/` | `https://github.com/microsoft/DirectX-Specs` (`--depth 1`) | Shallow clone | `d3d/archive/D3D11_3_FunctionalSpec.htm`, `HLSL_SM_6_7_QuadAny_QuadAll.md`, etc. |

---

## Q1 — DX9 SM3 `VPOS`, Half-Pixel Center & Clip-Space Offset (`fScreenHalfPixelOffset`)

### 1.1 DX9 vs D3D10+ Pixel Coordinate System
- **D3D9 pixel coordinate origin:** Per `D3D11_3_FunctionalSpec.htm` §3.3.1 (*Pixel Coordinate System*, lines 902–913, and constants table lines 29988–29998):
  - In **D3D9 and prior**, the pixel coordinate system origin `(0, 0)` was the **center of the top-left pixel** on the RenderTarget — i.e., `(0.5, 0.5)` away from the upper-left corner of the RenderTarget. Consequently, D3D9 pixel centers sit at **integer** locations (`D3D11_PS_LEGACY_PIXEL_CENTER_FRACTIONAL_COMPONENT = 0.0f`).
  - In **D3D10/D3D11+**, the pixel coordinate system origin moved to the **upper-left corner** of the RenderTarget, so pixel centers are at `(x + 0.5, y + 0.5)` (`D3D11_PS_PIXEL_CENTER_FRACTIONAL_COMPONENT = 0.5f`), aligning pixel coordinates with the **texel coordinate system** (§3.3.2, origin at top-left corner of texture, texel `(i, j)` center at `(i + 0.5, j + 0.5)`).
  - The spec explicitly notes that D3D11 applications emulating D3D9 pixel coordinates shift their viewport top-left corner by `(-0.5, -0.5)` (or adjust shader input position coordinates by `0.5`, §1.x changelog line 374–376 & §3.3.1 line 911–912).

### 1.2 SM3 `VPOS` (`vPos`) Semantics vs D3D10+ `SV_Position`
- **`ps_3_0` `vPos` register (`windows-win32-direct3dhlsl.md`, p. 209 line 6353; p. 213 lines 6546–6566; p. 2005 lines 45090–45093):**
  - `VPOS` (register `vPos`, declared with `dcl` using `.x`, `.y`, or `.xy` mask only — `.zw` are **undefined**) holds the current pixel's `(x, y)` screen-space coordinates in pixels.
  - Because D3D9 pixel centers are at integer locations `(0, 0), (1, 0), ...`, **`VPOS.xy` in D3D9 is integer-centered** (`0.0, 1.0, ..., W-1`), whereas **`SV_Position.xy` in D3D10+ PS is half-integer-centered** (`0.5, 1.5, ..., W-0.5`).
  - Microsoft's migration doc (*Direct3D 9 VPOS and Direct3D 10 SV_Position*, p. 213 lines 6548–6552) explicitly flags this: *"In Direct3D 10 and later, the `SV_Position` semantic (when used in the context of a pixel shader) specifies screen space coordinates (offset by 0.5)."*
  - **Actionable rule for Spec 043:**
    - When recompiling/emulating a D3D9 `ps_3_0` shader that reads `VPOS` on a D3D10+/D3D11/Vulkan/Modern backend whose fragment position (`SV_Position` / `gl_FragCoord`) is `(x + 0.5, y + 0.5)`, subtract `0.5` (`sv_position.xy - 0.5`) to recover D3D9 `VPOS.xy` — **unless** the viewport itself was already shifted by `(-0.5, -0.5)`.
    - For full-screen / screen-space quad vertex shaders applying D3D9 half-pixel clip-space offset (`fScreenHalfPixelOffset` = `(-1/W, +1/H)` in NDC clip space `[x: -1..+1, y: +1..-1]`, equivalent to `(-0.5, -0.5)` pixels before viewport transform): in D3D9, subtracting `(0.5/W * 2, -0.5/H * 2) = (1/W, -1/H)` from NDC `(x, y)` aligns texel `(i + 0.5)/W` with pixel center `(i, j)`. On a D3D11+ backend with standard `(0.5, 0.5)` pixel centers, keeping that D3D9 half-pixel clip offset in the VS shifts vertices by an extra half-pixel unless `fScreenHalfPixelOffset` is zeroed or the viewport/projection compensates.

---

## Q2 — DX9 SM3 VS->PS Linkage & Semantic / Interpolator Rules

### 2.1 Register Files & Hardware Profile Separation (`windows-win32-direct3dhlsl.md` pp. 244–248, 1708–1709, 2005–2006)
- **No mixed shader versions in hardware (`p. 244`, lines 7057–7063):** Hardware `vs_3_0` may **only** pair with `ps_3_0` (never with earlier shader versions or fixed-function pipeline). Only software-only `vs_3_0` (`vs_3_sw`) may pair with older pixel shaders (restricted to FVF-compatible output semantics).
- **VS `vs_3_0` outputs (`p. 244–245`, `p. 1591` lines 36008–36045, `p. 1709` line 38341):**
  - 12 generic `o#` (`o0`–`o11`) write-only output registers, each requiring `dcl_<semantic> o#[.mask]`.
  - Breakdown: **1** mandatory 4-component `POSITION[0]` (or `POSITIONT0`, full `.xyzw` mask required, `ERR_WRITE_ALL_POS` 4541), up to **10** 4-component interpolator registers (typically 2 color + 8 texcoord, though any `D3DDECLUSAGE` semantics work), and **1** optional scalar `PSIZE` (no mask allowed; if `PSIZE` is unused, only 11 `o#` registers are available; PS cannot read `PSIZE`).
  - Indexing `o#` via `aL` is allowed in `vs_3_0`, **except** registers declared with `POSITION` or `PSIZE` cannot be indexed; if indexing is used, `POSITION` must be in `o0` and `PSIZE` in `o1` (`p. 245`, lines 7092–7095), and the indexed range must be contiguous (`p. 245`, lines 7096–7099).
- **PS `ps_3_0` inputs (`p. 245`, `p. 2005–2006` lines 45072–45128):**
  - **10** `v#` (`v0`–`v9`) 4-component fp32 input registers (indexable by `aL`), consolidating legacy `v#` color and `t#` texcoord registers.
  - **`vPos`** (1 read-only reg, mask must be `.x`, `.y`, or `.xy`, `z`/`w` undefined) and **`vFace`** (1 read-only scalar; only sign bit `< 0` vs `> 0` is valid — negative = back-facing/CCW, positive = front-facing; undefined for lines/points; in asm, `vFace` can only be used as condition in `setp_comp`, `if_comp`, or `break_comp`, lines 45078–45086). Both require `dcl`.
  - **PS outputs (`p. 2026–2030`):** `oC0`–`oC3` (`COLOR0`–`COLOR3`, `oC0` must be written with 4 components `ERR_WRITE_TO_COLOR0` 4530, `COLOR0..COLORn` must be contiguous `ERR_COLOR_CONT` 4538), and scalar `oDepth` (`DEPTH`, `ERR_DEPTH_SCALAR` 4528, range `[0..1]`, single `mov` in `ps_2_0`, replicate source swizzle). In `ps_3_0`, `oC#` supports arbitrary write masks and multiple writes/flow control (`p. 2027` line 45515–45521).

### 2.2 `COLOR0..1` Clamping & Precision in SM3 vs SM1/SM2
- **SM3 `COLOR` inputs are NOT clamped (`p. 2005`, lines 45075–45077):**
  > *"The Input Registers (`v#`) are now fully floating point and the Texture Coordinate Registers (`t#`) have been consolidated into it... **No clamping is performed when the input registers are defined as colors (like texture coordinates).** The evaluation of the registers defined as color differs from the texture coordinates when multisampling."*
- **Compare legacy `ps_1_x` / `ps_2_0` (`p. 2010`, lines 45211–45214; `p. 2779` `WAR_TEXCOORD_CLAMP` 4707):**
  - In `ps_1_x`/`ps_2_0`, `Input Color Register` (`v#`) had lower precision ("guaranteed to have 8 bits of unsigned data in the range `(0, +1)`"). In `ps_1_x`, `t#` read directly into ALU was also clamped `[0, 1]` (`WAR_TEXCOORD_CLAMP` 4707).
  - In **`ps_3_0`**, `COLOR0` / `COLOR1` declared on `v#` are **full fp32 and unclamped** (`[0, 1]` clamping is NOT performed by the interpolator). However, `D3DRS_SHADEMODE = D3DSHADE_FLAT` still affects components declared with `D3DDECLUSAGE_COLOR`: *"When `D3DRS_SHADEMODE` is set for flat shading during clipping and triangle rasterization, attributes with `D3DDECLUSAGE_COLOR` are interpolated as flat shaded. If any components of a register are declared with a color semantic but other components of the same register are given different semantics, flat shading interpolation (linear vs. flat) will be undefined on the components in that register without a color semantic."* (`p. 248`, lines 7189–7193).
- **`FOG` (`oFog`) note:** Legacy `oFog` in pre-3.0 VS was clamped `[0, 1]` before rasterization (`p. 1725`, line 38667–38668). In `vs_3_0`/`ps_3_0`, fixed-function fog is removed; `FOG` / `DEPTH` are just generic `D3DDECLUSAGE` semantics passed to PS (`p. 248`, lines 7194–7198).

### 2.3 `_centroid` & Signature Packing Rules Between VS Output and PS Input
- **`_centroid` (`p. 155` lines 4930–4934; `p. 1819` lines 41071–41073):** Applied to `dcl_semantics_centroid v#[.mask]` in `ps_3_0` (and texture instructions); interpolates at a covered sample within the pixel when MSAA is enabled and the pixel center is uncovered.
- **Strict VS->PS packing compatibility (`p. 246–247` lines 7128–7206; `p. 1819–1820` lines 41075–41101):**
  1. **Semantic matching:** Every semantic+index read by PS inputs (`v#`) must be declared and written by VS outputs (`o#`) with a **superset** write mask (e.g., PS reading `texcoord2` `.w` fails if VS only writes `o7.yz`, `p. 247` lines 7177–7186).
  2. **Component-register co-packing must agree:** Multiple semantics may be packed into one 4-component register via disjoint write masks, **but VS and PS must group the exact same semantics into the same register** (though the register *number* `oM` vs `vN` need not match if they are packed identically!).
     - *Conflict A:* PS packs `texcoord0` (`v0.x`) and `texcoord1` (`v0.yz`) into one register `v0`, while VS splits them across `o5.x` and `o6.yzw` -> **invalid** (`p. 246`, lines 7139–7148).
     - *Conflict B:* PS separates `texcoord1` (`v0.yz`) and `texcoord2` (`v1.w`) into different registers `v0`, `v1`, while VS packs `texcoord0..2` into `o3` -> **invalid** (`p. 247`, lines 7152–7172).
  3. **Semantic uniqueness & no cross-register spanning:** The same semantic+index cannot be declared twice (`ERR_DUPLICATE_INPUT_SEMANTIC` 4501, `ERR_DUPLICATE_OUTPUT_SEMANTIC` 4504), and a single vector semantic (<= 4 components) cannot cross a 4-component register boundary (`p. 1591` line 36034–36036, `p. 1819` line 41077–41079).
  4. **Contiguity diagnostics in FXC (`p. 2775`):** `ERR_TEXCOORD_CONT` (4542) requires `TEXCOORD0..n` contiguity on outputs in legacy profiles; `ERR_COLOR_CONT` (4538) requires `COLOR0..n` contiguity.
  5. **FXC vs DXC semantic mapping (`p. 212`, lines 6522–6528):** For backwards compatibility, FXC treats `POSITION0` as `SV_Position` and `COLOR` as `SV_Target`, whereas DXC treats `POSITION[n]` and `COLOR` as user-defined semantics.

---

## Q3 — `fxc` SM3 Intrinsics, Operators & Edge Semantics

### 3.1 `pow(x, y)` Behavior
- **HLSL spec (`p. 1405` lines 31916–31953):** `pow(x, y)` defines `x < 0` -> `NaN`, `x == 0, y == 0` -> GPU-dependent (`0`, `1`, or `NaN`), `x == 0, y < 0` -> `inf`, `x == 0, y > 0` -> `0`, `x > 0, y == 0` -> `1`.
- **FXC warning (`p. 2762`, `WAR_POW_NOT_KNOWN_TO_BE_POSITIVE` 3571):** *"The `pow(f, e)` intrinsic function won't work for negative `f`, use `abs(f)` or conditionally handle negative values if you expect them."*
- **SM2/SM3 asm `pow` (`pow - vs` `p. 1663` lines 37283–37315; `pow - ps` `p. 1885` lines 42242–42274):**
  - Both `pow - vs` and `pow - ps` explicitly compute **`pow(abs(src0), src1)`** (ignoring the sign bit of `src0`, replicating scalar result to all 4 channels, expanded as `exp2(src1 * log2(abs(src0)))` — see `exp - ps` `p. 1842` line 41483 and `log - ps` `p. 1857` lines 41736–41745).
  - Crucial edge case in `log - ps`: for `v = abs(src) == 0`, `log` returns `-FLT_MAX`, so `0^0` via `exp2(0 * -FLT_MAX)` yields `exp2(-inf/NaN)` or `0`/`1`/`NaN` depending on hardware mul-by-zero rules (`0 * -FLT_MAX = 0 -> exp2(0) = 1` on D3D non-IEEE `0*x=0` hardware, vs `NaN` or `0` on others — matching `p. 1405` line 31931–31932: `"0, or 1, or NAN"`).
  - **Takeaway:** In SM3 bytecode/recompilation, `pow` asm **always** takes `abs(src0)`. If recompiling SM3 `pow` to modern HLSL/GLSL/SPIR-V where `pow(x, y)` is undefined/NaN for `x < 0` (or `pow(0, 0)` differs), emit `pow(abs(x), y)` (and handle `y == 0` / `x == 0` if exact parity is required).

### 3.2 `mova - vs` Rounding vs Float->Int `(int)` Cast
- **`mova - vs` (`p. 1656` lines 37154–37178; `Address Register` `p. 1712` line 38408):**
  - Explicitly uses **round-to-nearest** (`RoundToNearest(src)`), NOT truncation!
- **HLSL `(int)floatVal` cast (`hlsl.md` §4.8 `[Conv.fpint]` lines 1166–1169; `windows-win32-direct3dhlsl.md` `p. 258` lines 7507–7508; `D3D11_3_FunctionalSpec.htm` §22.13.3 `ftoi` lines 26058–26065):**
  - HLSL float-to-integer conversion **truncates towards zero** by discarding the fractional part (matching C cast rules and DXBC `ftoi`). `ftoi` clamps to `[-2147483648.999f .. 2147483647.999f]` and maps `NaN` to `0`.
- **Intrinsics `round` vs `trunc` (`p. 1448` lines 32758–32762; `p. 1522` lines 34186–34195):**
  - `round(x)` rounds to nearest integer with **halfway cases rounded to nearest even** (SM4 `round_ne`, `D3D11_3_FunctionalSpec.htm` §22.10.14 line 24925).
  - `trunc(x)` truncates towards zero (e.g. `trunc(1.6) == 1.0`, `round(1.6) == 2.0`).
  - **Takeaway:** When translating SM3 `mova a0, rN` (used for constant-array/register indexing in `vs_3_0`), you **must** round-to-nearest (`round(src)` before `(int)`), whereas HLSL `(int)x` / SM4 `ftoi` truncates towards zero.

### 3.3 `sincos` (`sincos - vs` / `sincos - ps` / HLSL `sincos`)
- **HLSL `sincos(x, out s, out c)` (`p. 1458` lines 32914–32930):** accepts radians of any range (scalar/vector/matrix); compiler emits range reduction to `[-pi, +pi]` before the asm `sincos` instruction.
- **SM2/SM3 `sincos - vs` (`p. 1680–1682` lines 37610–37687) & `sincos - ps` (`p. 1900–1902` lines 42513–42590):**
  - **Input `src0` MUST be in `[-pi, +pi]`** with a single-channel replicate swizzle; `dst` must be `r#` with write mask `.x` (`cos`), `.y` (`sin`), or `.xy` (`x = cos(V)`, `y = sin(V)`).
  - **SM2 vs SM3 difference:**
    - `vs_2_0`/`vs_2_x`/`ps_2_0`/`ps_2_x` take 2 extra `c#` constant arguments (`D3DSINCOSCONST1`, `D3DSINCOSCONST2`), restrict `p0` predication to replicate swizzles, and **clobber (`undefined`)** `.y` (when `.x`), `.x` (when `.y`), and `.z` (`dest.z is undefined`).
    - `vs_3_0`/`ps_3_0` drop the 2 constant register operands (`sincos dst.{x|y|xy}, src0.{x|y|z|w}`), allow unrestricted `p0` predication, and **do NOT touch** unwritten `.x`/`.y`/`.z`/`.w` channels.

### 3.4 `texkill` / `clip`
- **HLSL `clip(x)` (`p. 1258–1259` lines 29117–29146) -> `texkill - ps` (`p. 1926–1927` lines 43116–43150):**
  - Discards the current pixel if **any** component of `x` is `< 0` (`< 0.0f`; `>= 0` keeps the pixel).
  - Note: in `ps_1_x`..`ps_3_0` asm, `texkill dst` checks **only the first 3 components (`x, y, z`)** of `dst` (`ERR_NO_4COMP_CLIP` 4544 in `ps_1_x`), so HLSL `clip(float4)` in FXC compiles as two `texkill`s or collapses 4 components into 3 (e.g. `min`/`cmp`) in SM2/3.
  - MSAA edges created by `texkill` are not antialiased (pixel shader runs once per pixel).

### 3.5 `dsx`/`dsy` Quad Derivatives & `[branch]`/`[loop]` Gradient Restrictions
- **`dsx - ps` / `dsy - ps` (`p. 1833–1835` lines 41319–41379) & `ddx` / `ddy` (`p. 1270–1277` lines 29319–29478):**
  - Supported in `ps_2_x`, `ps_3_0`+ (NOT `ps_2_0`). Compute screen-space x/y partial derivatives across adjacent pixels executing in lock-step (2x2 quad, consistent with hardware texture LOD calculation; exact differencing formula is hardware-dependent in SM3; coarse/fine split `ddx_coarse`/`ddx_fine` was added only in SM5).
- **Gradient-in-flow-control rules (`p. 176` lines 5476–5482; `p. 1487` lines 33473–33485; `p. 1787–1789` lines 40500–40563; `p. 2027` line 45524–45528; `DirectX-Specs` `HLSL_SM_6_7_QuadAny_QuadAll.md` lines 173–178):**
  - Dynamic/varying per-pixel flow control (`if_comp`, `if_pred`, `break*`, `[branch]`, `[loop]` with varying condition) **forbids** gradient-computing operations (`dsx`, `dsy`, `texld` SM2+, `texldb`, `texldp` / HLSL `tex2D`, `tex2Dbias`, `tex2Dproj`, `ddx`, `ddy`) **when operating on a temporary register (`r#`)** (Scenario A). Even if a branch condition looks uniform at runtime, using a PS-computed value puts it in Scenario A and fails validation! Predication counts as flow control here.
  - **Exceptions (Scenario B — permitted anywhere):**
    1. `dsx`/`dsy`/`texld`/`texldb`/`texldp` whose operand/coordinate is a **read-only interpolator** (`v#` / `t#`),
    2. `texldl` (`tex2Dlod`, explicit LOD — no gradients computed),
    3. `texldd` (`tex2Dgrad`, explicit `ddx`/`ddy` gradients — e.g., hoisting `dsx`/`dsy` before `[branch]` and calling `texldd` inside `[branch]`).
  - **FXC automatic hoisting:** `HLSL_SM_6_7_QuadAny_QuadAll.md` (line 175) and `tex2D(s, t, ddx, ddy)` (`p. 1487` line 33473) note that FXC automatically reorders/hoists gradient computations and `Sample`/`tex2D` out of non-uniform control flow when possible (`WAR_HOISTING_GRADIENT` 4121), or fails with `ERR_GRADIENT_WITH_BREAK` (3526) / `ERR_GRADIENT_FLOW` (4014) / `ERR_DERIV_INVALID_PREDICATE` (4022).

### 3.6 `dp2add - ps`
- **`dp2add - ps` (`p. 1827` lines 41217–41234):** Available in `ps_2_0`, `ps_2_x`, `ps_3_0`.
  - Syntax: `dp2add dst, src0, src1, src2.{x|y|z|w}` (replicate swizzle required on `src2`).
  - Semantics: `dest = src0.r * src1.r + src0.g * src1.g + src2.replicate_swizzle`, replicated to all components in `dst`'s write mask.

### 3.7 `row_major`, `packoffset`, `register(cN)`, Constant Packing & Legacy Samplers
- **Matrix order (`p. 112` lines 3824–3850; `p. 139–141` lines 4514–4586; `p. 2598` lines 58216–58237; `p. 2736` lines 60846–60861):**
  - **Default is `column_major`** (`/Zpc`), meaning each matrix **column** is stored in one 4-component constant register (`c#`), so `mul(vec, mat)` compiles to efficient `dp4` instructions.
  - **`row_major`** (`/Zpr`, `#pragma pack_matrix(row_major)`, or per-variable `row_major` modifier — only valid on matrix types, `ERR_USAGE_MATRIX` 3077) stores each **row** in one constant register.
  - Matrix order affects **only** how uniform/cbuffer inputs are read from constant registers; constructors (`float4x4(...)`) are **always** row-major, and local matrices inside functions are not packed into constant registers (`p. 141`, lines 4580–4584).
- **Direct3D 9 vs Direct3D 10+ constant packing (`p. 262` line 7597–7600; `p. 316–318` lines 8901–9021; `p. 115–120` lines 3920–4048):**
  - **D3D9 auto-allocation** did **not** pack scalars/vectors together into shared registers: *"Unlike the auto-allocation of constants in Direct3D 9, which did not perform packing and instead assigned each variable to a set of `float4` registers, HLSL constant variables follow packing rules in Direct3D 10 and 11."* (`p. 262`, lines 7597–7600).
  - **D3D10+ `cbuffer` / `$Global` / `$Param` packing rules (`p. 316–318`):** 4-byte aligned, **never crosses a 16-byte (4-component vector) boundary** (if an element would straddle, it bounces to the next 4-vector); each `struct` starts a new 4-vector and rounds up to a multiple of 16 bytes; each array element occupies its own 4-vector (not tightly packed).
  - **`register(cN)` vs `packoffset(cN[.xyzw])`:**
    - In D3D9, `: register(cN)` binds a global constant to float constant register `cN` (subcomponent `.xyzw` packing is **only** available with `packoffset`, NOT `register`, `p. 115` line 3923–3924).
    - In D3D10+ (`cbuffer`), `: register(cN)` inside a `cbuffer` is ignored (`p. 115`, line 3925–3926), whereas at global scope it acts like `packoffset` (`p. 120`, line 4037–4038). `packoffset` is **only** valid inside a `cbuffer` (`ERR_NO_GLOBAL_PACK_OFFSETS` 3540, `ERR_PACK_OFFSET_IN_INVALID_SCOPE` 3091), cannot have a shader target qualifier (`ERR_PACK_OFFSET_CANT_HAVE_TARGET` 3542), cannot be mixed with non-`packoffset` elements arbitrarily (auto-packed items follow the last manual `packoffset`, `p. 117` line 3973–3974; `ERR_BIND_INVALID` 3530), and overlapping `packoffset`s produce **no compiler error or warning** (`p. 115`, line 3927–3928)!
- **Legacy `sampler2D` / `tex2D*` vs `SamplerState` + `Texture2D` (`p. 145–147` lines 4672–4766; `p. 1484` lines 33398–33433):**
  - D3D9 binds texture + sampling states together in a `sampler` / `sampler2D` / `samplerCUBE` / `sampler3D` object (`sampler Name = sampler_state { Texture = <tex>; ... };`) bound to `s0`–`s15` (`ps_3_0`) or `s0`–`s3` (`vs_3_0`, where `texldl` is the only VS texture instruction, `p. 245` line 7111 & `p. 1708` line 38318).
  - D3D10+ separates `Texture2D` (`t#`) from `SamplerState` (`s#`); `tex2D(s, t)` works on SM4+ **only** when compiled with `D3DCOMPILE_ENABLE_BACKWARDS_COMPATIBILITY` (`/Gec`) (`p. 1484` line 33412–33413; `ERR_COMPAT_MAKETEXTURE` 3523).

### 3.8 FXC vs DXC Behavioral Clarifications (`HLSLChanges.rst` & `hlsl-specs/proposals/`)
- **`HLSLChanges.rst`:** Documents that DXC forked LLVM 3.7/Clang to replace `fxc.exe` / `d3dcompiler_47.dll` with a thread-safe, virtualized-I/O (`MSFileSystem`) DLL (`DxcCreateObject`, `IDxcBlobEncoding` UTF-8 internal / UTF-16 API paths), splitting compilation into `HLModule` -> `DxilModule`, while keeping CLI/API parity.
- **Key FXC behaviors documented in `hlsl-specs/proposals/`:**
  - **`cbuffer` scoping (`0037-cbuffer-contexts.md`):** In FXC, `cbuffer` behaves like a source-range grouping pragma (preserving enclosing `namespace` qualification, e.g. `ns::a`), whereas DXC historically hoisted `cbuffer` members to global scope.
  - **Integer literals (`0017-conforming-literals.md`, lines 210–228):** In FXC, hex literals are `uint`, octal literals are unsupported (Wait: `windows-win32-direct3dhlsl.md` grammar p. 2744 lists `0#` octal, but `0017` notes observationally FXC does not treat octal as C octal / or differs), decimal literals `> INT32_MAX` and `<= UINT32_MAX` are NOT promoted to `uint`, literals `> UINT32_MAX` without `L`/`UL` fail to parse, and constant-eval multiply overflow wraps/yields `INT32_MIN` (`0x80000000`).
  - **Effects syntax (`0036-202x-deprecations.md`, `p. 2780` `WAR_DEPRECATED_FEATURE` 4717):** FXC supports `< annotations >`, `sampler_state { Texture = <t>; }`, `technique`/`pass`, etc.; Effects are deprecated starting `D3DCompiler_47.dll` and disabled in HLSL 202x.

---

## Q4 — Preprocessor & Grammar Edge Cases (`hlsl.md`, `windows-win32-direct3dhlsl.md`, `cpp-build-msvc-170.md`)

- **Phases of translation & `//` + `\` line continuation (`hlsl.md` §2.2 `Lex.Phases`, lines 544–562; `lex.tex` lines 15–47):**
  - HLSL inherits C++11 translation phases **without** trigraphs or digraphs:
    - **Phase 2:** Every backslash `\` immediately followed by a newline is deleted (line splicing).
    - **Phase 3:** Tokenization & comment isolation (`/* */` and `//`, each comment replaced by a single whitespace; EOF inside an unclosed comment/token is ill-formed -> `ERR_COMMENTEOF` 1001).
    - **Critical consequence:** Because Phase 2 precedes Phase 3, a trailing `\` at the end of a `//` single-line comment splices the **following source line into the comment**!
- **FXC Token-Pasting `##` Divergence (`windows-win32-direct3dhlsl.md` p. 2718 lines 60406–60417):**
  - **Explicit FXC difference from C/C++:** *"Token pasting in the HLSL compiler is slightly different from token pasting in the C compiler, in that **the pasted tokens must be valid tokens on their own**."*
  - Example from MSDN: `#define MERGE(a, b) a##b` followed by `MERGE(float, 4x4) test;` produces `float4x4 test` in C, **but in FXC produces `float4 x4 test`** (because `4x4` is tokenized as `4` followed by `x4` before pasting!). Workaround: `MERGE(MERGE(float, 4), x4)`.
  - HLSL also supports `#` (stringizing) and `#@` (charizing, MSVC extension, listed at `p. 2718` line 60403 and Operators table `p. 2745` line 61054).
- **`#define` & `#if` rules in FXC (`windows-win32-direct3dhlsl.md` pp. 2717–2725):**
  - Redefining a macro with a non-identical token sequence is an error (`ERR_MACRO_REDEFINITION` 1519).
  - No whitespace allowed between macro identifier and `(` in function-like macros.
  - Macro arguments are expanded before substituting into formal parameters unless adjacent to `#`, `#@`, or `##`.
  - `#if`/`#elif` evaluate expressions as `signed long` (no `sizeof`, no casts, no character escapes in preprocessor expressions, `p. 2745` line 61045; functional defines in `#if` expressions fail with `ERR_PP_NOT_YET_IMPLEMENTED` 1517).
  - `/D` supports up to 30 command-line macro definitions (`p. 2718` line 60398).
- **`#line` directive (`windows-win32-direct3dhlsl.md` p. 2731 lines 60724–60766; `cpp-build-msvc-170.md` `/E` & `/EP` pp. 943–952):**
  - `#line lineNumber ["filename"]` performs macro replacement on its tokens and updates `__LINE__` and `__FILE__` (as well as error/debug line attribution). Omitting `"filename"` preserves the previous filename.
  - Note on `cpp-build-msvc-170.md`: this PDF covers MSVC build/compiler options (e.g., `/E` emits `#line` around includes and `#if` blocks and warns that MSVC traditional preprocessing omits spaces between adjacent tokens like `m(int)main()` -> `intmain`, lines 27549–27576; `/EP` suppresses `#line`; `/Zc:preprocessor` enables the C++11/C99 conforming token-based preprocessor replacing `/experimental:preprocessor`, lines 28025–28038). Detailed C/C++ `#`/`##` reference pages are not in `cpp-build-msvc-170.pdf`, whereas HLSL's own `#`/`##`/`#line`/`#pragma` rules are directly documented in `windows-win32-direct3dhlsl.md` pp. 2717–2745 and `hlsl.md` §2.2.
- **HLSL-specific `#pragma` & tokens (`windows-win32-direct3dhlsl.md` pp. 2733–2746; `hlsl.md` §2.4 `Lex.PPNumber` lines 686–687):**
  - FXC recognizes only 4 pragmas: `def`, `message`, `pack_matrix`, `warning` (unrecognized pragmas warn `WAR_UNKNOWN_PRAGMA` 3568 and continue; `#pragma warning` has **no** `push`/`pop` support unlike MSVC C++, `p. 2739` line 60907, and warnings `> 4699` only take effect outside functions).
  - `pp-number` swizzle rule (`hlsl.md` §2.4 / `lex.tex` line 213–217): a preprocessing number cannot end in `.` if immediately followed by a vector swizzle (`scalar-element-sequence`, e.g., `1.xx`); the `pp-number` is truncated before the `.` (requires LL(2) lexing).
  - `#hlsl_full_path` internal directive (`ERR_LATE_FULL_PATH` 1520): must be the first content in a source file if present.
