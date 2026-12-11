
Summary:
1. **The PC shaders are Direct3D 9 shader model 3, not DXBC.** `sa/DX9/root.arc` → `sc\DX9\root.spkg` holds 1,692 `vs_3_0` and 1,412 `ps_3_0` programs. They are 3,104 distinct programs, every one with a CTAB, and together they cover all 7,698,644 body bytes. Each was built by "Microsoft (R) HLSL Shader Compiler 9.29.952.3111", which is the June 2010 DirectX SDK `fxc`, and that SDK is installed on this machine.
2. **Recompiling is bit-exact, at least for small programs.** I decompiled the smallest pixel and vertex programs by hand. With the June 2010 `fxc /Zpr` they compile to byte-identical files. The "original source" is the `.mfx` effect file: it stores every function as a statement tree, which `sShader2::convertToHLSL` and about 30 `write*` methods turn into HLSL. The output carries names like `CBFog__packed0` and `SSAlbedoMap__tAlbedoMap`, which match the CTAB names.
3. **Every vertex format can be decoded from the files' own structure.** All 188,920 primitives in 14,049 PC `.mod` files resolve their `inputlayout` handle to one of the 118 input layouts in the `.mfx`, via the handle's low 12 bits. The layout's stride equals the primitive's `vertex_stride` in 188,920 of 188,920 cases. 22 handles are used, and every primitive is a triangle list (topology 3).
4. **Blender 5.3.0 is at `C:/Tools/blender-5.3/blender.exe` and works headless.** A probe model went `.mod` → glTF → Blender → glTF/FBX. Blender merges primitives that share a material, drops primitive-level `extras` and re-splits vertices (1,404 → 1,435). Node, mesh and material `extras` survive. A round trip therefore rebuilds the buffers, and an unedited model keeps its identity through a sidecar.
5. **The PS4 season 3 client confirms the effect file but adds no source.** Its `.mfx` has the same 2,904 named objects with the same kind counts, with 64-bit pointers. Its `root.spkg` holds 2,072 Orbis shader binaries (`OrbShdr`/`Shdr`) with constant-buffer reflection and no PSSL source text. The PC route stays the target.

# MODEL-SHADER-RESEARCH-1: models, textures, animations and shaders to common formats and back (037 B32)

Time box: 90 minutes, from 07:49 to about 08:15 UTC. Every input was read in place, or copied to `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-shader/`. I wrote nothing to D:. The scripts and their outputs are under `specs/037-client-explorer/research/scripts/model-shader/` (listed at the end). Commands run with `python -X utf8 -I <script>`.

## 1. What the explorer reads today (`D:/ddon-client-explorer` main 20e7ab2)

| Class | Explorer (schema) | What is decoded | What is kept as bytes |
|---|---|---|---|
| rModel `.mod` (v210, 14,048 PC files) | `model.rs`, `model/records.rs`: PC and PS4 layouts, writer recomputes section offsets | header, joints (no/parent/symmetry/radius/length/offset + local and inverse matrices), `mJointTable` (256 B), parts, material names, `PRIMITIVE_INFO` bit fields (lod, weight_num, vertex_stride, topology, inputlayout, vertex/index ranges), boundaries (sphere/AABB/OBB), recalculated-normal (RCN) header | the vertex buffer, the index buffer and the RCN buffers |
| rMaterial `.mrl` (v34, 14,122) | `material.rs`, `pc32/material.rs` | header (incl. `shader_version` 0x4363cdf4), `TEXTURE_INFO` paths/LUTs, `MATERIAL_INFO` | each material's state block (`nDraw::Material::STATE`s, constant buffers) and its animation list |
| rTexture `.tex` (81,927) | `texture.rs`; CLI `texture --to dds\|png` | header bits, cube SH factors, subresources | PS4: GNM-block formats are refused for PNG (`Ps4Block`) |
| rMotionList `.lmt` (v67, 1,818) | `motion_list.rs`, `pc32/motion.rs` (PC↔PS4 crossing) | header, motion table, offsets | motions, sequences and keyframes |
| rCollision `.sbc` (3,350) | `collision.rs` | parts, BVH nodes (quad/binary), triangles, vertices, materials, leaves | (none) |
| rObjCollision `.col` (1,383) | `obj_collision.rs` | collision nodes, geometry, attack params | (none) |
| rShader2 `.mfx`, rShaderPackage `.spkg` | not read | (none) | (none) |

The CLI's `texture` command already writes DDS (the stored blocks) and PNG. PNG output applies inferred channel transforms for `BCX_GRAYSCALE`, `BCX_NM2` and `BCX_YCCA` (`crates/ddon-cli/src/texture/format.rs`). ddon-extractor (`D:/ddon-extractor`) exports textures to DDS only and has no model export.

## 2. Measurements

### 2a. Vertex formats from the effect file (`mod_survey.py` → `mod_survey.out.txt`)

Input: every `.mod` under `D:/DDON_02030004/nativePC` (14,049 files, 188,920 primitives) and `nativePC/usershader/DDOShaderPackage.mfx`.

**The effect file's input-layout records.** On the PC, an input-layout object is `nDraw::OBJECT` (0x18 bytes), then `element_num` u16, `stride` u16, a zero word, and `element_num` × (`sname` u32, bits u32). The bits split as in DWARF's `nDraw::INPUT_ELEMENT`: sindex:6, format:5 (`IEF_*`), count:7, start:4, offset:9, instance:1.

**How models point at them.** The handle's low 12 bits name a layout in 188,920 of 188,920 primitives, and the layout's stride equals the primitive's `vertex_stride` in all of them. 22 distinct handles are used. The most common:

| Handle | Name | Uses |
|---|---|---|
| 0xd8297028 | IANonSkinTB | 67,831 |
| 0x207d6037 | IANonSkinBC | 34,129 |
| 0x49b4f029 | IANonSkinTBC | 19,441 |
| 0xa7d7d036 | IANonSkinB | 15,133 |
| 0x14d40020 | IASkinTB4wt | 13,202 |

**Element formats in use:**
- Position: F32×3 (static) or S16N×3 (skinned).
- Normal: S8N×3 or SCMP3N (packed).
- Tangent: S8N×4.
- UVs: F16×2, as TexCoord0–3 with the UV_Primary, UV_Secondary, UV_Unique and UV_Extend aliases.
- Colour: U8NL×3 plus a U8N alpha.
- Joints: U8×4/×8, S16×1 or U16×2.
- Weights: S16N/F16/U8N; a weight's `start` field is its first component.

**Other primitive fields:**
- `weight_num`: 0 (150,506) up to 8 (468).
- `lod`: a bitmask, with values 1, 2, 3, 12, 14, 15 and 255 (255 = all levels: 166,582).
- Topology: 3 (`PT_TRIANGLELIST`) in 188,918 of 188,918 read in the second pass.
- `jnt_num`: up to the 192–223 bucket.

**Prior art.** The handle values are the keys of the hard-coded DD:DA table in ddmod-tool (`D:/ddmod-tool/modeleditor.cpp:580-591`, github.com/LDKSuperDante/ddmod-tool). 11 of its 12 keys occur here, and its format strings agree (e.g. 0xD8297028 = "3f4c4c2h"). The explorer can decode from the effect file's records, with no hand table.

### 2b. Decode probe and Blender (`mod_to_gltf.py`, `blender_roundtrip.py`, `extras_probe.py`)

**The decode.** `om502640.mod` has 4 primitives of IANonSkinTB. Its vertices decode to positions whose extremes equal the model's `bounding_box` exactly; 4 of 4 primitives lie inside it. Vertex addressing as measured: `vertex_base` is in **bytes** (26,856 = 1,119 × 24) and `vertex_ofs` in vertices. Indices are u16 at `index_ofs`, `index_num` of them; `index_base` is 0 here.

**The Blender round trip.** Blender 5.3.0 (build 2026-11-10) is at `C:/Tools/blender-5.3/blender.exe`, found through the `.blend` association in HKLM. Run headless (`-b --factory-startup`):
- Import gives 1,404 vertices and 1,064 triangles (3,192/3), and export to GLB and FBX works.
- Blender merges the 4 primitives into 1, because they share one material.
- On export the vertex count is 1,435, because Blender re-splits vertices at seams.
- `extras` on the node, mesh and material come back. `extras` on a primitive do not.

**Other 3D tools installed** (none used): Autodesk Maya 2027 (`mayapy.exe`), 3ds Max 2027 (`3dsmaxbatch.exe`), Cinema 4D 2026 (`c4dpy.exe`, `Commandline.exe`), Substance for Maya, Marvelous Designer, the Unity Hub, Godot 4.7.2 and `C:/Tools/blender-mcp`.

### 2c. Skinned models (`skin_probe.py`, 300 skinned files)

- **Positions.** The raw S16N positions lie in 0.0000..0.7913, never negative. That fits a box-relative quantisation, but the exact formula is not proven.
- **Joint indices.** Of 1,946,968 joint indices, 18,674 are at or past `jnt_num`. So a vertex's joint index is **not always a direct joint number**: it goes through a remap (`mJointTable`, the primitive's envelope, or a palette in `CBJointMatrix`). The exact rule is open (see Not verified).

### 2d. The shader package (`spkg_programs.py` → `spkg_programs.out.txt`)

Input: `root.spkg` (8,323,384 bytes, SHA-256 ce99b967…563a).

**Header.** `SPK\0`, `shader_version` 0x4363cdf4 (the same as the effect file's and the materials'), version 36, 6,738 shaders, `vs` 1,692, `ps` 1,412, `gs` 0, `ia` 75, 7,860 table entries, 14,333 resources. `body_offset` 624,740 plus `body_size` 7,698,644 equals the file's size.

**Programs.** A token walk (comments by their length field, instructions by their SM2+ length field, ending at 0x0000FFFF) finds exactly 1,692 vs and 1,412 ps programs. They are 3,104 distinct, all 3,104 carry a CTAB, and together they cover all 7,698,644 body bytes.

**The program lists.** In `CORE`, the offsets are relative to the core's start (0x24). Each `SHADER_CODE.pcode` points at a program (1,692 of 1,692 vs), `codesize` is `bits >> 10`, and the `crc` word is 0 in every entry (1,692 vs and 1,412 ps). It is not CRC-32 of the code.

**Compile flags.** The CTAB's Flags word is 0x108. `/Zpr` (row-major packing) reproduces it.

**There is no DXBC anywhere.**
- `rg -c DXBC` finds none in the `.spkg`, the `.mfx` or `DDO.exe`.
- `DDO.exe` (64,515,032 bytes) imports `d3d9.dll`, `d3dx9_43.dll` and `D3DXCompileShader`.
- `DDO.exe` holds none of the HLSL generator's text (`__packed`, `sampler2D`, `register(`, `TEXCOORD` all count 0). It has two `.text` sections, the second 0x20ac490 bytes, which looks like a protector, so its strings may be hidden.

**Disassembly.** Modern `fxc /dumpbin` (10.0.26100) and the June 2010 one both disassemble these programs. The median pixel program `ps_003833a0` (2,340 bytes, `ps_3_0.fxc-dumpbin.txt`) shows the generator's naming: `CBFog__packed0..4`, `CBMaterial__packed0`, `SSAlbedoMap__tAlbedoMap`, `SSNormalMap__tNormalMap`, `fSHCoef[7]`, and a `texkill` alpha test.

### 2e. Recompile probe (`vs_variants.sh` → `vs_variants.out.txt`, `ps_min.out.txt`)

Compiler: `C:/Program Files (x86)/Microsoft DirectX SDK (June 2010)/Utilities/bin/x64/fxc.exe`, which stamps 9.29.952.3111. The modern fxc stamps "10.1".

**`ps_0046b6f4`** (124 bytes; the program is `mov oC0, v0`):
```hlsl
float4 main(float4 t : TEXCOORD0) : COLOR0 { return t; }
```
Compiled with `/T ps_3_0 /E main /Zpr`: **byte-identical**. Without `/Zpr`, or with `/Zpc`, it differs at byte 33 (the CTAB flags).

**`vs_0024335c`** (228 bytes):
```hlsl
float4 pad0 : register(c0) = 0; float2 fScreenHalfPixelOffset;
float4 main() : POSITION { return float4(-fScreenHalfPixelOffset.x, fScreenHalfPixelOffset.y, 0, 1); }
```
Compiled with `/Zpr`: **byte-identical**. Eight other declarations differ at the constant's register index or its CTAB `Reserved` field. This shows the bytes depend on how the HLSL declares and binds variables, not only on what it computes.

`/Op` (no preshader) is refused by this fxc ("Invalid flags specified").

### 2f. The effect file, PC and PS4 season 3 (`mfx_objects.py`, `ps4_spkg.py`, `mfx_pc_ps4.out.txt`)

**PC `.mfx`.** 1,315,517 bytes, major 0x4035, minor 33, 2,905 objects:

| Kind | Count |
|---|---|
| FUNCTION | 1,815 |
| STRUCT | 247 |
| CBUFFER | 202 |
| TEXTURE | 196 |
| BLEND | 138 |
| INPUTLAYOUT | 118 |
| TECHNIQUE | 70 |
| SAMPLER | 56 |
| DEPTHSTENCIL | 40 |
| RASTERIZER | 21 |
| SAMPLERCMP | 1 |
| null | 1 |

These agree with `D:/ddon-data-s2/docs/explanation/architecture/rendering/shaders.md`, which already describes these three files.

**PS4 season 3 `.mfx`** (`D:/research/DDON-binaries/PS4/PS4DDO/CUSA02053-app/nativePS4/usershader/`): 1,922,451 bytes, with the same major and minor. Its `shader_version` is 0x3cb29028, and it has the same 2,905 objects with identical kind counts. Of the named objects, 2,904 are shared, 0 are PC-only and 0 are PS4-only. The only differences found are 64-bit pointers (string pool u64 at 0x10, object offsets u64 from 0x18) and the version stamp. So one effect-file parser can be checked on both layouts.

**PS4 season 3 `root.arc`.** ARC v7 with one zlib entry, `sc\PS4\root`, of 9,131,040 bytes:
- `SPK\0` v36, 4,849 shaders, vs 704, ps 1,368, gs 0, ia 76; `body_offset` (u64) plus `body_size` equals the file's size.
- The body holds 2,072 `OrbShdr` containers (= 704 + 1,368) and 0 CTAB or DXBC.
- **What the PS4 adds is reflection.** Each container carries its constant-buffer and member names (`CBWorld`, `CBViewProjection` with `fViewProj` and `fViewI` inside `CBViewProjection__packed4..6`, `CBMaterial__packed0` with `fUVTransform`), its input semantics (`I0.e0 POSITION`, `NORMAL`, `TANGENT`, `BINORMAL`, `TEXCOORD`) and `__VS.eN` outputs.
- **No PSSL source text**: `float4`, `#include`, `main` and `.pssl` all count 0.
- The same member-to-packed mapping is derivable on the PC from the `.mfx` CBUFFER variables' offsets, so the PS4 adds a cross-check rather than new facts.
- `orbis-sb-dump.exe` (SDK 12.000 and 2.500) did not accept my cut of a `Shdr` block (MT's container framing is not a plain `.sb`). The SDK also ships `orbis-wave-psslc.exe`, `orbis-psslc.exe` (2.500) and `libSceShaderBinary.dll`, but PS4 output was not in scope.
- Stenson and Ho's deck (`C:\Users\morph\Downloads\825424RichardStenson.pdf`, pp. 15–22) says PSSL "follows the PC conventions" and that a PC shader is a "simple conversion". Wikipedia (https://en.wikipedia.org/wiki/PlayStation_4_system_software, PSSL section) calls it "very similar to … HLSL". Both fit the generator design: one tree, emitted per platform.

### 2g. Textures, PC against PS4 (`tex_compare.py`)

I compared `system/font/Gothic_AM_NOMIP.tex` across PC season 2 and PS4 season 3.
- The headers are identical (0x2000209d, 0x10010001, 0x11901) and so are the pixel sizes (262,144 bytes).
- The bytes differ (10,238 of 262,144 equal at the same position).
- That is consistent with PS4 tiling and with the explorer's note that `BCX_GRAYSCALE` is stored as GNM BC4 on the PS4. But the files come from different seasons, so tiling is not proven.

`whiteck_BM.tex` differs in format and in level count between the two.

## 3. Per-format mapping tables

### Model → glTF 2.0 (first), FBX (through Blender), Blender (through glTF)

| rModel | glTF 2.0 | Round-trip store |
|---|---|---|
| primitive (one draw: material, LOD mask, layout) | **one node + one mesh per MT primitive** (Blender merges primitives sharing a material and drops primitive extras: 2b) | mesh `extras`: primitive index, `inputlayout` handle, `lod`, `parts_no`, `draw_mode`, `alphapri`, flags (disp/shape/sort/bridge/binormal_flip), `envelope`, `connect_id` |
| Position F32×3 / S16N×3 | `POSITION` float (dequantised) | quantisation box; requantise on import |
| Normal S8N×3 / SCMP3N, Occlusion U8N | `NORMAL` (normalised), occlusion as `_OCCLUSION` (custom attribute) | format via layout |
| Tangent S8N×4 | `TANGENT` (w = handedness) | (none) |
| TexCoord0–3 F16×2 | `TEXCOORD_0..3` | which alias (Primary, Secondary, Unique, Extend) maps to which set: from the layout |
| VertexColor U8NL×3 + VertexAlpha U8N | `COLOR_0` (RGBA) | (none) |
| Joint/Weight (1, 2, 4 or 8 influences) | `JOINTS_0/1`, `WEIGHTS_0/1` (8 influences = two sets; Blender's exporter keeps over 4 only with its "all influences" option) | joint remap rule (open); weight split as stored (S16N + F16 + implied) |
| joints (parent, local matrix, inverse matrix, radius, length, symmetry) | node hierarchy, `skins[].inverseBindMatrices` | node extras: `no`, `symmetry`, `radius`, `length`, `offset`; `mJointTable` in the sidecar |
| LOD bitmask, `middist`/`lowdist` | not in core glTF (`MSFT_lod` is a vendor extension); Blender shows one collection per LOD | mesh extras + sidecar |
| boundaries (sphere/AABB/OBB per joint), parts' spheres, model box | (none) | recomputed on import; sidecar keeps the originals for identity |
| RCN data (recalculated normals) | (none) | sidecar; recompute or refuse on an edited mesh (open) |
| material names | `materials[].name` | (none) |
| index buffer (u16, triangle list) | `indices` (u16/u32) | the u16 limit: refuse a primitive past 65,535 vertices |

FBX: export through Blender (`export_scene.fbx`, probed). No maintained Rust FBX writer is assumed.

### Material → glTF

| rMaterial / `.mfx` | glTF |
|---|---|
| technique (`TMaterialStd`, `TDDMaterialStdEstObj` and the rest) | material `extras.technique` |
| `tAlbedoMap` | `pbrMetallicRoughness.baseColorTexture` |
| `tNormalMap` (BCX_NM2: X in alpha, Y in green) | `normalTexture` (Z rebuilt, as the PNG path does) |
| `tSpecularMap` / `tShininessMap` | `KHR_materials_specular` or extras |
| `tEmissionMap` | `emissiveTexture` |
| `tOcclusionMap` | `occlusionTexture` |
| `tDetailNormalMap`, `tEnvMap`, `tLightMap`, `tFresnelMap`, `tMaskMap`, the other 196 texture slots | extras |
| `CBMaterial` constants, states, material animation list | extras / sidecar (state blocks are bytes today) |

### Animation → glTF

`.lmt` motions become `animations[]`: one channel per bone track (rotation, translation, scale) after the keyframe codecs are decoded. The explorer keeps keyframes as bytes today, so the decode is MOTION-1's follow-up. Fields with no glTF home (sequences, the motion's params, loop frames) go to animation extras or the sidecar.

### Collision → glTF

| Class | glTF | Round trip |
|---|---|---|
| `.sbc` | one mesh per part (triangles and vertices); materials per triangle as primitive groups | `MaterialInfo` and leaves in extras; the BVH recomputed on import (MOD-BYTES-1) |
| `.col` | nodes as empties (capsule/sphere/box) | parameters in extras |

## 4. Textures both ways

- **Export.** It exists: DDS with the stored blocks, and PNG with inferred transforms for `BCX_*`. On the PS4, layouts in GNM block formats are refused, and tiling is unmeasured (2g).
- **Import must re-encode:**
  - BC1, 2, 3, 5 and 7 from PNG, with a crate such as `intel_tex_2` or `texpresso` (to choose in the package; licences checked by `cargo deny`);
  - generate mips (`level_count`);
  - choose the sRGB version (0x2000 vs 0xa000);
  - invert the `BCX_*` transforms: NM2 back into X→A and Y→G; YCoCg encode for YCCA; grey into green for GRAYSCALE;
  - for a cube map, recompute or keep its SH factors;
  - keep each subresource at its exact size.
- **DDS import** of the same format is a block copy.
- **PS4 output** needs GNM tiling, which nothing measures yet (Not verified).

## 5. The shader-recovery verdict

1. **Disassembly: works today.** `fxc /dumpbin`, modern or June 2010, disassembles all of them; 2 programs were run here.
2. **Bit-exact recompilation: feasible.** The compiler (fxc 9.29.952.3111, installed) and the flag (`/Zpr`) are known, and two programs were reproduced byte for byte. The bytes also depend on how the HLSL declares and binds variables (2e), so bit-exactness for all 3,104 programs needs the HLSL the game's generator wrote, not a free decompilation.
3. **Recovering the original source: the effect file is it.**
   - The `.mfx` keeps each of 1,815 functions as a statement tree. DWARF declares the HLSL writer around it (`sShader2::convertToHLSL` ×4, `writePacked(…, packed_name)`, `writeFetchDecode`, `writeVertexShader`, `writePixelShader`, `writeSwitchStatement`; `sShader2.h:338-408`).
   - Neither the PS4 ELF nor the PC exe gives the writer's code in readable form: the ELF has no code for those methods (shaders.md), and the PC exe hides it.
   - A reimplemented writer (tree → HLSL with the `CB…__packedN` / `SS…__t…` naming) can be **proven** per program: compile with fxc 9.29 `/Zpr` and compare bytes with the package's entry for the same shader key.
   - This also needs `calcShaderID` (the 64-bit key hash, unknown), to pair a key with its package entry.
4. **Decompilation without the tree** gives functional HLSL to read and edit, not the original:
   - AndresTraks/HlslDecompiler (SM3 → HLSL, https://github.com/AndresTraks/HlslDecompiler);
   - DXDecompiler (MIT, early, https://libraries.io/nuget/DXDecompiler-ly);
   - 3DMigoto's decompiler is DXBC (SM4/5) only, so it does not apply.
   - None of these was run: they are third-party builds.
5. **Replacing a shader:** any HLSL compiled to `vs_3_0`/`ps_3_0` with the same register contract (the CTAB's registers, the input layout's semantics). The modern fxc also targets SM3. `SHADER_CODE.crc` is 0 in every entry, so the writer only updates `codesize`, `pcode` and the body.
   - Every `.mrl`, `.spkg` and `.mfx` must share one `shader_version`, so editing the effect file means stamping every material.
6. **PS4:** evidence only. It shares the effect database (2f) and adds reflection names, with no PSSL source.

## 6. Package cut (after the category packages: MOTION-1, MODEL-1, TEXTURE-1, XFS-1, STAGE-1, CRATES-1, and MOD-WRITE-RESEARCH-1's MOD-REFS-1, MOD-BYTES-1 and MOD-PACK-1)

1. **SHADER-1: rShader2 and rShaderPackage in binrw, both layouts.**
   - Covers the objects (with input layouts and CBUFFER variables decoded, other kinds kept as bytes at first), the `CORE` tables and the program lists.
   - Proof:
     - identity conformance on the PC `.mfx`, `root.spkg` and `launcher.spkg`;
     - the PS4 season 3 files as a cross-check fixture (evidence, not target);
     - counts: 2,905 objects; 3,104 programs covering the body; 118 layouts.
2. **MODEL-VERTEX-1: vertex decode and encode through the effect file's layouts.**
   - All 14 `IEF_*` formats, including SCMP3N and the S16N quantisation, plus the joint remap rule (needs its proof first).
   - Proof: decode then re-encode is byte-identical for all 188,920 PC primitives; a case table per format (boundaries: −1, 0, 1, NaN refused).
3. **SHADER-EXTRACT-1: `shader extract <spkg> --out`.**
   - Writes each program (`.vso`/`.pso`), the shader table (id → vs/ps/layout/params) as JSON, and the disassembly when an fxc is on PATH (otherwise `unavailable`).
   - `shader replace <spkg> <index> <bin>` writes the package again.
   - Proof: extract then repack is byte-identical; a replaced program reads back; a non-SM3 program is refused.
4. **MODEL-GLTF-EXPORT-1: `model export <mod> --mrl --tex-root --to gltf`.**
   - With a crate such as `gltf-json` (licence checked in the package).
   - One node and mesh per primitive, the skin, materials, textures as PNG, mesh/node/material extras, and the `.ddon.json` sidecar (the whole ModelFile except its buffers).
   - Proof: Khronos glTF-Validator gives zero errors on a fixture set (an integration test). Blender headless import counts vertices and triangles (one integration test, skipped as `unavailable` without Blender).
5. **MODEL-GLTF-IMPORT-1: glTF + sidecar → rModel.**
   - Requantise, rebuild the vertex and index buffers per layout, recompute the boxes, spheres and boundaries, rebuild or refuse RCN, map joints.
   - Proof:
     - export then import with no edit = byte-identical `.mod` (via the sidecar);
     - after a Blender edit (headless script on a scratch copy), the file passes the reader and the invariants, with counts as edited;
     - a case table: over 65,535 vertices, more than 8 influences, a missing layout attribute (refused).
6. **TEXTURE-IMPORT-1: `texture --from png|dds --like <tex>`.**
   - BC encode, mips, sRGB, the inverse `BCX_*` transforms.
   - Proof: DDS → tex → DDS is byte-identical; PNG → tex → PNG within a tolerance per format; refusals for size and format mismatches.
7. **MOTION-GLTF-1:** after MOTION-1 decodes the keyframe codecs. `.lmt` motions become glTF animations against the model's skeleton, and back.
8. **COLLISION-GLTF-1:** `.sbc` as glTF meshes and `.col` as empties, and back, after MOD-BYTES-1 recomputes the BVH.
9. **SHADER-HLSL-1** (research, then a package): the effect file's statement tree → HLSL writer, and `calcShaderID`.
   - Proof: per-program byte equality against `root.spkg` with fxc 9.29.952.3111 `/Zpr`. Report the count matched out of 3,104.
10. **BLENDER-1** (optional, last): the stock glTF importer and exporter plus the CLI first. An add-on only to show the MT extras (technique, LOD mask, layout) as panels, and to call `model import` on export.

## Questions for the user

1. **Shader target:** bit-exact regeneration of the whole package from the effect file (SHADER-HLSL-1: a large reverse-engineering job, because the writer's code is not readable in either binary), or decompiled HLSL for edits, with replacement by recompiled programs?
2. May the explorer rely on the **June 2010 DirectX SDK's fxc** (Windows-only, already installed) as an external tool for bit-exact recompiles, with the modern fxc as the fallback for edits?
3. **glTF only**, with FBX through Blender, or is a direct FBX writer wanted?
4. A **Blender add-on**, or the CLI plus Blender's built-in glTF import and export?
5. Must a modded model or texture also **write the PS4 layout**? PS4 textures need GNM tiling, which is unmeasured, and PS4 shaders would need PSSL builds (`orbis-wave-psslc` exists in the SDK).

## Not verified

- **Joints:** the joint-index remap rule. 18,674 of 1,946,968 indices are at or past `jnt_num` (2c).
- **Positions:** the exact S16N position dequantisation formula. The raw range 0..0.79 suggests box-relative.
- **SCMP3N:** the packed normal's bit layout. The probe wrote a placeholder for it.
- **RCN data:** whether it can be recomputed from the mesh.
- **`DDO.exe`:** whether it holds `convertToHLSL` code. It imports `D3DXCompileShader`; its second `.text` section looks protected. The season 2 PS4 ELF holds the strings `sampler2D` and `SV_Position` once each and `[SHADERKEY]` once; their context was not read.
- **PS4 textures:** tiling (2g: different seasons, inconclusive).
- **PS4 shaders:** the `OrbShdr`/`Shdr` framing inside the package; `orbis-sb-dump` refused my cut.
- **The shader key hash** (`calcShaderID`).
- **Bit-exactness beyond the 2 smallest programs:** not attempted for medium programs.
- **The decompilers:** HlslDecompiler and DXDecompiler were not run.
- **Prior art not read:** the Nexus DD:DA model tool (nexusmods.com/dragonsdogma/mods/508 returned 403); the MHW Mod3 Blender importer (github.com/AsteriskAmpersand/Mod3-MHW-Importer, Blender 2.79, a different MT version). No Noesis MT plugin for DDON was found.

## Files

Scripts and outputs, in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/model-shader/`:
- `spkg_programs.py` / `.out.txt`
- `mfx_objects.py` / `.out.txt`
- `mod_survey.py` / `.out.txt`
- `mod_to_gltf.py` / `.out.txt`
- `skin_probe.py` / `.out.txt`
- `blender_roundtrip.py` / `.out.txt`
- `extras_probe.py` / `.out.txt`
- `vs_variants.sh` / `.out.txt`
- `ps_min.out.txt`
- `ps_003833a0.fxc-dumpbin.txt`
- `ps4_spkg.py` / `.out.txt`
- `mfx_pc_ps4.out.txt`
- `tex_compare.py` / `.out.txt`

Scratch (copies, programs, glTF/GLB/FBX, PS4 unpack): `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-shader/`

Sources:
- `D:/ddon-data-s2/docs/explanation/architecture/rendering/shaders.md`
- `D:/ddon-data-s2/recompilation/src/XFramework/{rShaderPackage.h, rShader2.h, nDrawShader.h, nDrawInputLayout.h, sShader2.h, nDraw.h}`
- `D:/ddmod-tool/modeleditor.cpp`
- Stenson and Ho, "PlayStation Shader Language for PlayStation 4" (`C:\Users\morph\Downloads\825424RichardStenson.pdf`)
- https://en.wikipedia.org/wiki/PlayStation_4_system_software
- https://github.com/AndresTraks/HlslDecompiler
- https://libraries.io/nuget/DXDecompiler-ly
- https://github.com/AsteriskAmpersand/Mod3-MHW-Importer
- https://github.com/gibbed/Gibbed.MT
