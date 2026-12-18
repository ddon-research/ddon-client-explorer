# Spec 045 Forensics: `NativeSpkg` Rendering, `.spkg` Authoring & 100% Proven Parity (2026-12-17)

Grounded directly in live client assets (`D:\DDON_02030004\nativePC\{usershader\DDOShaderPackage.mfx, sa\DX9\root\sc\DX9\root.spkg}`), `ddon-client-explorer`, and Win10 `fxc.exe` (`10.0.26100.0`, `/Zpr`).

---

## 1. Remaining `.mfx` → `root.spkg` DX9 Bridge Gaps (`100%` `small+client` Closure)

After Spec `044` (`9839749c`), sweeping `AllTractable + --client` (`480` deduplicated targets across `416` unique programs, `0` HLSL refusals, `0` invalid refs, `0` compile failures) leaves **`472 / 480` (`98.3%`)** L2 equivalent (`439 / 446` `98.4%` on `--tier small --client`). Every remaining genuine divergence (`7/7` `small --client` + all `6/6` PS & `1/4` VS `abi-diff`s) reduces to **three localized bridge bugs** plus **one compiler constant-folding quirk**:

| Program(s) | Technique:Pass (`playout`, `enc`) | Current Failure | Root Cause & Exact Fix |
|---|---|---|---|
| **`176_vs`**, **`1865_ps`**, **`2967_ps`** | `TDevelop:0` (`pl=47`, `enc=0x5`) | `176_vs` missing `TEXCOORD1` (`o2`); `1865_ps`/`2967_ps` missing `v1` + L2 value diff (`60 -> 64`) | **Bug A (`bridge_liveness.rs:356`):** `backward_switch` walks `Statement::Switch`'s body block linearly backward as if every `case` falls through, killing `pixel` across `case 10 -> case 5 -> case 4 (w=1.0)` and falsely pruning `TEXCOORD1`. Fix: partition `Statement::Switch` by `Case`/`Default` arms and `Break`, joining arm demands from `saved_live`.<br>**Bug B (`direct3d9.rs`, `bridge_encode.rs`):** `CBDevelopFlags__packed0` is packed `int4` in `root.spkg`, emitted as `float4` (`+6` `(int)(float)` truncations). Fix: emit `int4`/`uint4` for packed 4-word slots whose constituent variables are all integer scalars/vectors. Fixing A+B yields **L4 `instruction-identical`** on `176_vs` & `1865_ps` and **L2 equivalent (`max_abs=0`)** on `2967_ps`. |
| **`2230_ps`**, **`2282_ps`**, **`2341_ps`**, **`2939_ps`** | `TDDMaterialStdEstObj:1`, `:2` (`pl=19`, `enc=0x0`) | `abi-diff` on `TEXCOORD5`/`TEXCOORD6` (`+1` instr), L2 / `texkill` diff | **Bug C (`proven.rs`, `bridge.rs`, `bridge_pack.rs`):** `proven.rs` passes `paired_entry: None` for `Stage::Pixel`, and `collect_ps_struct_interpolators` never filters against the paired VS return struct (`VS_MaterialStdEst` exports `MATERIAL_OUTPUT_EX` without `: LocalPosition`; PS reads `DD_MATERIAL_OUTPUT::lposition` -> shifts `uv_primary` to `TEXCOORD6`). Fix: pass paired VS entry semantics and leave unmatched PS struct fields zero-initialized in `(OrigStruct)0`, yielding **`l1 abi pass` & `instr_delta = 0`** on all 4 targets. |
| `1099_vs` (`Tier2`) | `TGPUParticle:0` (`pl=58`, `enc=0x6`) | `abi-diff = 0`, `59 -> 59` (`delta = 0`), `abs_err = 1.2e-4` (case 14) | **FXC constant-folding quirk (not a bridge bug):** `def c0.z` (`(pi/2048)/(2*pi)`) differs by 1 ULP between `fxc 9.29` (`0.000244140654`) and `fxc 10.1` (`0.000244140625`), amplified by `+32768` inside `sincos` (`1.2e-4` vs `ABS_TOL = 1e-4`). |
| `259_vs`, `480_vs`, `1191_vs` | `TDDMaterialStdEstScr:1` (`pl=13/14`) | `abi-diff` only (`0.0` error under `--ctab-align`) | Stream ordering permutation on `v#` (`[stream0, 0, 0, 0x8771a000]`) between `fxc 9.29` and `fxc 10.1`; already L2 equivalent (`0.0` error) under `--ctab-align`. |

### 1.1 Wave 1 Scorecard

After fixing `bridge_liveness.rs` (`backward_switch` arm/break isolation + `Return` live-clear & `return_observed`), `direct3d9.rs` / `bridge_encode.rs` (`int4`/`uint4` packed cbuffer slots), `proven.rs` (passing `paired_entry` for `Stage::Pixel`), and `bridge_pack.rs` / `bridge.rs` (paired-VS `InterpPlan` bin/lane alignment when `vs_slot != ps_slot`):

| `--proven --ctab-align` Sweep | Targets (`VS` + `PS`) | L2 Semantic-Equivalent | L4 Instruction-Identical (`VS` / `PS`) | L1 `abi-diff` (`VS` / `PS`) | Refusals / Failures |
|---|---|---|---|---|---|
| `--tier small` | **`301`** (`52` + `249`) | **`301 / 301` (`100.0%`)** | `39` / `172` (`211`) | `0` / `0` | `0` / `0` |
| `--tier small --client` | **`445`** (`161` + `284`) | **`445 / 445` (`100.0%`)** | `110` / `181` (`291`) | `3` (known `TDDMaterialStdEstScr:1`) / `0` | `0` / `0` |
| `--tier tier1` | **`23`** (`20` + `3`) | **`23 / 23` (`100.0%`)** | `19` / `3` (`22`) | `0` / `0` | `0` / `0` |
| `--techniques TSoftBody,TDeferredLighting,TBrowserFont` | **`13`** (`3` + `10`) | **`13 / 13` (`100.0%`)** | `3` / `8` (`11`) | `0` / `0` | `0` / `0` |

Closed targets (`--tier small --client`, `max_abs_err = 0.0`, `max_ulp = 0`, `abi_diffs = []`, `instr_delta = 0` on all 7):
- `176_vs` (`TDevelop:0/2/4`): L4 `instruction_identical` (`20 == 20`)
- `1865_ps` (`TDevelop:0`): L4 `instruction_identical` (`60 == 60`)
- `2967_ps` (`TDevelop:0`): L3 `def_layout_only` (`58 == 58`)
- `2230_ps`, `2282_ps` (`TDDMaterialStdEstObj:1`), `2341_ps`, `2939_ps` (`TDDMaterialStdEstObj:2`): L2 `equivalent` (`47==47`, `40==40`, `46==46`, `54==54`, `abi_diffs = []`, `instr_delta = 0`)

---

## 2. `.spkg` Authoring Invariants & `.mfx` Editing Scope (`root.spkg`)

### 2.1 Measured `root.spkg` Invariants
- `shader_num = 6,738`, `vs_num = 1,692`, `ps_num = 1,412`, `gs_num = 0`, `ia_num = 75`, `table_num = 7,860`, `resource_num = 14,333`, `params = 35,896` `u32` words.
- **100%** (`1,692/1,692` VS, `1,412/1,412` PS) have `reserved=false`, `compiled=false`, `regcount=0`, `crc=0`. Only `code` (and derived `codesize`/`pcode`) varies.
- `Shader::desc` takes only `0x1` (`colorout=1`), `0x3` (`colorout=3`), and `0x101` (`colorout=1, depthout=1`), derivable from PS SM3 `oC*` / `oDepth`.
- **Two-level sharing:** `911/1,692` VS shared (up to `131` shaders/VS), `931/1,412` PS shared (up to `78` shaders/PS), and `7,859` `request_id`s share `6,738` `SHADER` records (up to `12` requests/`SHADER`).

### 2.2 PC `SHADER::param_info` & `Package::params` (`nDraw::SHADER_PARAM`)
The PC client binds constants and samplers directly from `SHADER::params`, `SHADER::param_info`, and `SHADER::resources` for `.spkg` shaders (`sub_12E3200` `CTAB` fallback is only for loose bytecode):
- `param_info: [u32; 2]` (`[0]` VS, `[1]` PS): `total:8 == sampler_num:4 + float_num:8 + hi8:8 + hi4:4` on **`6,738 / 6,738` (`100%`)**; `max(params + vs_total + ps_total) == 35,896 == params.len()`.
- Per stage slice: `sampler_num` sampler words -> `float_num` float-constant words -> upper 12-bit (`bits 20..32`) words (`1,665` shaders have non-zero bits `20..32`, to be verified in `sub_12E3200` via read-only private IDA copy in `T004`).
- **Sampler word:** `sampler_reg:12 | sampler_res_idx:10 | texture_res_idx:10` (indices into shader's `resources` slice).
- **Float4 word:** `is_texsize:1 | res_idx:7 | cbuf_vec4_offset:8 | reg_idx:8 | reg_count:8` (`bit 0 = 1` indicates `__<tex>__invsize` targeting texture resource index).

### 2.3 `buckets[4096]` + `tables[0]` Sentinel Trap
- `tables[0]` is a sentinel (`id: 0, next: 926, index: 0, conflict: false`); `buckets[0] == 0` shares the same integer `0` as empty buckets. Bucket `0` entries start at `tables[tables[0].next]`.
- Safe upsert (`upsert_request`): NEVER overwrite `tables[0]`. Walk `buckets[id & 0xfff]`; if `bucket == 0` and inserting, splice after sentinel (`next = tables[0].next; tables[0].next = new_idx`).

---

## 3. `NativeSpkg` Full 3D Viewer Rendering Architecture

### 3.1 Naga SM3→WGSL Coverage & Current Bottlenecks (`root.spkg`)
- `ddon-client-explorer shader naga root.spkg`: **`3,104 / 3,104` (`100.0%`)** VS+PS programs validate as WGSL (`1,377` `(oC0,)`, `24` `(oC0, oDepth)`, `11` `(oC0, oC1)`, `446` VS `texldl`, `725` `vFace`, `916` `vPos`, `826` PS `COLOR0`, `888` `texkill`).
- Why **`93.8%`** (`2,371 / 2,529`) of 3D Material `pass=0` shaders currently fall back in `shader_bind.rs`:
  1. **`map_vertex_attr` (`shader_bind.rs:630-661`)** checks raw DX9 semantic names instead of `SHADER::playout` co-packing (`bridge_input.rs`), rejecting `BINORMAL0` / `TEXCOORD2+` (`93.8%`) and misbinding co-packed fields in the remaining `6.2%`.
  2. **`DrawState` mismatch (`shader_attach.rs`):** queries `Lighting::Forward`, `encode_targets = 0`, `Dissolve::Own`, `FDynamicLight0 = Off`, whereas `91.0%` of `Obj` and `61.7%` of `Scr` `pass=0` shaders use Light Pre-Pass (`tLightAccumulationTexture0`), `95.6%` use `FOutputEncodeSRGBRCRGB`/`SRGB`/`SRGBRRRGBI` (`0x6`/`0x5`/`0x7`), `94.7%` `Obj` / `69.7%` `Scr` use `Dissolve::Texture`, and `94.1%` `Obj` use `CBSkinning`/`tMatrixMap`.
  3. **Missing engine uniforms & unfilterable `tMatrixMap`:** `CBScreen`, `CBViewProjection` (`fViewI`, `fProjI`, `fViewProjI`, `fCameraPos`, `fCameraDir`, `fCameraFarClipLog2*`), `CBAmbient` (`fSHCoef[7]`, threshold), `CBFog` (zero `fFogDensity`/`fFogHDensity` from `.mfx` default `1.0`), `CBHDRFactor`, `CBROPTest`, `CBDissolve`, `CBLightMask`, `sLightParam0`/`DL0`, and non-filtering `Rgba32Float` `tMatrixMap` (`CBSkinning`).

### 3.2 DDON Light Pre-Pass (Deferred Lighting) Specification (`DDOShaderPackage.mfx`)
DDON uses a **3-stage Light Pre-Pass** (NOT a 3-RT albedo G-buffer):
- **`pass=1` (1 RT `oC0`) / `pass=2` MRT (2 RTs `oC0`, `oC1`):**
  - `RT0.xy` (`tGBuffer`): Spheremap View Normal (`nv = (vec4(N,0)*fView).xyz; enc = nv.xy / sqrt(nv.z*8+8) + 0.5`).
  - `RT0.z`: `saturate(ln(shininess) / 8.0)`.
  - `RT0.w`: `fLightGroup` (+ `128.0 / 255.0` when HalfLambert).
  - `RT1.xy` (`tDSFBuffer`, MRT only): 16-bit log-linear view depth `frac([1, 255] * log2(w+1) * fCameraFarClipLog2Inv) - ...`; `RT1.zw` = duplicate spheremap normal.
- **`TDeferredLighting` Light Volume Pass (`PS_DeferredLighting_LightVolume`, obj `1823`):**
  - Decodes view normal (`fViewI`), `specularPower = exp(rt0.z * 8.0)`, `halfLambert = step(0.5, rt0.w)`, world pos from `gbuffer_depth` + `fViewProjI`.
  - Evaluates `FBRDFDeferredLighting` -> writes **`tLightAccumulationTexture0` (`Rgba16Float`)** = `vec4(diffuse_accum, luma(specular_accum))`.
- **`pass=0` Material Shading Pass (`1 RT oC0`):**
  - Samples `tLightAccumulationTexture0` (+ `sLightParamDL0`), computes albedo/specular/env/emission/fog, and applies `encode_targets` (`0x6` `sqrt(c * fHDRCompressEncode)`, etc.), which `ddon-render` decodes into linear HDR (`Rgba16Float`) before tonemap/gamma blit to `Rgba8UnormSrgb`.
