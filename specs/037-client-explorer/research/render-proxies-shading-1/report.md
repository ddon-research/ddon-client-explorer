# Render Proxies, 3D Shading Upgrade, and Stage Instancing Research

## 1. Why Shadow Proxies & Helper Meshes Appear in Renders

### 1.1 Client Runtime Draw Gates (IDA + `D:\ddon-data-s2\docs`)

From IDA (`C:/ddon-dwarf-reconstructor-rust/target/ida/render-proxies-shading-1/DDOORBIS.elf.i64`, `metapc` 64-bit, base `0x0`) and `rModel.h` / `rMaterial.h` / `cUnit.h` / `uBaseModel.h`:

1. **Unit-level `cUnit::mDrawMode` gate (`sUnit::draw`, `0x12aab40`)**:
   - Before invoking `cUnit::draw` (vtable slot 12), `sUnit::draw` checks:
     - `(*((_DWORD *)unit + 4) & 0x4807) == 0x4802` (`mBeFlag` / visibility flags)
     - `(pdraw->mContext.drawmode & unit->mDrawMode) != 0`
     - `(unit->mDrawView & view_bit) != 0` and `(~mGroupDrawFlag & unit->mUnitGroup) == 0`
   - `uBaseModel::uBaseModel` (`0xe66030`) initializes `this->mDrawMode = 7` (`MODE_DEFAULT | MODE_REFLECTION | MODE_SHADOW0_RECV`, per `nDraw::DRAW_MODE` in DWARF: `MODE_DEFAULT = 0x1`, `MODE_REFLECTION = 0x2`, `MODE_SHADOW0_RECV = 0x4`, `MODE_SHADOW0_CAST = 0x8`, `MODE_SHADOW1_CAST = 0x200`, `MODE_STATIC_SHADOW = 0x2000`, etc.).
   - An `rScheduler` (`.sdl`) track can override `mDrawMode` per unit. In `st0200` (`lb000_m00.sdl`), the 9 shadow proxy units `lb000_shadow00` through `lb000_shadow08` explicitly set **`mDrawMode = 8200` (`0x2008 = MODE_STATIC_SHADOW | MODE_SHADOW0_CAST`)**—clearing `MODE_DEFAULT` (`0x1`). Because `ddon-client/src/deps/stage.rs::scheduler` only reads `TrackType::Resource` tracks and discards `mDrawMode`, `ddon-export::stage::plan` places all 9 shadow-caster proxy models into `Layer::Scenery`!

2. **Primitive-level `PRIMITIVE_INFO::disp` & `parts_no` gates (`uBaseModel::drawModel` `0xe6b910`, `uModel::drawModel` `0xf2c730`, `uBaseModel::cullingCommandCache` `0xe6c710`)**:
   - Inside the primitive loop, a primitive (`rModel::PRIMITIVE_INFO`) is drawn only if **all four** conditions hold:
     1. `mPartsDisp[parts_no >> 5] & (1 << (parts_no & 31))` (`mPartsDisp` defaults to all-ones in `uBaseModel::uBaseModel`)
     2. **`(v23 & 1) != 0`** — i.e., `PRIMITIVE_INFO::disp == true` (`disp:1` at `+0x8` bit 0)
     3. `(lod_level & primitive.lod) != 0` (at close range, `LOD_HIGH = 1`)
     4. `(primitive.draw_mode & pdraw->mContext.drawmode) != 0` (after optional `^= 0x208` when `mbFilpShadowCast` is set, which preserves bit 0 `MODE_DEFAULT`)
   - Currently `crates/ddon-export/src/model/export.rs::hidden()` checks **only** `primitive.draw_mode & MODE_DEFAULT == 0` and `primitive.lod & FIRST_LOD == 0`. It **misses `primitive.disp == false`**.

3. **Material-level gates (`nDraw::Material::setDrawState` `0x1168a30`, `rModel::initMaterial` `0x11d8470`, `nDraw::MaterialNull` `0x116b060`–`0x116b3d0`)**:
   - `nDraw::Material::setDrawState` calls `getBaseColor` (vtable slot 10) and returns `0` passes immediately if `baseColor.a < 0.001f`.
   - When `drawpass` is `PASS_SOLID` (`12`) or `PASS_ALPHA_MASK` (`13`), `setDrawState` draws in the default pass; passes outside normal scene color rendering (or blend states with zero RGB color-write mask in `nDraw::BLEND_DESC::wmask[0]`) would not produce visible color.
   - `rModel::initMaterial` falls back to `sShader2::mpNullMaterial` (`nDraw::MaterialNull`, DTI `139777156` = `0x0854e3c4`, technique `TMaterialNull` `0x4AF70B19`) when a material name is absent from `.mrl`, and artists also author helper/collision/shadow-proxy materials directly using `dti = 0x0854e3c4` (`TMaterialNull`, e.g., `CollisionEff_tree_`, `CollisionEff_soil_nogunhit_nophyhit_shadowjudge_`, `CollisionPl_auto_`). In `DDOShaderPackage.mfx`, `TMaterialNull`'s `PS_MaterialNull` is a diagnostic grey-and-black 16x16 UV checkerboard shader (`VS_MaterialNull` + `PS_MaterialNull`), with no textures (`textures: []`). Note that `MaterialNull` sets `mDrawPass = 12 (PASS_SOLID)`, `bsstate = BSSolid`, `dsstate = DSZTestWrite` — so it is **not** filtered by `draw_pass` or `wmask` alone!

### 1.2 Measurements on `st0100` (Lestania) and `st0200` (White Dragon Temple)

Commands run against `D:\DDON_02030004\nativePC` using `target/release/ddon-client-explorer.exe` and Python inspection scripts under `specs/037-client-explorer/research/scripts/render-proxies-shading-1/`:

- `ddon-client-explorer.exe stage export 100 --client D:\DDON_02030004\nativePC --out st0100_export`
- `ddon-client-explorer.exe stage export 200 --client D:\DDON_02030004\nativePC --out st0200_export`
- `ddon-client-explorer.exe export --to json --out mfx_out D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx`
- `ddon-client-explorer.exe export --to json --out st0200_sdl D:\DDON_02030004\nativePC\rom\stage\st0200\st0200\scr\lb\lb000\sdl\`
- `python inspect_stage.py` (cross-referencing `.ddon.json`, `.gltf`, and `DDOShaderPackage.mfx.json` `wmask[0]`)

Results:

| Metric | `st0100` (Lestania, `om` + root sched) | `st0200` (White Dragon Temple) |
|---|---:|---:|
| Exported model sidecars | 520 | 169 |
| Total primitives | 2,109 | 4,577 |
| Exported with scene node (currently drawn) | 1,438 | 4,499 |
| Hidden (`lower_lod`) | 557 | 47 |
| Hidden (`not_in_default_pass`) | 114 | 31 |
| `disp == false` among currently drawn | 0 | 0 |
| Zero RGB `wmask[0]` among currently drawn | 0 | 0 |
| `baseColorFactor.a < 0.001` among currently drawn | 0 | 0 |
| `TMaterialNull` (`0x0854e3c4`) among currently drawn | **0** (all 60 `TMaterialNull` mats had `draw_mode & 1 == 0`) | **328 primitives** (20 materials, all `CollisionEff_tree_` on `lb000_00_shadow00..08`) |
| Scheduler units with `mDrawMode & MODE_DEFAULT == 0` | 0 in sampled `st0100_00..02` `.sdl`s | **9 units** (`lb000_shadow00`..`lb000_shadow08`, all `mDrawMode = 8200 = 0x2008`) |

Detailed observations:
- In **`st0100`**, all 60 `TMaterialNull` helper materials (e.g., `CollisionEff_*`, `CollisionPl_*`) inside `om` models already had `PRIMITIVE_INFO::draw_mode & 1 == 0` (values like `0xe6c8`, `0xe4c1`, `0x1020`), so `export::hidden()` caught them as `NotInDefaultPass`.
- In **`st0200`**, `om` models (`om500010`, `om500200`, `om500340`) also had `CollisionEff_*` / `CollisionPl_*` hidden by `draw_mode & 1 == 0` (`0xe6c8`), **but** the 9 scenery shadow-caster models `scr\lb\lb000\model\lb000_00_shadow00`..`08` had `PRIMITIVE_INFO::draw_mode = 0xffff` inside `.mod` and **`mDrawMode = 8200` (`0x2008 = MODE_STATIC_SHADOW | MODE_SHADOW0_CAST`)** in `lb000_m00.sdl`, plus `CollisionEff_tree_` (`nDraw::MaterialNull` / `TMaterialNull`). Notice `lb000_00_shadow05.mod` even mixes a valid foliage material (`SCR004_Albed_NUKI_BCoff__ivy00`) with `CollisionEff_tree_`, while the scheduler unit `lb000_shadow05` hides the entire unit from `MODE_DEFAULT` via `mDrawMode = 0x2008`!
- In `DDOShaderPackage.mfx.json`, 30+ `OT_BLEND` states exist with `wmask[0]` omitting RGB (`BSNoWrite`, `BSAWrite`, `BSShadowRecvZPass`, `BSMRTWrite*`, etc.) and non-color techniques (`TShadowCast`, `TShadowReceive`, `TDDMaterialWaterDepth`, etc.), even though none slipped into `st0100`/`st0200`'s visible primitives.

### 1.3 Where Filtering Belongs (`ddon-client` + `ddon-export` + `ddon-render` + `ddon-gui`)

1. **`ddon-export/src/model/export.rs` & `sidecar.rs`** (preserves sidecar round-trip 100%):
   - Add `Hidden::NotDisplayed` (`#[serde(rename_all = "snake_case")]`) for `!primitive.disp` in `export::hidden()`. Because `map.stored` already stores raw `vertices`/`indices` for any `map.hidden.is_some()` and keeps the mesh un-noded in glTF, round-trip import (`crates/ddon-export/src/model/import.rs`) continues to work identically.
   - Do **not** drop `TMaterialNull` or `wmask == 0` primitives out of `ddon-export`'s `.gltf` scene if `disp && (draw_mode & 1 != 0) && (lod & 1 != 0)` unless marked, because `model export` / `model import` conformance expects `MODE_DEFAULT` + `FIRST_LOD` semantics, and a primitive's material could be edited in Blender. Instead, expose/tag helper state or filter in `ddon-render` / `ddon-gui`!
2. **`ddon-client/src/deps.rs`, `deps/stage.rs`, and `ddon-export/src/stage.rs`** (fixes `lb000_00_shadow00..08`!):
   - Extract `mDrawMode` (`u32`, default `7` per `uBaseModel::uBaseModel` `0xe66030`) on `Edge::SchedulerUnit` (or `SchedulerUnitProps { draw_mode: u32, ... }`) when reading `rScheduler` in `ddon-client/src/deps/stage.rs::scheduler` (keep `mDrawMode` in `Edge` or a sibling metadata field so `stage_deps` conformance remains clean and `ddon-export::stage::plan` marks `draw_mode & 1 == 0` units as hidden/proxy layer or `ShadowProxy`!).
   - Better yet: add `Layer::ShadowProxy` (or `hidden_proxy: bool` on `StageFile` / `Placed`) in `ddon-export/src/stage.rs` / `ddon-gui/src/stage_scene.rs`! That keeps `lb000_00_shadow00..08` in the tree as resolved (no `not applied` regressions in `stage deps --strict`), while **defaulting `ShadowProxy` to hidden** in `Showing::default()` with a GUI layer checkbox (`shadow proxy 9`) so users can toggle and inspect shadow-caster proxy geometry on demand!
3. **`ddon-render` (`scene.rs`, `scene/build.rs`, `plan.rs`) + `ddon-gui` (`view3d.rs`)**:
   - In `ddon-render::scene::Material`, add `pub is_helper: bool` (default `false` in `Material::default()`), set `true` in `scene/build.rs` when glTF material `extras` has:
     - `ddon.states.class.named.technique == "TMaterialNull"`, **or**
     - `base_color[3] < 0.001` (`nDraw::Material::setDrawState` `0x1168a30` skips `< 0.001f`), **or**
     - `draw.blend` `wmask` has no RGB write (if exported into `BlendExtras`, e.g., `BSNoWrite`, `BSAWrite`, `BSShadowRecvZPass`).
   - Add `pub show_helpers: bool` (default `false` on `Look` or `DrawFilter`, or `DrawList::build` filter flag) and a `"Show helper / shadow proxies"` toggle in `ddon-gui/src/view3d.rs::controls` (and/or `Layer::ShadowProxy` in `objects_view.rs`).
   - Note on `draw` conformance tests (`crates/ddon-render/tests/draw.rs` & `plan.rs`): `Material::default()` has `base_color = [1.0; 4]` and `is_helper = false`, so all existing `draw` and `plan` tests remain byte-identical! (Check `alpha < 0.001` carefully: `draw.rs` tests `alphaCutoff: 1.5` and `baseColorFactor: [1,0,0,0.5]`, neither has `a < 0.001`, so all existing tests pass unmodified.)

---

## 2. 3D Shading Upgrade (`ddon-render` + `ddon-export`)

### 2.1 What `ddon-export` Already Emits vs What `ddon-render` Currently Reads

Measured across `st0100` (1,762 materials, 1,438 visible primitives) and `st0200` (1,936 materials, 4,499 visible primitives):

| glTF Feature | `ddon-export` (`model/export.rs`, `materials.rs`, `attributes.rs`) | `ddon-render` (`scene.rs`, `scene/build.rs`, `shader.wgsl`) | Frequency in `st0100` / `st0200` |
|---|---|---|---|
| `TANGENT` (`vec4<f32>`, `w` = sign) | Exported for all tangent-space layouts (`IASkinTB*`, `IANonSkinTB*`) | **Ignored** | 1,297/1,438 (`st0100`), 3,053/4,499 (`st0200`) |
| `normalTexture` (`tNormalMap`, with `tDetailNormalMap` baked) | Exported with `scale: 1.0`, `tex_coord: 0` | **Ignored** | 1,089/1,762 (`st0100`), 733/1,936 (`st0200`) |
| `KHR_materials_specular` (`specularColorFactor`, `specularTexture` alpha = `tSpecularMap.g`) | Exported from `$Globals.fSpecularColor` & `tSpecularMap` | **Ignored** | 1,702/1,762 (`st0100`), 1,916/1,936 (`st0200`) |
| `roughnessFactor` (`(2 / (n + 2))^(1/4)` from `$Globals.fShininess`) | Exported | **Ignored** | ~98% of materials |
| `emissiveTexture` (`tEmissionMap`) + `emissiveFactor` | Exported (`[1, 1, 1]`) | **Ignored** | 2/1,936 (`st0200`), common on FX/props |
| `alphaMode` / `alphaCutoff`, `KHR_texture_transform`, `COLOR_0` | Exported | Read & applied | All materials |
| `doubleSided` | Hardcoded `false` (except `collision.rs` = `true`); `rsstate` `cull_mode == 0` (`RSMeshCN`, `RSDefault`) not yet mapped | Read & applied (`PipelineKey`) | Opportunity in `materials.rs` |

Note on `ddon-export`: `crates/ddon-export/src/model/materials.rs` can optionally also map `rsstate` (`cull_mode == 0` -> `material.double_sided = true`) and serialize `wmask` into `BlendExtras` (additive to `extras`, safe for round-trip).

### 2.2 Exact Upgrade Design for `ddon-render`

1. **`Vertex` & Vertex Buffer Layout (`crates/ddon-render/src/scene.rs`, `scene/build.rs`, `plan.rs`, `gpu.rs`)**:
   - Extend `Vertex`:
     ```rust
     pub struct Vertex {
         pub position: [f32; 3],
         pub normal: [f32; 3],
         pub tangent: [f32; 4], // xyz unit tangent, w = handedness (+1/-1); [1,0,0,1] if absent
         pub uv: [f32; 2],
         pub color: [f32; 4],
     }
     ```
   - `VERTEX_BYTES`: `4 * (3 + 3 + 4 + 2 + 4) = 64` bytes (up from 48).
   - `wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 4 => Float32x4]`.
   - In `scene/build.rs::build_vertices`: read `reader.read_tangents()`, transform `xyz` by `Mat3::from_mat4(transform)` (`normalize_or(Vec3::X)`), preserve `w` sign (negate `w` if `transform.determinant() < 0.0`). Fallback if absent: `[1.0, 0.0, 0.0, 1.0]` (or derived MikkTSpace/screen-space fallback in shader when `length(tangent.xyz) < 0.5`).

2. **`Material` & Surface Bind Group (`crates/ddon-render/src/scene.rs`, `plan.rs`, `gpu.rs`, `gpu/upload.rs`)**:
   - Extend `scene::Material`:
     - `pub normal_texture: Option<Texture>` (decoded as **linear** `Rgba8Unorm`, NOT sRGB! Important: add `pub srgb: bool` or `ImageKind { ColorSrgb, DataLinear }` on `Image` / `Texture` so normal maps aren't gamma-corrupted!)
     - `pub specular_texture: Option<Texture>` (linear; green/alpha mask)
     - `pub emissive_texture: Option<Texture>` (sRGB)
     - `pub emissive_factor: [f32; 3]`
     - `pub specular_color: [f32; 3]` (default `[0.04; 3]` or `[1.0; 3]` * roughness-weighted dielectric)
     - `pub roughness: f32` (default `1.0`; convert back to Blinn-Phong exponent `n = max(2.0 / pow(roughness, 4.0) - 2.0, 1.0)` or use GGX directly!)
     - `pub is_helper: bool`
   - Expand `Surface` uniform from 64 bytes to **112 bytes** (padded to `min_uniform_buffer_offset_alignment`, e.g. 256):
     - `base_color: vec4<f32>` (16B)
     - `uv_u: vec4<f32>` (16B)
     - `uv_v: vec4<f32>` (16B)
     - `alpha: vec4<f32>` (`x`: cutoff, `y`: has_base_tex, `z`: has_normal_tex, `w`: has_spec_tex) (16B)
     - `specular: vec4<f32>` (`xyz`: specular_color, `w`: roughness) (16B)
     - `emissive: vec4<f32>` (`xyz`: emissive_factor, `w`: has_emissive_tex) (16B)
     - `normal_uv: vec4<f32>` (`xy`: normal_scale, `z`: normal_tex_coord_set / future) (16B) — or keep 96 bytes (`6 * vec4<f32>`) if `normal_scale` sits in `alpha.z` (`> 0` = scale, `0` = none)! **96 bytes (`6 * vec4`)** fits cleanly!
   - `@group(1)` bindings:
     - `0`: `uniform surface: Surface`
     - `1`: `base_texture` + `2`: `base_sampler`
     - `3`: `normal_texture` (fallback: 1x1 flat `[128, 128, 255, 255]`) + `4`: `normal_sampler`
     - `5`: `specular_texture` (fallback: 1x1 `[255, 255, 255, 255]`) + `6`: `specular_sampler`
     - `7`: `emissive_texture` (fallback: 1x1 white) + `8`: `emissive_sampler`

3. **Shading Modes (`crates/ddon-render/src/plan.rs` & `shader.wgsl`)**:
   - Expand `pub enum Shading`:
     - `Unlit` (`w = 2.0`): `base_color * vertex_color * albedo + emissive` (no lighting, great for inspecting raw textures)
     - `Lit` (`w = 0.0`, default): **preserve exact current `AMBIENT (0.35) + KEY (0.75) * max(dot(N, L), 0.0)` formula** so all existing `draw` conformance tests (`vertex_colours`, `a_base_colour_texture`, `blended`) remain **100% pixel-identical**!
     - `Shaded` (`w = 3.0`): full upgrade:
       1. Tangent-space normal map perturbation: reconstruct `TBN` from `normalize(in.normal)`, `normalize(in.tangent.xyz)` (orthogonalized via Gram-Schmidt: `T = normalize(T - N * dot(N, T))`), `B = cross(N, T) * in.tangent.w`; sample `normal_texture`, `n_ts = tex.xyz * 2.0 - 1.0`, `N = normalize(T * n_ts.x + B * n_ts.y + N * n_ts.z)`.
       2. Hemisphere ambient: `mix(GROUND_COLOR, SKY_COLOR, N.y * 0.5 + 0.5) * 0.40` (e.g. cool sky `[0.55, 0.65, 0.85]` / warm ground `[0.25, 0.22, 0.18]`).
       3. Key light diffuse + Blinn-Phong / GGX specular:
          - View vector `V = normalize(frame.camera_pos.xyz - in.world_pos)` (add `camera_pos: vec4<f32>` to `Frame` uniform — `96` bytes total!).
          - `H = normalize(L + V)`; Blinn-Phong `n = clamp(2.0 / pow(max(roughness, 0.04), 4.0) - 2.0, 1.0, 512.0)` (inverting `materials::roughness`), `spec = pow(max(dot(N, H), 0.0), n) * spec_color * spec_tex.a * (n + 8.0) / 25.1327` (energy-normalized).
       4. Emissive addition: `+ surface.emissive.rgb * emissive_tex.rgb`.
     - `Normals` (`w = 1.0`): world-space (or normal-mapped when normal texture is present) `(N * 0.5 + 0.5, 1.0)`.
   - In `ddon-gui/src/view3d.rs::controls`, replace the single `"Normal shading"` checkbox with a 4-way combo/segmented toggle (`Unlit | Lit | Shaded | Normals`, defaulting to `Shaded` in interactive GUI while `Look::default()` stays `Shading::Lit` for CLI/conformance compatibility, or keep `Lit` default and add `Shaded`).

---

## 3. Stage 3D Rendering Optimizations & Optional Layout Data Loading (`STAGE-INSTANCING-1`)

### 3.1 Current Bottlenecks in `ddon-gui` & `ddon-render`

Inspecting `crates/ddon-gui/src/{stage_scene.rs, state/game.rs, objects_view.rs, view3d.rs}` and `crates/ddon-render/src/{plan.rs, plan/batches.rs, gpu/frame.rs, gpu/upload.rs}` reveals 5 concrete bottlenecks:

1. **No GPU instancing (`stage_scene::combine` `stage_scene.rs:469-555`)**: Every `Placed` instance clones `part.draws` and transforms every `Vertex.position` and `Vertex.normal` on the CPU into one huge flat `Scene`. Repeating props/trees/rocks across 2,972 placements in `st0100` duplicate all vertex/index/material memory on CPU and GPU.
2. **Full CPU re-combine + full GPU re-upload on every Layer/Layout toggle**: `state/game.rs::show_layer` (line 578) and `show_layout` (line 593) set `stage.combine = CombineState::Immediate`, re-running `stage_scene::combine` and causing `Viewport::prepare` (`view3d.rs:139`) to drop `self.uploaded` and re-upload every texture and vertex buffer!
3. **Zero frustum culling**: `DrawList::build` (`plan.rs:581`) emits every `MeshSlice` unconditionally every frame regardless of camera frustum.
4. **Full RGBA8 + PNG round-trip for textures**: `ddon-export/src/model/textures.rs` decodes `.tex` BCn -> RGBA -> encodes PNG -> `ddon-gui/src/model3d.rs` decodes PNG -> RGBA -> `ddon-gui/src/stage_scene/images.rs` halves >1024px images on CPU -> `ddon-render/src/gpu/upload.rs` computes mipmaps on CPU and uploads uncompressed `Rgba8UnormSrgb`. From our `st0100` 123-texture sample, **63.4%** (78/123) are native `BC1_UNORM_SRGB` (58) and `BC3_UNORM_SRGB` (20) that can pass straight through to `wgpu::TextureFormat::Bc*` with their stored mip chains!
5. **Eager all-layout parsing & loading (`stage_tree` -> `stage::plan` -> `Showing::default()`)**: On `st0100`, `stage_tree` eagerly parses all **1,665** layout files (46,395 tree nodes, 519 unique `om_model`s), and `Showing::default()` enables `Layer::Objects` at once, queueing all 519 object models immediately alongside scenery.

### 3.2 Exact Non-Overlapping Implementation Cuts

#### Cut A (`ddon-render`: GPU Instancing, Per-Instance Frustum Culling, Visibility Masks, & BCn Upload)
Owned files in `crates/ddon-render/`:
- `src/scene.rs`, `src/scene/build.rs`:
  - Add `ImageData` enum (`Rgba8 { width, height, pixels }` vs `Compressed { width, height, format: CompressedFormat, mips: Vec<Vec<u8>> }` for `Bc1`/`Bc2`/`Bc3`/`Bc5`/`Bc7` sRGB/unorm) while keeping `Image` alias/compat for `Renderer::draw` readback.
  - Add optional `pub struct Instance { pub model: [f32; 16], pub bounds: Option<Bounds>, pub group: u32 }` and `pub struct InstancedScene { pub prototypes: Vec<Scene>, pub instances: Vec<PrototypeInstance> }` (or `Draw::instances` / `Scene::instances` — keeping `Scene` single-instance compatible so all `ddon-render` tests stay intact!).
- `src/plan.rs`, `src/plan/batches.rs`:
  - Each prototype `MeshSlice` keeps its local `Bounds` and `prototype: usize`.
  - Add `InstanceBuffer` / `CullInput { view_projection: Mat4, visible_groups: u64 }` (a 64-bit bitmask of layers + layouts, or `visible_flags: &[bool]`!).
  - **Per-instance frustum culling**: Extract the 6 frustum planes from `view_projection` (`Gribb-Hartmann` for reversed-Z DX/wgpu clip space: `z in [0, w]`, `x,y in [-w, w]`), test each instance's world-space AABB/sphere (`Bounds::transformed(model)`), and pack surviving `InstanceData` (`model_mat: mat4x4<f32>`, `normal_mat: mat3x4<f32>` or 3×`vec4`) grouped by `prototype` into an instance vertex buffer (`VertexStepMode::Instance`) with `(first_instance..first_instance + instance_count)`!
- `src/shader.wgsl`, `src/gpu.rs`, `src/gpu/frame.rs`, `src/gpu/upload.rs`:
  - Bind vertex buffer slot `1` with `VertexStepMode::Instance` (`@location(5..8) model_0..3: vec4<f32>`, or storage buffer indexed by `@builtin(instance_index)` — `VertexStepMode::Instance` works everywhere in wgpu without storage-in-vertex adapter limits!). For non-instanced `Scene`, bind a shared 1-element identity instance buffer so the same pipeline serves both!
  - `pass.draw_indexed(step.first_index..step.first_index + step.index_count, step.base_vertex, step.first_instance..step.end_instance)`.
  - In `Renderer::with_adapter` (`gpu.rs:73`): request `wgpu::Features::TEXTURE_COMPRESSION_BC` when supported by `adapter.features()`; in `gpu/upload.rs::texture`, upload `Compressed` mip levels directly via `write_texture` when `device.features().contains(TEXTURE_COMPRESSION_BC)`, else decode fallback.

#### Cut B (`ddon-export` + `ddon-client`: Optional/Lazy Stage Layout Loading & `mDrawMode` Filtering)
Owned files in `crates/ddon-client/` and `crates/ddon-export/`:
- `crates/ddon-client/src/deps.rs`, `crates/ddon-client/src/deps/stage.rs`, `crates/ddon-client/src/index/stage_tree.rs`:
  - Add `pub fn stage_tree_with_options(..., include_layouts: bool)` (keeping `stage_tree(...)` defaulting to `true` for CLI/conformance). When `include_layouts == false`, skip `layouts(index, own)` + `object_table(&resolver)` so selecting a stage plans scenery + collision in milliseconds with zero layout-archive I/O!
  - Expose `pub fn resolve_stage_layouts(archives, native, effect, tree: &mut StageTree)` to populate `Edge::LayoutFile` nodes lazily when the user enables `Layer::Objects` / `Layer::ObjectCollision` or clicks `"Load Layouts (N)"`.
  - Read `mDrawMode` on `rScheduler` unit tracks (`default = 7`); propagate `draw_mode: u32` onto `Edge::SchedulerUnit` (or side metadata).
- `crates/ddon-export/src/stage.rs`, `crates/ddon-export/src/model/export.rs`, `crates/ddon-export/src/model/sidecar.rs`:
  - Check `!primitive.disp` in `export::hidden()` -> `Some(Hidden::NotDisplayed)`.
  - Mark `Edge::SchedulerUnit` with `draw_mode & 1 == 0` into `Layer::ShadowProxy` (or separate `ShadowProxy` flag on `Drawn`).
  - Add a fast direct-GPU texture export helper (or pass `rTexture` BCn `Surface` bytes alongside glTF / `model3d`) so `ddon-gui` avoids PNG encode+decode when `TEXTURE_COMPRESSION_BC` is active.

#### Cut C (`ddon-gui`: Instant Layer/Layout Toggling, Instanced Stage Viewport, & On-Demand Layout UI)
Owned files in `crates/ddon-gui/`:
- `src/stage_scene.rs`:
  - Replace CPU vertex-merging `combine()` with `StageScene` holding:
    - `prototypes: Vec<Arc<Scene>>` (each unique `StageFile` uploaded **once** to `ddon-render`, textures deduplicated across files!)
    - `instances: Vec<PlacedInstance>` (`prototype`, `matrix`, `layer`, `layout_id: Option<u32>`, `local_bounds`).
  - Instant layer & layout toggling: toggling a `Layer` checkbox or `Layout` dropdown updates `Showing` bitmasks/filters on the existing `UploadedInstanced` GPU state in **O(instances)** (< 1 ms) with **zero** mesh rebuild and **zero** GPU buffer re-upload!
- `src/state/game.rs`, `src/objects/files.rs`, `src/objects_view.rs`, `src/view3d.rs`:
  - Default `Showing::default()` (or user preference) to Scenery-only / deferred Layouts on stages with many layout files (`layouts.len() > N` or toggle `"Load Object Layouts"`), keeping `Objects` / `ObjectCollision` disabled until toggled (or loaded on-demand via `resolve_stage_layouts`), cutting initial stage load RAM/VRAM/CPU dramatically on `st0100` (519 `om` models, 1,665 layout files).
  - Add `"Show shadow/helper proxies"` toggle in `view3d.rs::controls` and `Layer::ShadowProxy` in `objects_view.rs::stage_controls`.
  - In `view3d.rs::Viewport::prepare`, pass `DrawFilter { view_projection, visible_layers, visible_layout, show_helpers }` per frame so frustum culling + instant visibility run every frame without invalidating `self.uploaded`.

### 3.3 Cut Ownership Summary

| Package | Scope | Owned Files |
|---|---|---|
| `RENDER-SHADING-PROXIES-1` (Part 1: Export/Filter) | `PRIMITIVE_INFO::disp`, `SchedulerUnit` `mDrawMode`, `is_helper` / `TMaterialNull`, `doubleSided` from `rsstate` | `crates/ddon-client/src/deps/{mod,stage}.rs`, `crates/ddon-export/src/model/{export,materials,sidecar}.rs`, `crates/ddon-export/src/stage.rs` |
| `RENDER-SHADING-PROXIES-1` (Part 2: Shading) | `TANGENT`, normal/specular/emissive maps, `Shading::{Unlit, Lit, Shaded, Normals}`, GUI toggle & `show_helpers` | `crates/ddon-render/src/{lib,scene,scene/build,plan,plan/batches,gpu,gpu/frame,gpu/upload,shader.wgsl}`, `crates/ddon-gui/src/{view3d,model3d}.rs` |
| `STAGE-INSTANCING-1` | GPU instancing, frustum culling, instant layer/layout visibility, BCn passthrough, optional/lazy stage layout loading | `crates/ddon-render/src/{plan,plan/batches,gpu,gpu/frame,gpu/upload,shader.wgsl}`, `crates/ddon-client/src/index/stage_tree.rs`, `crates/ddon-gui/src/{platform,stage_scene,state/game,objects/files,objects_view,view3d}.rs` |

*(Note: If `RENDER-SHADING-PROXIES-1` lands before `STAGE-INSTANCING-1`, `ddon-render` vertex/uniform layouts settle once, and `STAGE-INSTANCING-1` cleanly adds vertex buffer slot 1 for `InstanceData`, BCn `ImageData`, and `StageScene` instancing on top without merge conflicts.)*

---

## Unverified / Out-of-Box Items
1. **Zone sub-archive scenery models in `st0100` (`st0100_00`..`st0100_23`)**: `stage export 100` only exports models reached by `stage_tree` (the root schedulers + 1,665 layouts -> 520 models); `rZone` children (`st0100_00..23` terrain `.mod`s) are not traversed by `stage_tree`, so those terrain `.mod` files were not scanned for `disp == false` or `TMaterialNull` (we verified `st0100_00..02`'s `.sdl` files had 0 units lacking `MODE_DEFAULT`).
2. **Exact adapter `TEXTURE_COMPRESSION_BC` availability on CI software runners**: Verified against `wgpu` API and `st0100` `.tex` format counts (63.4% `BC1_UNORM_SRGB` / `BC3_UNORM_SRGB`), not yet compiled/tested on a headless CI adapter.
