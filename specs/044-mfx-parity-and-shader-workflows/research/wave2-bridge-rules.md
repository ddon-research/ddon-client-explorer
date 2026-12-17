# Wave 2 Bridge Rules (`T005`, `T006`)

Measured against `D:\DDON_02030004\nativePC\{usershader\DDOShaderPackage.mfx, sa\DX9\root\sc\DX9\root.spkg}` with `ddon-client-explorer` and `fxc.exe` (`10.0.26100.0`, `/dumpbin` and `shader programs --proven`).

---

## 1. `enc=0xa` (`FOutputEncodeDepth24`) Depth Bias + Dead PS Return (`T005`)

- **Observed VS bytecode (`0012_vs`, `0024_vs`, `0030_vs`, `0047_vs`, `0062_vs`, `1500_vs`):**
  Every VS with `has_depth24(encode_targets)` (any nibble `== 0xa`) emits:
  ```asm
  mad o0.x, cHP.x, -r0.w, r0.x
  mad o0.y, cHP.y, r0.w, r0.y
  add o0.z, r0.z, cROP.z      ; CBROPTest__packed0.z = fDepthBias (non-homogeneous, NO * o0.w)
  mov o0.w, r0.w
  mov o1.xy, r0.zwzw          ; COLOR0 captures un-biased r0.zw BEFORE fDepthBias and half-pixel
  ```
- **Trigger & ordering in `bridge.rs` (`emit_struct_vs_wrapper` & `emit_nonstruct_vs_wrapper`):**
  - Trigger: `has_depth24(bridge.head.encode_targets)` (i.e. `(0..8).any(|rt| encode_mode(encode_targets, rt) == 0xa)`).
  - Sequence when `has_depth24` is true (and VS outputs position):
    1. `__out.__svpos_zw = __out.__pos.zw;` (when `needs_color0`, **before** depth bias!)
    2. `let depth_bias = resolve_cbuffer_scalar(effect, "fDepthBias", globals);` -> `__out.__pos.z += {depth_bias};`
    3. `emit_half_pixel_adjust(out, "__out.__pos", hp_x, hp_y);`
  - Emitting `fDepthBias` before `emit_half_pixel_adjust` causes `fxc` to assign `CBROPTest__packed0` (`c8`) ahead of `fScreenHalfPixelOffset` (`c9`) after body constants, matching `1500_vs` (`c1..c4 fViewProj, c5..c7 fWorld, c8 CBROPTest__packed0, c9 fScreenHalfPixelOffset`).
- **Dead PS return (`bridge_liveness.rs:65-92`):**
  - Pass `encode_targets: u32` into `analyze_pixel_inputs`.
  - When `body.ret` is non-struct (`struct_slot(&body.ret).is_none()`): let `rt = color_rt_index(&body.ret).unwrap_or(body.ret.sindex)`; seed `ret_demand.insert(None, MASK_ALL)` **only if** `!matches!(encode_mode(encode_targets, rt), 0xa | 0xd)`.
  - When `body.ret` is a struct (`struct_slot(&body.ret) == Some(slot)`): seed `ret_demand.insert(Some(m), MASK_ALL)` **only** for members whose `color_rt_index(m)` does not resolve to `0xa | 0xd` (and do **not** insert `None -> MASK_ALL` when `struct_slot` is `Some`, otherwise `lvalue_demand` treats every member as demanded).
  - For `out` color params (`void` return): skip `out_demands` insertion when `color_rt_index(arg)` maps to `0xa | 0xd`.
  - Note: `clip`/`discard` (`INTRINSIC_CLIP = 14`, `Statement::Discard`) still seeds liveness independently, so `1704_ps`/`1722_ps` (`enc=0xa` + `FDissolveTexture`/`FAppClip`) retain inputs reaching `clip`, while `1983_ps` (`TMaterialNull:0`, no `clip`) drops `I.wnormal` and `1500_vs` drops `o2`.

---

## 2. `TRadialBlurFilter` `texcoord[N]` Prefix Compaction (`T005`)

- **Observed VS/PS pairs (`0412_vs`/`2071_ps` `FSampleCount6`, `1088_vs`/`2608_ps` `FSampleCount2` + `FRadialFilterMaskDisable`):**
  - `RADIAL_BLUR_OUTPUT` (`texcoord[8]`, `occlusion`) and `PS_RadialBlurFilter(position, occlusion, texcoord[8])` are the only `[N] : TexCoord` array interpolators in `DDOShaderPackage.mfx`.
  - `PS_RadialBlurFilter` aliases `float4 tc[8] = texcoord;`, reads `tc[FSampleCount() / 2][...]` for `FRadialFilterMask(maskuv)` (dead when `FRadialFilterMaskDisable` is bound), and `[unroll] for (int i = 0; i < FSampleCount(); i++)` reads `tc[i / 2][...]`.
  - Original DX9 allocates `N = max_live_elem + 1` contiguous `TEXCOORD` slots (`0..N`) and packs `occlusion` right after at `TEXCOORD{N}` (e.g. `FSampleCount6` + `FRadialFilterMask` -> `N = 4`, `occlusion` at `v4.x`/`o5`; `FSampleCount2` + `FRadialFilterMaskDisable` -> `N = 1`, `occlusion` at `v1.x`/`o2`).
- **General AST rule (no hardcoding by shader/function name):**
  1. In `bridge_liveness_expr.rs`, recognize array-indexing `Sequence::Operator { operator: 91 /* '[' */, .. }` on a local/member (`ExprNode::Index { base, index }`) rather than collapsing to `ExprNode::Other`.
  2. In `bridge_liveness.rs`, add a small pure constant-integer evaluator `eval_const_int(&ExprNode / &Expression, &const_env)` supporting immediates, `const_env` loop induction variables, arithmetic (`+ - * / % < <= > >=`), and single-`return` constant helper functions (`FSampleCount*()`).
  3. In `backward_for`, when a counted loop has constant integer bounds `lo..hi` (`hi - lo <= 64`, simple `++`/`+= 1`), unroll `(lo..hi).rev()` with `const_env[idx] = val` so `tc[i / 2]` demands exact `Some(elem_idx)` entries in `VarDemand` (falling back to `None -> MASK_ALL` if an index is non-constant).
  4. In `bridge_pack.rs` / `bridge.rs`:
     - Compute `live_elements = max_live_elem + 1` (0 if no element live; `decl_elements` if `None` mask is set) for array `InterpField`s (`elements` = `live_elements`, `decl_elements` = full declared size).
     - `InterpPlan::build` reserves `arr.elements` (= `live_elements`) registers (`start_reg..start_reg + live_elements`), shifting trailing scalar/vector bins (`occlusion`) to `TEXCOORD{N}`.
     - `emit_vs_writes` emits `0..arr.field.elements`; PS `emit_ps_reads` initializes the local `float4 {arg_name}[{decl_elements}] = (float4[{decl_elements}])0;` (or zero-fills `elements..decl_elements`) and reads `0..arr.field.elements`.

---

## 3. Pack-Before-Prune & `TDDMaterialStdEst*` Over-Pruning (`T005`)

- **Pack-before-prune (`TGUI:0`, `TImagePlaneFilter:0`, `1477_vs`, `1721_ps`, `0098_vs`, `0283_vs`):**
  - Observed across `0050_vs`/`1744_ps` (`TexCoord0` + `TexCoord1` share `o2`/`v1`), `0642_vs`/`2257_ps` (`texcoord1` + `texcoord2` share `o1`/`v0`, while `texcoord3`'s bin is dropped), `1477_vs` (`texcoord` + `texcoord1` share `o2`, keeping `v1 NORMAL0` live!), `1721_ps` (`uv_unique` + `uv_extend` share `v4`), and `0098_vs`/`0283_vs` (`wnormal` + `occlusion` share a bin; `uv_primary` + `uv_secondary` share a bin).
  - Checked all structs in `DDOShaderPackage.mfx`: max packed bin count before pruning is `9` (`MATERIAL_OUTPUT_EX`), never exceeding `MAX_TEXCOORD_SLOTS = 10`.
  - **Exact `InterpPlan::build` / `bridge_pack.rs` rule:**
    1. For struct interpolators (`collect_struct_interpolators` / `collect_ps_struct_interpolators`), collect **all** non-position/non-VPOS fields first, each tagged with `live: bool` from `ps_usage` (array fields still use their live prefix `elements`, dropped if `0`).
    2. Pack all fields (`arrays` then `scalars` sorted by `Reverse(cols)`) into bins.
    3. Prune any `PackedBin` where **every** field has `!live` (and any `PackedArray` with `elements == 0`).
    4. Renumber surviving `arrays` and `bins` sequentially `0..next_reg`, keeping each surviving bin's internal `lane_start` / `used_cols` intact.
    5. On VS (`emit_vs_writes`): emit writes for **all** fields in surviving bins (so bin mates like `TexCoord0`, `texcoord1`, `occlusion`, `uv_secondary` stay live in VS and preserve their lanes).
    6. On PS (`emit_struct_fields` + `emit_ps_reads`): declare `vec_type(bin.used_cols)` in `__BRIDGE_PS_*`, and emit `I.<field> = ...` **only** for `live` fields so `fxc` trims dead lanes (`dcl_texcoord1 v1.zw` on `1744_ps`, `dcl_texcoord v0.zw` on `2257_ps`, `dcl_texcoord4 v4.zw` on `1721_ps`).
- **`TDDMaterialStdEst*` over-pruning (`0057_vs`, `0144_vs`, `1039_vs`, `1423_vs`):**
  - Root cause in `bridge_liveness_expr.rs` / `bridge_liveness.rs`: `Sequence::Construct` (`float4(rgb, a)`) currently lowers to `ExprNode::Other(children)`, which broadcasts `MASK_ALL` to all constructor arguments!
  - In `FFinalCombinerNoFog(mc)` (`1751_ps`, `PS_DDDeferredLighting_GBufferPassScr`), `float4 color = float4(mc.albedo * ..., mc.transparency * ...);` only has `color.w` (`mask = 0x8`) demanded by `FDissolveTexture(color.w, mc)`, while `FDeferredLightingEncodeParameter` ignores `color`. Broadcasting `MASK_ALL` across `Construct` falsely demanded `mc.albedo` -> `FAlbedoMapBlendTransparencyMap` -> `uv_primary`/`uv_secondary`/`uv_extend`.
  - **Fix:** Give `ExprNode::Construct { cols, args }` per-arg known `cols` (tracked on `ExprNode` from `Variable`/`Member`/`Subscript`/`Immediate`/`Call`/`Construct`). When `demand` has a component mask `m`, walk args across lanes `0..4`; demand only args whose lane slice intersects `m` (shifting `m >> lane_start`), falling back to demanding remaining args only if an earlier arg's `cols` is unknown.

---

## 4. `playout` Defaults & `pl=36/69` `POSITION0.w` Packed Joint (`T006`)

- **`ISI.instance_color` and `VERTEXCOLOR` unbound defaults (`bridge_input.rs:519-536`):**
  - `pl=2, 4, 11, 12, 20, 31` (`IANonSkinTBNCA`, `IANonSkinBC`, `IANonSkinTBC`, `IANonSkinBCA`, `IANonSkinTBCA`, `IANonSkinTBNC`) bind `VertexColor`/`VertexAlpha` but have no `INSTANCE_COLOR` stream. Zero-init `INSTANCING_INPUT ISI = (INSTANCING_INPUT)0;` killed `O.vcolor = ... * ISI.instance_color` (`0098_vs`, `0283_vs`, `0031_vs`, etc.).
    -> Add `"INSTANCE_COLOR" => Some("float4(1.0, 1.0, 1.0, 1.0)")` to `unbound_input_default`.
  - `pl=13, 14` (`0329_vs`, `1191_vs`, `0259_vs`, `0480_vs`) have `IAInstancingColor` (`INSTANCE_COLOR`) and no `VertexColor` element; all four emit `mul o1, c0.zzzw, v#` (`c0.zzzw = (0, 0, 0, 1)`), proving unbound `VERTEXCOLOR` defaults to **`float3(0.0, 0.0, 0.0)`** (and `float4(0.0, 0.0, 0.0, 1.0)` if `cols == 4`), while `VERTEXALPHA` remains `1.0`.
- **`pl=36/69` `POSITION0.w` packed joint (`1091_vs` vs `0706_vs`):**
  - Scan of all `InputLayout` objects in `DDOShaderPackage.mfx`: the 6 layouts with `Position (format=5 S16N, count=3, offset=0)` immediately followed by `Joint (format=3 S16, count=1, offset=6)` are `IASkinBridge1wt` (`pl=69`), `IASkinTB1wt` (`pl=36`), `IASkinTBN1wt`, `IASkinTBC1wt`, `IASkinTBNLA1wt`, `IASkinVelocytyEdge`.
  - Because D3D9 has no `SHORT3N`, D3D9 packs both into one `D3DDECLTYPE_SHORT4N` (`v0` `float4 : POSITION0`): `position = __in.__v0.xyz;` and `joints[0] = floor(__in.__v0.w * 32768.0);` (verified in `1091_vs`: `mul r1.x, c0.z, v0.w; frc r1.y, r1.x; add r1.x, -r1.y, r1.x` with `c0.z = 32768`).
  - **Rule in `bridge_input.rs`:** In `allocate_slices`, allow merging `Format::S16` (`HwKind::Short`) when `last.stream == stream && last.kind == HwKind::ShortN && last.end_offset == cur_offset && last.used_lanes + remaining <= 4`, assigning `DecodeKind::ShortNToInt` (`floor({expr} * 32768.0)`). Keep `Format::U16` (`U16Bias`) separate so `IASkinBridge2wt` etc. are unaffected.

---

## 5. Multi-Stream `v#` Register Ordering (`pl=13, 14`) (`T006`)

- **Measured in `root.spkg`:**
  - `pl=13` (`IANonSkinTB` stream 0 + `IAInstancingColor` stream 3) is split in `root.spkg` itself: `0329_vs`, `0785_vs`, `1057_vs`, `1626_vs` (`4` programs) assign `v0..v2/v3` to stream 0 (`POSITION0..`) and `v3..v6/v4..v7` to stream 3 (`TEXCOORD0..3`), matching `bridge_input.rs`; meanwhile `1191_vs` (`pl=13`) and `0259_vs`, `0480_vs` (`pl=14`, `IANonSkinB` + `IAInstancingColor`) assign `v0..v3` to stream 3 and `v4..v6` to stream 0.
  - It is **not** `fxc` first-use order (`0259_vs` uses `v6 TANGENT0` before `v3 INSTANCE_COLOR` and `v4 POSITION0`, yet keeps stream 3 in `v0..v3` and stream 0 in `v4..v6`), and **not** a uniform stream-order difference (`0329_vs` and `1191_vs` share `pl=13` and `VS_MaterialStdEst`).
  - `fxc 10.0` assigns `v#` in `__BRIDGE_VS_IN` field declaration order, and D3D9 binds vertex streams to `vs_3_0` `v#` inputs by semantic `(Usage, UsageIndex)` (`usage_token`), not `v#` register number.
- **Rule:** Keep `bridge_input.rs` stream order (`stream 0..3`, which already matches `0329_vs`/`0785_vs`/`1057_vs`/`1626_vs`/`1039_vs`/`1423_vs`), and handle multi-stream `v#` register permutation in `sm3::canonical` (`compare_abi` matching `vs_3_0` input `dcl` `kind == 1` by `usage_token` rather than `reg`, or reporting `v#` permutation separately) and `sm3::eval` (`T007`, binding VS `v#` inputs by semantic `usage_token`).
