
**Summary (5 lines)**
1. Census: all 188,920 PC primitives (14,049 `.mod`) resolve to a material. Three game classes cover 91%: DDMrlStdEstScr 42.5%, DDMrlStdEstVfx 29.5%, DDMrlStdEstObj 19.0%. A material is its class plus switch choices such as `FAlbedo=FAlbedoMapAddColorMask`, its textures and its constant buffers, all named through the `.mfx` object table.
2. Leo's armour (the coordinator's question): albedo = NUKI × fAlbedoColor, tinted three times through the inverted CMM channels by fColorMaskColor1..3, plus an obj_b_BM matcap. ColorNo picks the montage's COLOR_INFO set, which supplies colormask1..3, specular and reflective.
3. The armour alpha-tests and does not blend: the blend state is `BSSolid`, `alphatest` is on with ref 120, and the pixel program discards fragments whose alpha is at or below the reference. In glTF that is `alphaMode MASK`, `alphaCutoff` 120/255 = 0.47.
4. Route A renders, before and after, are in EEVEE for ab210000 with ColorNo 20 and for the face. Both use the re-decoded normals and metallic 0. The armour gets its colour, and the eyebrow and eyelash cards cut out.
5. Route B: Windows' own Direct3D 9 runtime accepts all 3,104 of the game's programs unchanged. No primitive was drawn yet. A D3D9 reference renderer is feasible; its unknowns are which program pair to use (B55) and the scene constants.

---

# SHADER-APPLY-RESEARCH-1: exported models drawn with the game's own shaders (037 B65)

Inputs: `D:/DDON_02030004/nativePC` (PC 2.3), `usershader/DDOShaderPackage.mfx`, `sa/DX9/root/sc/DX9/root.spkg`, and explorer release `ddon-client-explorer.exe` (main 5112e79). Scripts and their outputs are in `specs/037-client-explorer/research/scripts/shader-apply-research-1/`; renders and extracts are in `target/explorer-samples/shader-apply/`.

## 1. The census

`census.py <nativePC> <mfx> census.out.txt census.out.json` ran for about 10 minutes on one Python thread.

**How a primitive is resolved:**
- The model's MATERIAL_NAME gives the material by jamcrc of its name, in the `.mrl` of the same path (`rMaterial::getMaterial`).
- The material's dti is `jamcrc("nDraw::<class>") & 0x7fffffff`. For example, 0x655a905b is `nDraw::DDMrlStdEstObj`, checked by hash.
- Each 12-byte STATE's handle names an `.mfx` object by its low 12 bits.

Result: models 14,049, primitives 188,920, resolved 188,920, unresolved 0.

| Primitives | Share | Files | Class (technique) |
|---|---|---|---|
| 80,213 | 42.5% | 4,050 | DDMrlStdEstScr (TDDMaterialStdEstScr), scenery |
| 55,760 | 29.5% | 6,243 | DDMrlStdEstVfx (TDDMaterialStdEstVfx), effect meshes |
| 35,910 | 19.0% | 3,212 | DDMrlStdEstObj (TDDMaterialStdEstObj), characters, equipment, enemies |
| 12,357 | 6.5% | 716 | MaterialNull: collision meshes, no textures, not drawn |
| 3,581 | 1.9% | 775 | dti 0x17ebebb4 = DDMrlStdEstScrVtxAlpBld (named by hash after the run) |
| 1,095 | 0.6% | 242 | DDMrlStdEstScrWater |
| 4 | 0.0% | 2 | MaterialStd |

The technique alone does not decide the program. The switch choices do:
- Scr: FAlbedo=FAlbedoMap 79,783; FBump=FBumpNormalMap 60,672; FSpecular=FSpecularDisable 66,371; FReflect=FReflectCubeMap 13,842.
- Obj: FAlbedoMapAddColorMask 15,089; FBurnSimpleAlbedoMapAddBurnMap 15,445; FReflectCubeMapShadowLight 14,473; FEmissionMap 5,467.

The top technique plus texture-slot signatures:
- Scr [albedo, normal] 47,862
- Vfx [albedo] 26,491
- Scr [albedo] 18,392
- Scr [albedo, env, normal, specular] 12,794
- Obj [blend, albedo, colourmask, env, normal, specular] 8,969 (armour)
- Obj [blend, burn, albedo, normal, specular] 5,906 (enemies)

Examples for each signature are in `census.out.txt`.

These counts include the same model copied into several archives, the same way the 188,920 figure does.

## 2. What the maps do (decompiled with `shader hlsl --program N`, fxc 9.29)

**Which program is the one used (not proven):** without `calcShaderID` (B55) the package does not say which program belongs to which material. Each program below was picked as the smallest one whose sampler set and constants match the material's states (`ps_samplers.py`; 25 candidates for the armour's slots). Pixel programs: 1,412, with 177 distinct sampler sets.

**Pixel program 1929, `1929_ps_004181e4.hlsl`: Obj with colour mask and env map, light pre-pass material pass. Line numbers are the file's.**
- **Gamma:** every colour texture is squared (`r9.xyz*r9.xyz`, l.155) and the output is the square root (l.348-354). The game works in gamma 2.0.
- **tNormalMap (NM/NM_HQ):** X = alpha, Y = green, both `(c - 0.498) * 2`; Z = sqrt(1 - x² - y²) (l.80-92). The tangent frame comes from TEXCOORD3/4, and the normal is flipped by VFACE.
- **tAlbedoMap (NUKI/BM):** rgb² × fAlbedoColor (`$Globals` 1..3, the `Globals__packed0.yzw` at l.169).
  - Alpha = NUKI.a × v1.w (l.170) × fTransparency (`CBMaterial__packed0.w`, l.195).
  - Then `clip((CBROPTest.x - alpha >= 0) ? -1 : -0)` (l.273-275): the fragment is kept only when alpha is above the reference. This is the alpha test.
  - `.mrl`: `alphatest` true, `alphatest_ref` 120, `alphatest_func` 4, `bsstate` = `BSSolid` (mfx object 390); `dsstate` DSZTestWrite, `rsstate` RSMesh.
  - So the material is MASK with cutoff 120/255, not BLEND. The black rectangles behind the chains and the belt are NUKI's black rgb where its alpha is 0, drawn by an OPAQUE export.
- **tAlbedoBlendMap (obj_b_BM) with FUVViewNormal:** a matcap. UV = view-space normal xy × 0.5 + 0.5, v flipped (l.156-164).
  - The sample is BM.rgb² × fAlbedoBlendColor.rgb × fAlbedoBlendColor.a × BM.a, **added** to the albedo (l.165-169). fAlbedoBlendColor is `$Globals` 4..7; it is (0.2, 0.2, 0.2, 1) on ab210000.
- **tColorMaskMap (CMM), l.171-188:** m = (1 - CMM.rgb) × fColorMaskRate.
  - albedo ×= lerp(1, fColorMaskColor1, m.r)
  - then ×= lerp(1, Color2, m.g) where thr.x - m.r ≥ 0
  - then ×= lerp(1, Color3, m.b) where thr.z - m.g ≥ 0 and thr.y - m.r ≥ 0
  - So the CMM channels, inverted, mark three dye regions, and the thresholds give the first mask priority. CBColorMask member offsets read from the `.mfx` (`cbuffer_members.py`): Rate @0, Threshold @4, Color1 @8, Color2 @12, Color3 @16.
- **tSpecularMap (MM):** only `.y` is read (l.231-232, and program 2146 l.252-253). It masks both the specular light and the env reflection.
  - The exported MM PNGs have R = G = B, which suggests a one-channel format.
  - The specular term is Blinn-Phong `pow(N.H, fShininess)` × fSpecularColor (`Globals__packed10`, members 40..43; program 2146 l.224-234).
  - Fresnel is Schlick `lerp(fFresnelSchlick, 1, (1 - N.V)^5)` (l.255-261).
- **tEnvMap (DDCube0_CM, run-time only):** a cube map on the reflected view vector, rgb / a, × fReflectiveColor (CBMaterial 4..6, l.224-229).
- **tLightAccumulationTexture0, fSHCoef:** the light pre-pass decode is `min(-log2(x), 8)`; the specular light is accumulation.w / luminance × rgb (l.196-207). Ambient is 9-coefficient SH on the normal.
  - The diffuse in the forward variant 2146 is a blend of Lambert and half-Lambert^2.7 by CBAmbient (l.219-223).
- **Material-controller inputs** (cDDMaterialCtrl: burn, erosion and the rest):
  - tDDMaterialAlbedoMapEx lerps the albedo by its alpha × fDDMaterialFactor.x (l.189-194).
  - tDDMaterialNormalMapEx is added to the normal × fDDMaterialFactor.y (l.121-125).
  - tNoise with CBDissolve is a dissolve clip (l.340-345).
  - Outline: fOutline* (l.296-325).

**Pixel program 2185, `2185_ps_004f51cc.hlsl`: the face (FEditSimpleAlbedoMapAlphaMap, FBumpDetailNormalMap).**
- Albedo = BM² × lerp(1, BM², fBAlbedoBlendRate) × lerp(1, BM², (1 - BM.a) × fBAlbedoBlendRate2) (l.144-153). CBBurnCommon has rate 0 and rate2 0 on pl000000.
- It is then multiplied by lerp(1, facemask.rgb² × fAlbedoBlendColor.rgb, facemask.a × fAlbedoBlendColor.a) (l.146-160).
- The detail normal tiles by fDetailNormalUVScale and adds fDetailNormalPower × its XY (l.75-79). The power is 0 on pl000000.

**Pixel program 1712, `1712_ps_00374974.hlsl`: scenery (Scr, albedo + normal), 47,862 primitives.**
- Albedo² × fAlbedoColor × (SH + light accumulation × CBAmbient) × fDiffuseColor × v1.w, then fog. There is no specular.
- In glTF this is exactly baseColor + normal, no specular.

**Not read:** the Vfx and ScrVtxAlpBld programs.

## 3. ColorNo: the montage's COLOR_INFO

- `export --to json` of `ab210000_00.dmt`, then `montage_colors.py`, gives `montage_colors.ab210000.out.txt`.
- The file has color_num 21 and material_num 4. There are 21 × 4 records of 0x60 bytes at `color` (252); their `index` words run 0..3 in order.
- The set at a given `index` matches the `.mrl` material of the same order:
  - set 1 specular (1, 0.854, 0.6) equals `.mrl` material 1's fSpecularColor;
  - set 1 colormask1 (0.583, 0.513, 0.513) equals that material's default fColorMaskColor1.
- So COLOR_INFO maps specular → fSpecularColor, reflective → fReflectiveColor and colormask1..3 → fColorMaskColor1..3. This is matched by name and value; the code that copies them was not read.
- ColorNo 20 with set 0: colormask1 (0.458, 0.550, 0.450), mask2 0, mask3 (0.283, 0.257, 0.117), specular (0.94, 0.57, 0.46).
- I took ColorNo as 0-based because set 19 is all zeros.
- The `.mrl` default for material 0 has Color1 = white, so without the ColorNo constants the armour stays uncoloured.

## 4. Route A renders

`route_a.py` (Blender 5.3, EEVEE): the left half is the export as imported, the right half the graph from §2. Both halves use the same sun and world light.

- **`target/explorer-samples/shader-apply/route-a/armour_ab210000_color20.png`:**
  - before: the export with npc-sample-2's `fix_normals.py` (normals re-decoded, metallic 0);
  - after: route A with `DDON_DMT_JSON` and `DDON_COLOR=20`.
  - The armour turns red-brown with gold trim, and the chains and belt cut out by NUKI alpha at 120/255.
- **`face_pl000000_fixed.png`:** the export draws the eyebrow and lash cards as black blocks; route A cuts them out.
- **`armour_ab210000.png` and `face_pl000000.png`:** the first renders, with the unfixed normals and the `.mrl` default colours.
- The log `armour20.log` prints every material's constants and texture channel statistics. For example, CMM mean (0.39, 0.76, 0.26) and MM max 0.70.

**What is still a guess in the node graph:**
- Blinn-Phong mapped to Principled: roughness sqrt(2/(n+2)), Specular IOR Level = MM.g, Specular Tint = fSpecularColor.
- Blender's sRGB transfer standing in for the game's gamma 2.0.
- The env map and the light accumulation are left out.
- v1.w (a per-vertex factor) is taken as 1.
- The face's skin and make-up tint (fAlbedoBlendColor from the edit palette) is not applied, nor is the detail normal (its power is 0 at rest).

## 5. Route B's verdict: feasible on Windows D3D9

**Measured:** `d3d9_accepts.py` (Python ctypes, Windows' d3d9.dll, a HAL device on the desktop window) gave `CreateVertexShader`/`CreatePixelShader` hr=0 for **3,104 of 3,104** programs, unchanged. Output: `d3d9_accepts.all.out.txt`.

**Not done:** drawing a primitive. It needs:
- the vertex declaration from the `.mfx` input layout (already decoded by MODEL-VERTEX-1);
- the VS constants: fViewProj, fWorld, the joint palette for skinned models;
- the PS constants: the material's CBs from §2 and the scene CBs (SH, fog off, HDR factor 1, CBLightMask, CBScreen);
- a light-accumulation texture (a neutral constant, or a light pass of our own);
- the textures, from rTexture through D3D9 formats;
- an offscreen render target read back to PNG.

**Options and cost:**
- **(a) D3D9 through the `windows` crate** (MIT/Apache-2.0): Windows only, runs the original bytes, no translation. About 1-2 packages. This is the best ground truth.
- **(b) DXVK** (zlib licence), which translates D3D9 SM3 to SPIR-V/Vulkan: the same code would run on WSL/Linux. It adds an external runtime.
- **(c) naga/wgpu:** not possible directly, since naga reads no SM3 or DXBC. It would need our decompiled HLSL recompiled for SM5, and only 5 of 3,104 programs reproduce byte for byte so far (B56).

**The real blocker for ground truth is the program choice:** 25 candidates match the armour's sampler set, and the pass decides which one runs. That is B55 (`nDraw::SHADER`'s program list per technique and pass).

## 6. The cut (CLI, in dependency order)

1. **MATERIAL-STATES-1** (ddon-schema): name the state blocks.
   - Function choices; textures; sampler states; CB values by member name, from the `.mfx` CBUFFER member table (7-word records, the offset in floats at bits 8..); the class by dti hash.
   - First step: `census.py`'s counts reproduced in a test over all `.mrl` (188,920 resolved).
   - Acceptance: every PC material's states named, and the bytes still round-trip.
2. **MONTAGE-COLOR-1:** COLOR_INFO read as named sets.
   - Evidence step first: the ELF code that copies a set into the material's constants, and whether ColorNo is 0- or 1-based.
   - Acceptance: n0005's pieces resolve their sets.
3. **MATERIAL-TRANSLATE-1** (`model export`), sharing B63:
   - `alphaMode` MASK with alphaCutoff = alphatest_ref/255 when `alphatest` and `BSSolid`; BLEND from the blend state; metallic 0; the normals fix.
   - roughness from fShininess; `KHR_materials_specular` (specularColorFactor = fSpecularColor; MM.g as the specular texture);
   - the colour mask and matcap baked into the base-colour PNG per ColorNo, with `KHR_materials_variants` for the colour sets (glTF has no node graph);
   - the raw states kept in extras.
   - First step: ab210000 with ColorNo 20.
   - Acceptance: Blender headless render matches route A's graph within a tolerance, and the Khronos validator passes.
4. **MATERIAL-GRAPH-1** (optional): `model export --blender-nodes`, the exact graph of §2 as a product artefact, if baking is not enough.
5. **PASS-MAP-1 = B55:** decode `nDraw::SHADER` so each program has its technique, pass and switch values.
   - Acceptance: the armour material names exactly one program per pass.
6. **RENDER-D3D9-1** (`render` command, Windows only): option (a) of §5.
   - First step: one primitive of ab210000 drawn with its B55 pair and its textures to a PNG.
   - Acceptance: a deterministic image, compared with route A.
7. **STATUS-MODES-1:** the cDDMaterialCtrl modes, through tDDMaterialAlbedoMapEx, tDDMaterialNormalMapEx, fDDMaterialFactor, fDDMaterialUV, CBBurnCommon and the burn maps (FBurnSimpleAlbedoMapAddBurnMap: 15,445 enemy primitives).

**What it shares:**
- **B63:** MASK/BLEND, metallic, normals.
- **B55:** the program choice for route B, and the proof of route A's reading.
- **B66 GUI:** the same D3D9 renderer; the TGUI programs sample tGUIBaseMap, tGUIAlphaMap and tGUIBlendMap (54 + 46 + 24 + 24 programs).
- **B67 enemy:** STATUS-MODES-1, and the erosion and burn maps on the Obj enemy materials.
- **B62:** ColorNo and the palettes go through the resolver.

## 7. What I am least sure of

- **Program identity:** each program was matched by its sampler set and constants, not by the package's own key (B55). Readings that differ between variants, such as how many CMM tints apply, could change.
- **COLOR_INFO → CB mapping and ColorNo base:** inferred from names and from the `.mrl` defaults equal to sets 0 and 1.
- **The alpha test's numbers:** CBROPTest.x = alphatest_ref/255, and `alphatest_func` 4 meaning GREATER, are inferred from the shader's clip and the field values.
- **`alphatest_ref`'s byte:** route_a reads it from byte 1 of MATERIAL_INFO +0x1c (0x78), checked against the explorer's JSON value 120 only.
- **Semantics not known:** v1.w and r2.w (vertex alpha or occlusion); MM's other channels; why the face's detail-normal power is 0.
- **Lighting:** the renders use Blender lights, not the game's SH, light pass or env, so they show the material's structure, not the game's exact look.
- **Not read:** the Vfx (29.5%) and ScrVtxAlpBld programs.

## Not verified

- No primitive drawn with the original programs.
- The CB member-table record layout comes from the file only, not from DWARF.
- `nDraw::DDMrlStdEstScrVtxAlpBld` was named by hash after the census ran; `census.out.txt` still shows it as `dti 0x17ebebb4`.

## Files

Scripts and outputs, all in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/shader-apply-research-1/`:
- `census.py`, `census.out.txt`, `census.out.json`
- `ps_samplers.py`, `ps_samplers.{armour,face,scr}.out.txt`
- `material_dump.py`, `material_dump.out.txt`
- `cbuffer_members.py`, `cbuffer_members.out.txt`
- `montage_colors.py`, `montage_colors.ab210000.out.txt`
- `route_a.py`, `rebase_uris.py`
- `d3d9_accepts.py`, `d3d9_accepts.out.txt`, `d3d9_accepts.all.out.txt`

Renders and data, all in `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/shader-apply/`:
- `route-a/armour_ab210000_color20.png` (the requested before and after)
- `route-a/face_pl000000_fixed.png`
- `route-a/armour_ab210000.png`, `route-a/face_pl000000.png`
- `route-a/*.log`, `route-a/*_fixed.gltf` with their `_normals.bin`
- `extract/` (programs and `programs.json`), `hlsl/` (1929, 2146, 2185, 1712), `dmt/` (ab210000_00 `.dmt` and `.mrl` JSON)
