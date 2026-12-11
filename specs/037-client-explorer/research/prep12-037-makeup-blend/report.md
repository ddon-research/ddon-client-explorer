
Summary:
1. **The handle (Q1):** `bsstate` is the u32 at **+0xc** of the PC `MATERIAL_INFO` (0x3c bytes); on the PS4 it is at +0x10. `rMaterial::load` remaps it by its 20-bit id, which is `(JAMCRC(name) & 0xfffff) << 12`. A material whose handle does not resolve is refused. `setBlendState` then stores the handle with `blend_factor`. Values:
   - `mk120000` (id 10) and Leo's four alpha-card materials (`OBJ_Alfa__`, `OBJ_Alfa__shadow`, `OBJ_Crack__pawn`, `OBJ_Crack__pL`): `0x23baf188`;
   - the skin materials (ids 3 and 4) and the other opaque ones: `0x62b2d186`.
2. **The blend object (Q2):** `0x23baf188` names **BSBlendAlpha** (`.mfx` object 392) and `0x62b2d186` names **BSSolid** (object 390). BSBlendAlpha is: colour = SrcAlpha·src + OneMinusSrcAlpha·dst, op Add, alpha by the same equation, RGBA written on render target 0 (field names from the DWARF DIE, enum mapping from the `BlendState` constructor's tables). Over all 14,123 loose PC `.mrl` files (50,271 materials) only three blend states occur: BSSolid 39,405, BSBlendAlpha 10,849, BSAddAlpha 17.
3. **The composite (Q3):** the makeup is drawn as an ordinary alpha-over on top of the face, with α = max(a.a, b.a) × vertex alpha × fTransparency:
   - colour: `out = S·α + D·(1−α)`, where S is the makeup's shader output and D the face's;
   - depth: DSZTest (test with `<=`, no write); alpha test: greater than 0; draw pass: 15, PASS_OVERLAP;
   - the technique's three passes set no blend, rasterizer or depth state of their own (the state word is 0), so the material's states apply.

   glTF `alphaMode: BLEND` is exactly this over-composite. The explorer already writes BLEND for Leo's four BSBlendAlpha materials and MASK for `OBJ_Hair__`. What glTF loses:
   - the "test with `<=`, no depth write" rule, so a makeup layer lying on the face surface can z-fight in viewers;
   - blending in the game's gamma-2.0 space;
   - the exact pass order;
   - the two-texture max-alpha unless it is baked into one RGBA texture;
   - BSAddAlpha (additive), which glTF cannot express.
4. **Explorer gap:** `materials.rs::blends` checks only `blend_enable`. So the 17 BSAddAlpha materials would come out as BLEND, which is wrong. It also takes the handle's low 12 bits as the object index. That happens to be right on all 50,271 materials (0 mismatches), but the game looks objects up by id. Leo's sample does not include `mk120000` at all (his makeup index is 0).
5. **Not settled:**
   - whether PASS_OVERLAP draws the makeup into the G-buffer albedo (before lighting, so the albedo bake would be exact) or forward-lit (after lighting);
   - whether the PC render target holds gamma-2.0 values;
   - the PC draw code that combines the pass state with the material's, inferred from the 0 state words.

---

# plan-PREP12-037-MAKEUP-BLEND: how Leo's makeup layer composites over the face (037 B1969, for B55)

Read-only, 19:08–19:16. Inputs:
- the PS4 ELF `D:/research/DDON-binaries/IDA9.3/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf` and its DIE dump `D:/ddon-data/binaries/PS4_02020005/elf-dumps/local/dwarf-info.llvm-dwarfdump.txt.zst`;
- gate 965's bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge965`;
- the PC client `D:/DDON_02030004/nativePC` (`usershader/DDOShaderPackage.mfx`; `rom/character_edit_common/obj/mk/mk120000/model/mk120000.mrl`; `rom/Human/obj/pl/pl000000/model/pl000000_00.mrl`; every loose `.mrl`);
- the explorer release `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`, run read-only (`export --to json`), with source at `D:/ddon-client-explorer` main 1b85930;
- Leo's sample `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/`.

## 1. The handle

- **The record:** `rMaterial::MATERIAL_INFO` in the PS4 DWARF (`shared/rMaterial.h` l.79–107):
  - `dti` @0, `padding` @4, `name` @8, `state_bufsize` @0xc;
  - **`bsstate` @0x10**, `dsstate` @0x14, `rsstate` @0x18 (each an `SO_HANDLE`);
  - a bit word @0x1c (`state_num:12 reserved1:1 id:16 fog tangent half_lambert`);
  - a bit word @0x20 (`stencil_ref:8 alphatest_ref:8 polygon_offset:4 alphatest:1 alphatest_func:3 draw_pass:5 layer_id:2 deferred_lighting:1`);
  - `blend_factor` (MtFloat4) @0x24, `animation_bufsize` @0x34, `states` @0x38, `animation_list` @0x40.
- **On the PC** the PS4 `padding` is absent and pointers are 4 bytes (explorer `crates/ddon-client/src/pc32/material.rs` table; `material.rs` l.289–360 already reads the field as `MaterialInfo::bsstate`), which puts **`bsstate` at +0xc**, dsstate at +0x10 and rsstate at +0x14 of the 0x3c-byte record. My census reads +0xc directly and resolves all 50,271 handles: 0 files unread, 0 handles unknown.
- **The remap** (bundle `shared/rMaterial.cpp`):
  - l.227–238: `pinfo->bsstate = sShader2::mpInstance->remapObjectHandle(pinfo->bsstate)`, and `return false` when the result is 0 (the same for dsstate and rsstate);
  - l.340–347: `setAlphaTest(alphatest, alphatest_func, alphatest_ref)`, `setDepthStencilState(dsstate, stencil_ref)`, then `setBlendState(bsstate, MtColorF(blend_factor))`.
- **What the remap does:** `remapObjectHandle` (a recorded body) keeps `handle & 0xfffff000` and finds the object whose `id << 12` equals it, by binary search. `nDraw::Material::setBlendState` (`nDrawMaterial.cpp` l.745–749, a recorded body) sets `mBlendFactor` and `mpBlendState = sShader2::getBlendState(state)`, and stores `mBlendStateHandle`.
- **Values** (`out/material_infos.out.txt`, `out/bsstate_census.out.txt`):

| Material | bsstate | dsstate | rsstate | draw_pass | alphatest |
|---|---|---|---|---|---|
| `mk120000` material 0 (id 10) | 0x23baf188 | 0x7d2f61bb | 0x108cf1c2 | 15 PASS_OVERLAP | 1, func 4 GREATER, ref 0 |
| `pl000000_00` skin (materials 0–9, ids 3/4) and 10–12, 18 | 0x62b2d186 | 0xb81391b9 | 0x108cf1c2 | 12 PASS_SOLID | 0 |
| `pl000000_00` 13 (`OBJ_Hair__`, eyelashes) | 0x62b2d186 | 0xb81391b9 | 0x108cf1c2 | 13 PASS_ALPHA_MASK | 1, GREATER, ref 95 |
| `pl000000_00` 14–17 (`OBJ_Alfa__`, `OBJ_Alfa__shadow`, `OBJ_Crack__pawn`, `OBJ_Crack__pL`) | 0x23baf188 | 0x7d2f61bb | 0x108cf1c2 | 15 PASS_OVERLAP | 1, GREATER, ref 0 |

  The enum values are from `nDraw.h`: PASS_TYPE 12 SOLID, 13 ALPHA_MASK, 15 OVERLAP; COMPARISON_FUNC 4 GREATER. Every one of these has `blend_factor` 0.

## 2. The blend object

**The objects the handles name** (`state_objects.py`, `out/state_objects.out.txt`; the id is JAMCRC(name) & 0xfffff):

| Handle | Object | `.mfx` index | Kind |
|---|---|---|---|
| 0x23baf188 | BSBlendAlpha | 392 = 0x188 | BLEND |
| 0x62b2d186 | BSSolid | 390 = 0x186 | BLEND |
| 0x7d2f61bb | DSZTest | 443 | DEPTHSTENCIL |
| 0xb81391b9 | DSZTestWrite | 441 | DEPTHSTENCIL |
| 0x108cf1c2 | RSMesh | 450 | RASTERIZER |

On the PC files the index bits match the id's object (0 mismatches in 50,271).

**`nDraw::BLEND_DESC`** (DIE at 0x209d0, `out/dwarf_BLEND_DESC.txt`), 0x10 bytes:
- word 0: `atc_enable:1` (bit 0), `blend_enable:8` (bits 1–8, one per render target), `blend_src:8` (9–16), `blend_dest:8` (17–24), `blend_op:7` (25–31);
- word @4: `blend_asrc:8` (0–7), `blend_adest:8` (8–15), `blend_aop:7` (16–22);
- `u8 wmask[8]` at **@7 on the PS4**: clang packs it into the unused top byte of the second bit word.
- **The PC differs:** `wmask` is at bytes **8–15** and byte 7 is 0. BSRGBWrite has byte 8 = 0x07 and the rest 0x0f, and BSNoWrite has bytes 8–15 = 0. The PC record is still 16 bytes.

**What the values mean** (`nDraw::BlendState::BlendState`, 0x01159a50, a stub in the bundle; `out/BlendState_ctor.disasm.txt`, a lead; tables in `out/BlendState_tables.hexdump.txt`):
- the blend is enabled when `blend_enable != 0` (`test $0x1fe`);
- `src` and `dest` go through `bt[17]` at 0x1c1cca0 = {0,1,…,10,13,14,15,16,17,18}: desc values 0–10 are `sce::Gnm::BlendMultiplier` 0–10 (`constants.h`: Zero, One, SrcColor, OneMinusSrcColor, SrcAlpha, OneMinusSrcAlpha, DestAlpha, OneMinusDestAlpha, DestColor, OneMinusDestColor, SrcAlphaSaturate), and 11/12 are ConstantColor/OneMinusConstantColor (13/14);
- `op` goes through `op[5]` at 0x1c1ccf0 = {0,1,4,2,3}: Add, Subtract, ReverseSubtract, Min, Max; for Min and Max both multipliers are forced to One;
- **separate alpha** is off when the alpha fields are (One, Zero, Add) or equal the colour fields, and then alpha uses the colour equation;
- `renderTargetMask` = Σ `wmask[i] << 4i`.

**The two states Leo uses** (PC bytes):
- BSBlendAlpha `02 08 0a 00 01 00 00 00 | 0f×8`: enable RT0, src 4 SrcAlpha, dest 5 OneMinusSrcAlpha, op Add; alpha (One, Zero, Add), so not separate; all channels written.
- BSSolid `00 02 00 00 01 00 00 00 | 0f×8`: blend off (One, Zero).

The other names agree with this reading: BSAdd (One, One), BSMul (Zero, SrcColor), BSComposite (One, OneMinusSrcAlpha), BSMax (op 4 Max), BSAddAlpha (SrcAlpha, One).

**`nDraw::DEPTHSTENCIL_DESC`** (DIE at 0x20b6f), 8 bytes:
- word 0: `depth_enable:1` (bit 0), `depth_wmask:1` (1), `depth_func:4` (2–5), `stencil_enable:1` (6), `stencil_rmask:8`, `stencil_wmask:8`, `fface_op_fail:4`, `fface_op_dfail:4`;
- word @4: the remaining face ops and functions.
- DSZTest's word 0x007fff8d = enable 1, write 0, func 3 (CMP_LESS_EQUAL). DSZTestWrite's 0x007fff8f is the same with write 1.

## 3. The composite

**Which state applies.** The pass's states (PASS @0x18, `blend:10 rasterizer:10 depthstencil:12`) are 0 in all three passes of `TDDMaterialStdEstObj` (`pass_states.py`, `out/pass_states.out.txt`). Across the effect, 91 of 248 passes carry their own states (for example TSystem pass 2: BSDefault, RSDefault, DSDefault), and the material techniques carry none. So the draw uses the material's `mpBlendState`, `mpDepthStencilState` and `mpRasterizerState`. This is inferred from the 0 words; I did not read the code that combines them.

**The formula** for the makeup (`mk120000`, and the same for Leo's `OBJ_Alfa__*` materials), drawn in PASS_OVERLAP after the solid face:
```
α      = max(a.a, b.a) · vertex.a · fTransparency       (program 1835/2007/1879: SKIN-BLEND-EVIDENCE-1 §3, PREP11 §3)
S.rgb  = the makeup program's output (albedo lerp(a²·fAlbedoColor, b²·C.rgb, b.a·C.w), then lighting)
out.rgb = S.rgb · α + D.rgb · (1 − α)                   (BSBlendAlpha: SrcAlpha, OneMinusSrcAlpha, Add)
out.a   = α · α + D.a · (1 − α)                         (separate alpha off: the colour equation)
fragment kept only if α > 0 (alphatest GREATER, ref 0); depth test ≤ (DSZTest), no depth write
```
- **When the makeup is the same as an albedo bake:** the face (D) is BSSolid with DSZTestWrite, so it is drawn first and writes depth, and the makeup lies on it and passes the ≤ test. If the makeup and the face share their lighting, this equals lighting the blend `lerp(face albedo, makeup albedo, α)`. It is exact if the overlay goes into the G-buffer's albedo, and approximate if it is lit forward, because the makeup uses `dummy_NM` and the face its own normal map.
- **The skin, for comparison:** BSSolid, so no blend: its own tint and blend map are the whole albedo (SKIN-BLEND §2).

**What glTF keeps and loses:**
- **Kept:** `alphaMode: BLEND` is defined as source-alpha over the destination, which is BSBlendAlpha's colour equation, with baseColor alpha as α. The vertex alpha can travel as `COLOR_0`.a and `fTransparency` as `baseColorFactor`.a.
- **Lost:**
  - the ≤ depth test without a depth write (glTF has no depth state), so an overlay on the face surface can z-fight;
  - gamma-space blending, if the render target holds the shader's gamma-2.0 output (the programs `sqrt` their output; not verified on the PC target);
  - the pass order (overlay before PASS_TRANSPARENT 17) against a viewer's distance sort;
  - the two-texture `max(a.a, b.a)` with the skin colour, unless it is baked into one RGBA texture (SKIN-BLEND §3);
  - additive BSAddAlpha (17 materials, all draw_pass 15), which no core glTF alpha mode expresses.
- **The explorer today:**
  - `crates/ddon-cli/src/model/materials.rs` l.137–193 writes BLEND when the object at `bsstate & 0xfff` is a BLEND with bit 1 set, otherwise MASK from the alpha test, otherwise OPAQUE.
  - Leo's export `rust-export-3/body_pl000000_00/pl000000_00.gltf` has 15 OPAQUE, 2 MASK (`OBJ_Hair__` at 0.3764706 = 96/255) and 4 BLEND (materials 14–17, the BSBlendAlpha ones). The opened file `n0005_00_combined_game_tinted.gltf` has 41 OPAQUE and 9 BLEND.
  - Both are right for Leo. `mk120000` is not in Leo's sample (makeup index 0; which makeup model draws for him is unread).
  - The rule would write BLEND for BSAddAlpha as well, and it does not look the handle up by id.

## 4. Draft package line (explorer)

`MATERIAL-BLEND-1` (explorer, about 300 lines with tests):
- `crates/ddon-client/src/shader.rs` plus a new `shader/states.rs`: decode the kept BLEND (16 bytes, PC `wmask` at 8, PS4 at 7) and DEPTHSTENCIL (8 bytes) objects as typed records, with their DIE field names and the `bt` and `op` mappings, and keep the bytes written back byte for byte. Add a lookup by id, as `remapObjectHandle` does.
- `crates/ddon-cli/src/model/materials.rs`:
  - BLEND only for (SrcAlpha, OneMinusSrcAlpha, Add);
  - any other enabled blend (BSAddAlpha) listed in `not_applied` with its factors;
  - the depth state (≤ test, no write) and the draw pass put in the material's `extras`;
  - `fTransparency` into `baseColorFactor`.a.
- **Canary:** Leo's `pl000000_00.mrl` gives BLEND for materials 14–17 (bsstate 0x23baf188 → BSBlendAlpha), OPAQUE for 0–12 and 18, and MASK at 96/255 for 13. `mk120000.mrl` material 0 gives BLEND with DSZTest. One BSAddAlpha `.mrl` from the census gives `not_applied`.
- **Follow-up:** add `mk120000` to Leo's export with the makeup and scar textures baked into one RGBA (B55, SKIN-BLEND §3), once his makeup and scar choice is read.

## Not verified
- Whether PASS_OVERLAP writes into the G-buffer albedo or draws forward-lit. The material has `deferred_lighting` 1, but PASS_OVERLAP (15) is not PASS_GBUFFER_OVERLAP (5).
- The PC renderer: the PC client has no DWARF. The PC desc reading rests on the PS4 constructor, the matching object names and the PC bytes.
- That a pass state word of 0 means "use the material's states": inferred from the 0 words, not read in the draw code.
- Gamma: whether the PC render target holds `sqrt`-encoded values, so that the blend happens in gamma space.
- `out/state_objects.out.txt`'s `wmask` column was printed from byte 7, the PS4 offset, so it shows `[0, 15, …]` for the PC. I fixed the script to read bytes 8–15 but did not rerun it; the raw bytes in the same lines show the PC layout.

## Files
Under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep12-037-makeup-blend/scripts/`:
- `regenerate.sh` rebuilds `out/` and deletes the JSON exports (`out/mfx`, `out/mrl`) when it finishes; I already removed them.
- Scripts: `state_objects.py`, `pass_states.py`, `bsstate_census.py`, `material_infos.py`.
- Outputs in `out/`:
  - `BlendState_ctor.disasm.txt` and `BlendState_tables.hexdump.txt`;
  - `dwarf_BLEND_DESC.txt` and `dwarf_DEPTHSTENCIL_DESC.txt`;
  - `state_objects.out.txt`, `pass_states.out.txt`, `bsstate_census.out.txt` (14,123 files, 50,271 materials), `material_infos.out.txt` and `mrl_list.txt`.
