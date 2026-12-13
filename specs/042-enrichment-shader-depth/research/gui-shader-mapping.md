# GUI & Renderer Shader Mapping Inventory

Measured on 2026-12-13 across `crates/ddon-render/src/`, `crates/ddon-export/src/`, `crates/ddon-gui/src/`, and `usershader\DDOShaderPackage.mfx` (70 techniques).

## Current Pipeline State & Gap

1. **Authentic `.spkg` WGSL translation exists offline, unused by the viewport:**
   - `ddon-schema::shader_package::key` computes exact `sShader2::calcShaderID` 64-bit hashes from vertex stream layouts, target encodings, function slots, and texture states.
   - `ddon-export::shader::translate` converts `vs_3_0`/`ps_3_0` DX9 bytecode to validated Naga WGSL (`3,104 / 3,104` in `root.spkg` + `36 / 36` in `launcher.spkg`).
2. **Runtime viewport ignores techniques and `.spkg` shaders:**
   - `crates/ddon-render/src/gpu.rs` compiles a single hardcoded `shader.wgsl` (`vs_main`/`fs_main` + `fs_edge`) with 4 hardcoded modes (`Unlit`, `Lit`, `Normals`, `Shaded`), a 96-byte `Surface` uniform, and 4 texture slots (`base`, `normal`, `specular`, `emissive`).
   - `crates/ddon-render/src/scene/build.rs` inspects glTF material `extras` only for `TMaterialNull` and `color_write == false` (`is_helper_material`), discarding technique names, per-pass blend/depth/cull states, secondary UVs (`TEXCOORD_1`), vertex-alpha terrain splat layers, skin subsurface/rim parameters, detail normal/albedo transforms, water/foliage/sky/VFX techniques, and resolved `.spkg` VS/PS programs.

## Classification of All 70 MFX Techniques by Use Case

| Family | Techniques | Viewport / Export Target Behaviour |
| --- | --- | --- |
| **1. Character / NPC / Armor / Monster / Skin / Tattoo** | `TMaterialStd`, `TMaterialStdEst`, `TMaterialStdCld`, `TMaterialStdDM`, `TMaterialStdPH`, `TMaterialStdPN`, `TMaterialStdCafeTes`, `TMaterialSSS`, `TSoftBody`, `TTattoo`, `TAdhesion` | Two-sided/cull fidelity, Blinn-Phong + skin subsurface/wrap lighting (`TMaterialSSS`), tattoo/decal overlay (`TTattoo`), tessellation/cloth hints, detail normal + `cDDMaterialCtrl` status overlays, secondary UV sets. |
| **2. Stage / Terrain / Water / Foliage / Sky** | `TDDMaterialStdEstObj`, `TDDMaterialStdEstScr`, `TDDMaterialStdEstScrWater`, `TDDMaterialStdEstVfx`, `TDDMaterialStdScrVtxAlpBld`, `TDDMaterialWaterDepth`, `TWater`, `TSimWaterSimpleTex`, `TGrass`, `TGrassDummy`, `TGrassOutsourceing`, `TGrassShadowDummy`, `TSky`, `TMirror`, `TMirage` | Multi-layer vertex-alpha terrain blending (`TDDMaterialStdScrVtxAlpBld`), foliage wind sway + alpha-to-coverage/cutout + two-sided (`TGrass*`), Fresnel + animated normal water/depth fade (`TWater`, `TDDMaterial*Water*`), dome sky gradient (`TSky`), mirror/refraction cues (`TMirror`, `TMirage`). |
| **3. VFX / Particles / Additive & Alpha Trails** | `TGPUParticle`, `TInfParticle`, `TPrimitive`, `TLightShaft`, `TTextureBlend`, `TProceduralTexture` | Additive (`SrcAlpha, One`), premultiplied, and subtractive `BlendEquation` pipelines; depth-test without depth-write; soft/unlit billboard & mesh VFX shaders; UV scroll/blend frames. |
| **4. Deferred / Lighting / Shadows / Post-Process** | `TDeferredLighting`, `TReflectiveShadowMap`, `TShadowCast`, `TShadowReceive`, `TAmbientShadow`, `TAntialiasing`, `TBloomFilter`, `TFilter`, `TGSDOFFilter`, `TImagePlaneFilter`, `TLogAverage`, `TRadialBlurFilter`, `TTVNoiseFilter`, `TTangentFilter`, `TVarianceFilter`, `TCubeMapFilter`, `TAppCubeMapFilter`, `TDualParaboloid`, `TReCalcNormal`, `TOcclusionQuery`, `TModelFog`, `TMaterialVelocity*` | Explicit classification for helper/depth/shadow/screen-space passes so viewport never renders shadow proxies or screen-quad post-passes as opaque geometry; `TModelFog` / distance fog integration in stage/model rendering. |
| **5. 2D GUI / Font / Primitive Overlays** | `TGUI`, `TBrowserFont`, `TPrimitive2D` | Clean 2D screen/texture sampling, font/UI alpha compositing, no 3D lighting corruption. |
| **6. Debug / Helper / Picker / Null** | `TDummy`, `TMaterialDummy`, `TMaterialDummyEdge`, `TMaterialDummyPicker`, `TMaterialNull`, `TMaterialConstant`, `TMaterialOutline`, `TMaterialDebug`, `TDevelop`, `TCollision`, `TBuilder`, `TSystem` | Filtered/hidden in normal visual modes (`TMaterialNull`, `TMaterialDummy*`, `TOcclusionQuery`, `TCollision`) or toggled intentionally (`Collision` overlay, `TMaterialConstant` flat colour, `TMaterialOutline`). |

## Two-Tier Architecture Plan

1. **Render State & Technique Metadata Propagation (`ddon-export` -> `ddon-render`):**
   - Extend `Scene` / `Material` in `crates/ddon-render/src/scene.rs` to carry parsed MFX technique name, per-material `BlendEquation` / depth-write / depth-test / cull state, optional second UV set (`TEXCOORD_1`), and extended material parameters (terrain splat textures, detail textures, SSS wrap, tint/tattoo, water flags) populated from glTF `extras` (`ddon.states`, `draw`) and scene builders (`model3d.rs`, `stage_scene/plan.rs`, `objects/item_npc_3d.rs`).
2. **Tier 1 — Technique-Mapped Multi-Pipeline Renderer (`ddon-render`):**
   - Replace the single hardcoded fragment/pipeline in `gpu.rs` with technique-family WGSL entry points + `(BlendMode, DepthWrite, CullMode)` pipeline matrix mapped from all 70 MFX techniques.
   - Bind stage/model/NPC/item/VFX geometry to the matching pipeline + render state.
3. **Tier 2 — Authentic `.spkg` Naga-WGSL Execution Mode:**
   - Resolve `(rMaterial, DDOShaderPackage.mfx, DrawState) -> shader_id -> .spkg VS+PS` via `ddon-schema::shader_package::key` + `ddon-export::shader::translate`, compile `wgpu::RenderPipeline` cached by `(vs_id, ps_id, state)`, populate DX9 constant buffers (`c0..c255`, `i0..i15`, `b0..b15`) and sampler slots (`s0..s15`) from `NamedMaterial` constants/textures + frame camera/lighting matrices, with automatic clean fallback to Tier 1 for deferred G-buffer / screen-space passes.
4. **GUI Use-Case Exposure (`ddon-gui`):**
   - Add shading tier selector (`Standard / Technique-Mapped / Native SPKG Shader`), expose `Blend`/`Depth`/terrain splats/SSS/water/VFX accurately in 3D viewports (`view3d`, `objects`, `stage_scene`), and show the active MFX technique, draw pass, resolved VS/PS `.spkg` indices, and fallback reason in **Inspector**.
