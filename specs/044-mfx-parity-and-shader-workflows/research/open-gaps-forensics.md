# Open Gaps Forensics: Post-Spec 043 Baseline (2026-12-17)

Exhaustive quantification of remaining open gaps after closing Spec `043` (`058da7ce`), measured against `D:\DDON_02030004\nativePC\{usershader\DDOShaderPackage.mfx, sa\DX9\root\sc\DX9\root.spkg}` with Win10 `fxc.exe` (`10.0.26100.0`, `/Zpr`) and `ddon-client-explorer`.

---

## 1. `.mfx` -> `root.spkg` Proven Baselines (Post-Spec 043)

| Proven Slice | Stage | Targets | L4 Ident | L2 Eq | L1 `abi-diff` | L3 `body-differs` | L2 Diverged |
|---|---|---:|---:|---:|---:|---:|---:|
| `--tier small` | VS | 54 | 6 | 7 | 41 | 7 | 47 |
| `--tier small` | PS | 248 | 54 | 99 | 47 | 147 | 149 |
| `--tier tier1` | VS | 20 | 0 | 0 | 5 | 15 | 20 |
| `--tier tier1` | PS | 3 | 3 | 3 | 0 | 0 | 0 |
| `--tier small --client` (`reach`) | VS | 181 | 6 | 7 | 168 | 7 | 174 |
| `--tier small --client` (`reach`) | PS | 283 | 56 | 101 | 63 | 164 | 182 |
| `TBrowserFont:1`, `TDeferredLighting:0` | PS | 2 | 2 | 2 | 0 | 0 | 0 |

---

## 1a. Wave 1 Scorecard (`T001`–`T004`, Verified After `WAVE1-REV-1` Fixes)

Re-measured with `ddon-client-explorer shader programs DDOShaderPackage.mfx --package root.spkg --fxc "10.0.26100.0\x64\fxc.exe" --proven` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`, `0` HLSL refusals, `0` invalid program refs) after applying `WAVE1-REV-1` fixes (`lvalue_demand` whole-member mask preservation + `(Owner, u16)` key in `in_declaration_order` / `in_program_declaration_order`):

| Proven Slice | Stage | Targets (Before -> After) | L4 Ident (Before -> After) | L2 Eq (Before -> After) | L1 `abi-diff` (Before -> After) | L3 `body-differs` (Before -> After) | L2 Diverged (Before -> After) |
|---|---|---:|---:|---:|---:|---:|---:|
| `--tier small` | VS | 54 -> 54 | 6 -> **24** (+18) | 7 -> **27** (+20) | 41 -> **23** (-18) | 7 -> 7 (0) | 47 -> **27** (-20) |
| `--tier small` | PS | 248 -> 249 | 54 -> **138** (+84) | 99 -> **234** (+135) | 47 -> **41** (-6) | 147 -> **70** (-77) | 149 -> **15** (-134) |
| `--tier tier1` | VS | 20 -> 20 | 0 -> **17** (+17) | 0 -> **17** (+17) | 5 -> **3** (-2) | 15 -> **0** (-15) | 20 -> **3** (-17) |
| `--tier tier1` | PS | 3 -> 3 | 3 -> **3** (0) | 3 -> **3** (0) | 0 -> **0** (0) | 0 -> **0** (0) | 0 -> **0** (0) |
| `--tier small --client` (`reach`) | VS | 181 -> 206 | 6 -> **26** (+20) | 7 -> **29** (+22) | 168 -> **105** (-63) | 7 -> 75 (+68, cleared from L1) | 174 -> 177 (+3 from +25 targets) |
| `--tier small --client` (`reach`) | PS | 283 -> 284 | 56 -> **146** (+90) | 101 -> **252** (+151) | 63 -> **48** (-15) | 164 -> **90** (-74) | 182 -> **32** (-150) |

Summary of Wave 1 closures (`B2964`–`B2966`):
- **`T001` (`B2964`)**: Audited `sub_12E4D50` (`02030004.expanded.pe.i64`), mapped all 14 `FOutputEncode*` indices (`0..13`) and nibble-per-RT dispatch (`specs/044-mfx-parity-and-shader-workflows/research/ida-encode-targets.md`).
- **`T002` (`B2965`)**: Switched to `.mfx` object-ID ordering (`(Owner, object_id, offset)` with `(Owner, u16)` rank keys), kept `__<tex>__invsize` inline under `Owner::ConstantBuffer`, moved `fScreenHalfPixelOffset` preamble-first with scalar `mad; mad` math, and switched bridge global collection to statement-execution pre-order (`tier1` VS `body-differs` `15 -> 0`; `small` PS L2 Eq `99 -> 234`).
- **`T003` (`B2966`)**: Fixed `INTRINSIC_CLIP = 14`, `float : VFACE < 0.0`, unbound `crc == 0` -> `Texture::values`, `COLOR0` first inside `__BRIDGE_PS_*`, `PC_DECODE_MODES` `0x0a` (`DEPTH24`), `float4` zero-padded VS `TEXCOORD#` outputs, and all 14 `FOutputEncode*` helpers with nibble MRT dispatch (`small --client` PS `abi-diff` `63 -> 48`, VS `abi-diff` `168 -> 105`).

---

## 1b. Wave 2 Scorecard (`T005`–`T007`, Verified After `WAVE2-REV-1` Fixes)

Re-measured with `ddon-client-explorer shader programs DDOShaderPackage.mfx --package root.spkg --fxc "10.0.26100.0\x64\fxc.exe" --proven` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`, `0` HLSL refusals, `0` invalid program refs) after applying all 4 `WAVE2-REV-1` fixes (poisoning unmatched `CTAB` + tail slots in `BindingRemap`, `Construct.cols` guard for matrix constructors, `is_array` tracking on `ExprNode::Other`/`Member`/`Index`, and rejecting `Break`/`Continue` in `parse_counted_for`):

### Strict (`BindingMode::ExactRegister`, Wave 1 -> Wave 2)

| Proven Slice | Stage | Targets (W1 -> W2) | L4 Ident (W1 -> W2) | L2 Eq (W1 -> W2) | L1 `abi-diff` (W1 -> W2) | L3 `body-differs` (W1 -> W2) | L2 Diverged (W1 -> W2) |
|---|---|---:|---:|---:|---:|---:|---:|
| `--tier small` | VS | 54 -> 53 | 24 -> **39** (+15) | 27 -> **52** (+25) | 23 -> **1** (-22) | 7 -> 10 (+3, +3 `def-layout`) | 27 -> **1** (-26) |
| `--tier small` | PS | 249 -> 249 | 138 -> **171** (+33) | 234 -> **243** (+9) | 41 -> **2** (-39) | 70 -> 76 (+6) | 15 -> **6** (-9) |
| `--tier tier1` | VS | 20 -> 20 | 17 -> **19** (+2) | 17 -> **19** (+2) | 3 -> **0** (-3) | 0 -> 1 (+1) | 3 -> **1** (-2) |
| `--tier tier1` | PS | 3 -> 3 | 3 -> **3** (0) | 3 -> **3** (0) | 0 -> **0** (0) | 0 -> **0** (0) | 0 -> **0** (0) |
| `--tier small --client` (`reach`) | VS | 206 -> 162 | 26 -> **110** (+84) | 29 -> **157** (+128) | 105 -> **4** (-101) | 75 -> **45** (-30, +3 `def-layout`) | 177 -> **5** (-172) |
| `--tier small --client` (`reach`) | PS | 284 -> 284 | 146 -> **180** (+34) | 252 -> **263** (+11) | 48 -> **6** (-42) | 90 -> 98 (+8) | 32 -> **21** (-11) |

### `--ctab-align` (`BindingMode::ByCtabName`, Wave 2 Strict -> Wave 2 `--ctab-align`)

| Proven Slice | Stage | Targets | L4 Ident | L2 Eq (Strict -> CTAB) | L1 `abi-diff` | L3 `body-differs` | L2 Diverged (Strict -> CTAB) |
|---|---|---:|---:|---:|---:|---:|---:|
| `--tier small` | VS | 53 | 39 | 52 -> **52** (0) | 1 | 10 (+3 `def-layout`) | 1 -> **1** (0) |
| `--tier small` | PS | 249 | 171 | 243 -> **247** (+4) | 2 | 76 | 6 -> **2** (-4) |
| `--tier tier1` | VS | 20 | 19 | 19 -> **20** (+1, **100%**) | 0 | 1 | 1 -> **0** (-1) |
| `--tier tier1` | PS | 3 | 3 | 3 -> **3** (0, **100%**) | 0 | 0 | 0 -> **0** (0) |
| `--tier small --client` (`reach`) | VS | 162 | 110 | 157 -> **161** (+4, **99.4%**) | 4 | 45 (+3 `def-layout`) | 5 -> **1** (-4) |
| `--tier small --client` (`reach`) | PS | 284 | 180 | 263 -> **278** (+15, **97.9%**) | 6 | 98 | 21 -> **6** (-15) |

Summary of Wave 2 closures (`B2967`–`B2969`):
- **`T005` (`B2967`)**: Added `texcoord[N]` live-prefix compaction, pack-before-prune interpolator retention, `enc=0xa` dead PS return + `CBROPTest__packed0.z` bias, and `WAVE2-REV-1` liveness soundness fixes (`Construct.cols` matrix guard, `is_array` preservation across `Other`/`Member`/`Index`, `Break`/`Continue` fallback in `parse_counted_for`).
- **`T006` (`B2968`)**: Fixed `playout` VS input defaults (`ISI.instance_color = float4(1,1,1,1)`, `VERTEXCOLOR = float3(0,0,0)`), `pl=36/69` `POSITION0.w` packed joint unpack, and multi-stream `v#` handling (`small --client` VS `abi-diff` `105 -> 4`, L2 Eq `29 -> 157`).
- **`T007` (`B2969`)**: Added `BindingMode::ByCtabName` (`--ctab-align`) with `CTAB`-name + `vs_3_0` `dcl` alignment and fail-closed poisoning of unmatched/tail `CTAB` (`c#`/`i#`/`b#`/`s#`) and `v#` slots (`tier1` `23/23` `100%` L2 Eq; `small --client` VS `161/162`, PS `278/284`).

---

## 2. Exhaustive VS Gap Taxonomy (`100%` Accounted For)

### Class A — `CTAB` Constant Ordering & Scalar Half-Pixel Tail (`100%` of VS `body-differs`: `15/15` `tier1`, `7/7` `small`)
Across all `22/22` `body-differs` VS targets, `CTAB` has `same_set=True` and `same_sizes=True` (`/Zpr` already emits `4`-reg `fView` and `3`-reg `fSbNullWorldMatrix`):
1. **Preamble-first `fScreenHalfPixelOffset`** (`direct3d9.rs:512-524`, `program.rs:245`, `bridge.rs:75-132`): `ensure_half_pixel_global` appends `fScreenHalfPixelOffset` after `collect_order_body`, whereas `root.spkg` declares it as the first 1-reg constant right after `c0` (`6/15` `tier1`, `4/6` `small`).
2. **`__<tex>__invsize` ordering** (`direct3d9.rs:519-522, 598-602`): `in_declaration_order` sorts `Owner::Texture` behind all `Owner::ConstantBuffer`s, shifting `__tMatrixMap__invsize` / `__tMatrixPFMap__invsize` past `CBMotionBlur` / `CBMaterial` (`9/15` `tier1`).
3. **Post-order vs pre-order / object-order collection** (`program.rs:231, 338-360`): `0054_vs`/`0127_vs` (`2/6` `small`) declare callee `fGUIStaticColor` / `fGUIAlphaMaskRect` before caller `fGUIInvTextureSize`.
4. **Vector vs scalar half-pixel offset tail** (`bridge.rs`): `float2` offset emits `mul; mul; add` (`+1` instr) vs scalar `x -= h.x * w; y += h.y * w;` emitting `mad; mad` (`L4` identical on `0140_vs`, `1121_vs`, `tier1`).

### Class B — VS Output `abi-diff` (`kind=6`: `41` `small`, `5` `tier1`, `168` `reach`)
1. **B1 — Sub-4 `TEXCOORD#` outputs** (`bridge_pack.rs:172-223`): Across `127/127` unique original VS in `small+tier1+reach`, **0** emit a sub-mask on `dcl_texcoord* o#`; all declare `float4 __tcN : TEXCOORDN` with `0.0` tail padding. Clears **`18/41` `small`**, **`2/5` `tier1`** (`0489_vs`, `0682_vs`), and **`86/168` `reach`**.
2. **B2 — `TRadialBlurFilter` fixed `texcoord[8]`** (`bridge_pack.rs:100-119, 162-171`): `RADIAL_BLUR_OUTPUT.texcoord[8]` stays `o1..o8` instead of shrinking to live tap slots (`texcoord[0..N]`, e.g., `FSampleCount6` -> `4` slots). Clears **`22/41` `small`** (`22/168` `reach`).
3. **B3 — PS struct-member liveness over-pruning** (`bridge_liveness.rs:200-380`, `bridge_pack.rs:412-482`): Drops `O.vcolor`, `O.occlusion`, `O.uv_secondary` in `TDDMaterialStdEst*` (`~29` `reach`) and `O.texcoord1` in `1477_vs` (`TFilter:0`, cascading to missing `v1` `NORMAL0`).
4. **B4 — `encode_targets == 0xa` (`1500_vs`, `1/5` `tier1`)**: `bridge_liveness.rs:65-77` seeds `ret_demand = MASK_ALL` even though `__ddon_encode_0a` ignores `__impl_*`'s return struct, keeping dead `o2` (`wnormal`), and misses `o0.z += CBROPTest__packed0.z`.

### Class C — VS Input `abi-diff` (`kind=1`: `1` `small`, `2` `tier1`, `51` `reach`)
1. **C1 — Unbound `INSTANCING_INPUT::instance_color` / `VERTEXCOLOR` defaults** (`bridge_input.rs:245, 519-536`): `(INSTANCING_INPUT)0` zeros `instance_color` and DCEs `I.vcolor`/`I.valpha` across `~32` `reach` VS (`pl=2,4,11,12,20,31`). Must default `ISI.instance_color = float4(1,1,1,1)` and `VERTEXCOLOR = float3(0,0,0)`.
2. **C2 — `POSITION0.w` packed joint (`pl=36, 69`, `1091_vs`, `2/2` `tier1`)** (`bridge_input.rs:40-88, 416-484`): Packs `position.xyz` + `joints[0]` into `v0` (`float4 POSITION0`) with `floor(v0.w * 32768.0)`.
3. **C3 — Multi-stream `v#` register numbering (`pl=13, 14`, `4` `reach` targets)**: Identical semantic set (`POSITION0..TEXCOORD2`), ordered by stream/first-use in `fxc 9.29` vs struct declaration in `fxc 10.1`.

---

## 3. Exhaustive PS Gap Taxonomy (`100%` Accounted For)

### Class A — `CTAB` `cN`/`sN` Register Shift (`132/134` `small` & `134/151` `reach` non-ABI L2 divergences)
Remapping `cN`/`sN` by CTAB name yields **`77` identical bodies** (`TGUI:0/1/2`, `2908_ps`), **`52` `YCCA_SRGB` `pow`->`log/mul/exp` equivalents**, **`3` `TSky` sched diffs**, and **`2` `/Od` pairs** (`1833_ps`, `2210_ps`). Root cause: `direct3d9.rs:512-524` sorts by `(global.owner, first_read_rank, global.offset)` instead of **`.mfx` object index `(global.owner, global.object, global.offset)`**.

### Class B — PS `abi-diff` (`47` `small`, `63` `reach`)
1. **B1 (`32` `small`, `32` `reach` — `TRadialBlurFilter:0/1`):** Reserve live prefix length for `texcoord[N]` so `occlusion` packs at `TEXCOORD{N}` instead of `TEXCOORD8` (`bridge_pack.rs:112-119`).
2. **B2 (`9` `small`, `10` `reach` — `TGUI:0`, `TImagePlaneFilter:0`, `1721_ps`):** `collect_ps_struct_interpolators` (`bridge_pack.rs:284-300`) prunes dead fields before `InterpPlan` packing, shifting live twins `.zw -> .xy`.
3. **B3 (`0` `small`, `11` `reach` — `TDDMaterial*` dissolve):** **`bridge_liveness.rs:14` `const INTRINSIC_CLIP: u16 = 13;` is off-by-one** (`expression.rs:208` uses `id - 1`, so `13` = `"clamp"` and **`"clip"` = `14`**!). Drops `clip()` -> `I.vcolor` -> `tAlbedoMap`.
4. **B4 (`6` `small`, `6` `reach` — `TDevelop:0`, `TAppCubeMapFilter:1`, `TSky:1..3`):** Unbound textures (`States::crc == 0`) emit sampler reads instead of `float4(tex.values[0..4])` (`flat.rs:111`).
5. **B5 (`0` `small`, `4` `reach` — `TDDMaterial*` pass-2 MRT):** `float2 __svpos_zw : COLOR0` emitted as bare param before struct (`v4`/`v5`) instead of **first field inside `__BRIDGE_PS_*`** (`v0`).

### Class C — Genuine PS Math / Bridge Gaps (`2` `small`, `17` `reach` non-ABI)
1. **C1 (`15` `reach` + all `VFACE` materials):** `bridge.rs:463-464` emits `bool isfrontface : VFACE` (`cmp 1,-1` + inverted sign) instead of `float __vface_arg : VFACE` + `bool arg = (__vface_arg < 0.0);`.
2. **C2 (`2` `small`, `2` `reach` — `1890_ps`, `3017_ps`):** Add `PC_DECODE_MODES` **`0x0a` (`DEPTH24`)**: `dot(s.xyz, float3(1.0, 1.0/255.0, 1.0/65025.0))`.
3. **C3 (`0` `small`/`reach` hit, `7/14` unverified slots):** Remaining `encode_targets` `{1,2,3,7,8,11,13}` at `this+134166` in `sub_12E4D50` (`02030004.expanded.pe.i64`), plus remaining `5` unobserved `PC_DECODE_MODES` (`0x1, 0x9, 0xf, 0x14, 0x18`).

---

## 4. `.spkg` Replacement Workflow, `shader_reverse`, GUI Integration & Tech Debt

1. **HLSL Replacement Loop (`ddon-cli` + `ddon-gui`):** Users currently lack `shader compile` / `shader replace --hlsl` (compile edited `.hlsl` with original `CTAB.flags`, run automatic L1 ABI + L2 semantic + L3 canonical gate, patch `.spkg`).
2. **`shader_reverse` Phase-2 Scoring (`Top-1 = 0.7989`, `Top-3 = 0.9374`):** `match_pass.rs` scores `max_res`/`max_ctab` unions (diluting `6` `TFilter`/`TBloomFilter` passes vs smaller passes) and merges VS+PS `CTAB`, leaving `encode_target_hints` and SM3 opcode/semantic flags (`vPos`, `vFace`, `COLOR0`, sampler dims) unscored.
3. **GUI 3D Viewer & Inspector Integration (`ddon-gui` / `ddon-render`):** Zero GUI references to `decompile_with_effect`, `shader_reverse`, or `shader_reach` today:
   - `.spkg` Inspector (`handlers/shader.rs:166,382`) uses bare `hlsl::decompile` even when `.mfx` is cached and displays no `shader_reverse` candidate techniques/passes.
   - 3D Viewer `NativeSpkg` (`handlers/shader_diag.rs:221-275`) calls `resolve_spkg_binding` (empty texture formats -> `texture_crc = 0`), hardcodes `encode_targets: 0` & `weights: 0`, omits `fScreenHalfPixelOffset` zeroing (`spkg_binding.rs`), and lacks jump-to-`.spkg`-program links.
4. **Decompiler & Hygiene Cleanups:** `annot.rs:323-327` trailing-`\` Phase-2 line-splice sanitization; optional `mul(v, M)` idiom recovery; `conformance/shader/mod.rs` (`795/800`) & `shader_reach.rs` (`785/800`) file splits; `ddon-deflate`/`ddon-schema-derive` unused `workspace-hack` warnings; `.agents/` hook polish from Spec `043` `retrospective.md`.
