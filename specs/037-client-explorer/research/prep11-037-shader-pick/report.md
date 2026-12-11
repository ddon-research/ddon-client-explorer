
Summary:
1. **What I found:** a program is picked by a hash. `sShader2::requestShader` calls `calcShaderID`, which builds a 64-bit id from a word list: the input layouts, `encode_targets`, and a walk of the pass's stage functions through the shader states. `rShaderPackage::getShader(u64)` looks the id up in `SHADER_TABLE` and returns `shaders[index]`. On the PC a SHADER is 36 bytes, and its `pvs`/`pps`/`playout` words are indexes into the vertex-program, pixel-program and input-layout lists.
2. **Checked against the files:** I reimplemented the rule in Python from the disassembly. It produces 9 exact 64-bit hits in the PC `root.spkg` table (default states, 248 technique passes). The explorer's `shader_package/key.rs` already computes the same hash, but it lacks the walk and the SHADER records.
3. **Makeup (Q3), partly answered:** `mk120000` uses input layout `IASkinTB8wt` (handle `0xbb424024`). That rules out 2 of the 5 candidate programs (2593, 2831) and leaves 1835, 2007 and 1879. All three have the same albedo code apart from register names, so SKIN-BLEND's makeup formula holds whichever one the game binds. The exact program is still unknown: my material probes got 0 hits, because some inputs are set at draw time and I could not recover them.
4. **The blend itself:** how the makeup composites over the face is not decided by the program. It comes from the material's blend-state handle (`bsstate`), which `rMaterial::load` remaps. The explorer would need to read that handle and the matching blend object in the `.mfx`.
5. **B121:** `dti 0x17ebebb4` is `nDraw::DDMrlStdEstScrVtxAlpBld`; I checked that its name hashes to that id. Its `MyDTI::newInstance` (0x005b6d60) sets the technique handle `0xf5c0bb53`, whose top 20 bits `0xf5c0b` are the hash of `TDDMaterialStdScrVtxAlpBld`. The two sibling classes (EstScr, EstObj) follow the same pattern.

---

# plan-PREP11-037-SHADER-PICK: how the PC client picks a material's shader program (037 B55, B1958)

Read-only, 18:46–19:01. Inputs:
- the PS4 ELF `D:/research/DDON-binaries/IDA9.3/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf` (season 2);
- the DIE tree `D:/ddon-data/binaries/PS4_02020005/elf-dumps/local/dwarf-info.llvm-dwarfdump.txt.zst`;
- gate 965's bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge965`;
- the PC client `D:/DDON_02030004/nativePC` (`sa/DX9/root/sc/DX9/root.spkg`, 8,323,384 bytes; `usershader/DDOShaderPackage.mfx`);
- the explorer release `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe` (Dec 2 09:01), whose source is `D:/ddon-client-explorer` main 1b85930.

The disassembly (`orbis-objdump` 12.000, run live) is used as a lead only. What turns it into evidence is the hits in the PC table (§2).

## 1. The layout

**Read from the PS4 DWARF (bundle headers):**
- `nDraw::SHADER`, 0x70 bytes (`nDrawShader.h`):
  - `desc` (SHADER_DESC) @0x0, `params` @0x8;
  - six `SHADER_PARAMINFO`: `vs_param` @0x10, `ps_param` @0x14, `gs_param` @0x18, `hs_param` @0x1c, `ds_param` @0x20, `cs_param` @0x24;
  - program handles `pvs` @0x28, `pps` @0x30, `pgs` @0x38, `phs` @0x40, `pds` @0x48, `pcs` @0x50;
  - `playout` @0x58, `resources` (u32*) @0x60, `resource_num` @0x68, `padding` @0x6c.
- `SHADER_DESC` (8 bytes): one word of `colorout:8 depthout:1 discard:1 compiled:1 reserved:21`, then `padding`.
- `SHADER_PARAMINFO` (4 bytes): `param_num:8 sampler_num:8 texture_num:8 cbuffer_num:8`.
- `SHADER_CODE`: one word of `reserved:1 compiled:1 regcount:8 codesize:22`, then `crc` @4, `pcode` @8.
- `rShaderPackage::CORE`: `params`, `resources`, `ia_list`, `vs_list`, `ps_list`, `gs_list`, `tables`, then `ptable[4096]` @0x38 and `shaders[]` @0x8038.
- `SHADER_TABLE`: `id` (u64), `next` @8, then `index:31` and `conflict:1` @0xc.
- `rShaderPackage`'s own fields: `mHeader` @0x70, `mpCore` @0x98, `mpBody` @0xa0.
- `rShader2::HEADER`: `magic`, `major_version`, `minor_version`, `shader_version`, `object_num`, `string_pool`, `pobjects[]`.
- `nDraw::OBJECT_INFO`: `id:20 function_num:6 object_num:6`, then `indices` (u16*) @8.
- `nDraw::SHADER_STATE` (16 bytes): `ivalue`/`pvalue` @0, `crc` @8.

**Read from the DIE tree directly** (`out/dwarf_PASS.txt`, `out/dwarf_FUNCTION.txt`):
- `nDraw::PASS`, 0x30 bytes:
  - `vs_handle` @0, `ps_handle` @4, `gs_handle` @8, `hs_handle` @0xc, `ds_handle` @0x10, `cs_handle` @0x14;
  - a union @0x18 of `{blend:10 rasterizer:10 depthstencil:12}` and `states`;
  - the rest (0x1c–0x30) not read.
- `nDraw::FUNCTION`, 0x90 bytes, derived from `OBJECT`:
  - @0x28: `argument_num:8 local_num:12 immediate_num:12`;
  - @0x2c: `object_num:10 depend_num:9 direct_call:1 attrtype:4 attrcount:8`;
  - @0x30: `domain`, `partitioning`, `output_topology`, `maxtessfactor`, `patchconstant_func`;
  - `padding1` @0x34, `locals` @0x38, `immediates` @0x40, `pstatement` @0x48, `objects` (u16*) @0x50, `depends` (u16*) @0x58.

**Bit positions.** DWARF4 `DW_AT_bit_offset` counts from the most significant bit. For PASS and FUNCTION it gives LSB-first in declaration order: `blend` is bits 0–9 and `depend_num` is bits 10–18. The disassembly uses `OBJECT_INFO` the same way: `function_num` is `bextr 0x614` (bits 20–25), `object_num` is `>>26`, and the `id` is the low 20 bits. I give SHADER_DESC, SHADER_CODE and SHADER_PARAMINFO by the same rule; I did not read their own DIEs.

**Where the PC differs** (`out/spkg_shaders.out.txt`, `spkg_shaders.py`):
- The header is 0x24 bytes (`body_offset` is 4 bytes). The core starts at 0x24 with seven 4-byte offsets, then `ptable`; the shaders start at 0x4040.
- `shader_num` 6,738, `vs_num` 1,692, `ps_num` 1,412, `gs_num` 0, `ia_num` 75, `table_num` 7,860.
- **The PC SHADER is 36 bytes**: the shaders span to `params` = 242,568 bytes = 6,738 × 36. Its nine words:

| Word | Offset | PC meaning | Evidence (min–max, distinct values) |
|---|---|---|---|
| 0 | 0x00 | `desc` word | 0x1–0x101, 3 values |
| 1 | 0x04 | `params`: index or offset in 4-byte units | max 0x8c26; ×4 fits the params span |
| 2 | 0x08 | param info (PC form not decoded) | 48 values |
| 3 | 0x0c | param info (PC form not decoded) | 233 values |
| 4 | 0x10 | `pvs` = index into `vs_list` | max 0x69b = 1,691, 1,692 values (= `vs_num`) |
| 5 | 0x14 | `pps` = index into `ps_list` | max 0x583 = 1,411, 1,412 values (= `ps_num`) |
| 6 | 0x18 | `playout` = index into `ia_list` | max 0x4a = 74, 75 values (= `ia_num`) |
| 7 | 0x1c | `resources` index | max 0x37d6 < `resource_num` 14,333 |
| 8 | 0x20 | `resource_num` | 1–41 |

- The PC SHADER has no gs/hs/ds/cs handles and no padding.
- The table: 7,860 entries; every one of the 6,738 shaders is reached; 0 `conflict` bits; at most 12 ids per shader.
- The explorer numbers programs across every list, vertex first, so pixel program N is `ps_list[N − 1692]`.
- **PC `.mfx` objects:**
  - `OBJECT` is 0x18 bytes. The explorer's kept `at` is the OBJECT's file offset, so a kept-byte offset is `ptr − at − 0x18`.
  - A PC FUNCTION after the OBJECT holds the three bitfield words, then 4-byte `locals`, `immediates`, `pstatement`, `objects`, `depends` (no `padding1`).
  - For FAlbedoMapBlendMaxAlpha, `depends` = {tAlbedoMap, FUVAlbedoMap, tAlbedoBlendMap, FUVAlbedoBlendMap}.
  - A PC technique is one word (low 16 bits = pass count), then 40-byte PASS records:
    - word 0: `vs_handle`;
    - word 1: `ps_handle`;
    - words 2–5: the gs, hs, ds and cs handles;
    - word 6: states;
    - word 7: the technique's own object index (0xb56);
    - word 8: 0x3256, not understood;
    - word 9: 0.
  - `TDDMaterialStdEstObj` has 3 passes, all with vs `VS_MaterialStdEst`. Their pixel functions are `PS_DDMaterialStdEstObj`, `PS_DDDeferredLighting_GBufferPassObj` and `PS_DDDeferredLighting_GBufferPassMRTObj`.

## 2. The pick

**What the bundle shows.** `calcShaderID`, `requestShader`, `addShaderCRC` and `initObjectTable` are all `DDON_STUB` in the bundle (`shared/sShader2.cpp`). Three bodies are rendered, and they confirm the rule:
- `rShaderPackage::getShader(u64)`: bucket `id & 4095`, then the `next` chain, then `shaders[index]`.
- `sShader2::remapObjectHandle`: a handle is `id<<12 | object index`.
- `rMaterial::load` (`shared/rMaterial.cpp` l.239–288) sets each state's `crc`:
  - **function or procedural:** `((slot ^ function) & 0xfffff000) | function_index`;
  - **texture:** `(slot & 0xfffff000) | texture->getCRC()`, or 0 when there is no texture, or the default state when `ivalue` is 0;
  - **constant buffer:** `crc = 0`;
  - **sampler:** the sampler's default state.

**The rule, read from the disassembly** (`out/calcShaderID.disasm.txt`, `addShaderCRC.disasm.txt`, `initObjectTable.disasm.txt`):
- **Words:**
  - each layout `i` that is not 0 gives `layouts[i] & 0xfffff000 | i`;
  - then `encode_targets`;
  - then, for each pass handle that is not 0, in the order vs (0x0), hs (0xc), ds (0x10), gs (0x8), ps (0x4), cs (0x14), the words `addShaderCRC` appends.
- **`addShaderCRC(h)`:**
  - push `h & 0xfffff000` if it is not 0;
  - take `info = mObjectInfos[h & 0xfff]`;
  - recurse on `states[indices[k]].crc` for its `function_num` function dependencies;
  - then, for its `object_num` other dependencies, push `states[indices[k]].crc` when it is not 0.
- **Object ids:** `initObjectTable` sets `OBJECT_INFO.id = MtCRC::getCRC(name, 0xffffffff) & 0xfffff`. `function_num` is the number of OT_FUNCTION objects among the dependencies, and `object_num` is `depend_num` minus that.
- **The id:**
  - the high half is CRC-32 (reflected table at `MtCRC::mCRCtable` 0x1c1af20, which starts 00000000 77073096 ee0e612c 990951ba), seeded 0xffffffff, no final inversion, over each word's bytes most significant first;
  - the low half is FNV-1 (multiply, then xor) from 0x811c9dc5, over each word XOR 0x14da14da, least significant byte first;
  - `requestShader` forms the id as `high << 32 | low` (`shl $0x20`, 6 call sites) and looks it up with `getShader(u64)`.

**Checked on the PC package** (`out/scan_defaults.xor.out.txt`):
- **The run:** every state at its default (function slot = its own index, as `rMaterial::load`'s XOR rule gives; everything else 0), 248 technique passes × 76 layout heads from `ia_list` × `encode_targets` 0–15.
- **9 exact 64-bit hits**, for example TSystem pass 1, et 0, head 0x7fa75000 → shader 5362; TDeferredLighting pass 0 → shader 4404; TGrass passes 6 and 7 → shader 1791.
- With the wrong default (the function's own handle) there were 5 hits (`out/scan_defaults.out.txt`).
- So the walk, the XOR rule, the id hash and the PC layouts above all hold for the PC client.

The explorer's `crates/ddon-client/src/shader_package/key.rs` already has `RequestHead::words` and `shader_id`, with the same hash as this rule. It has no walk and no SHADER records, and `shader_package.rs` keeps `shaders` as raw bytes.

## 3. The makeup case

- **Narrowing by layout** (`out/spkg_ia.mk120000.out.txt`): `mk120000`'s one primitive uses `inputlayout` 0xbb424024 = `IASkinTB8wt`, and JAMCRC("IASkinTB8wt") & 0xfffff = 0xbb424, which is `ia_list[17]`'s `layouts[0]`. Of the five makeup candidates, only 1835 (shader 429), 2007 (shader 3181) and 1879 (shader 5293) have a SHADER with ia 17, all with vertex program 78. 2593 (ia 51 only) and 2831 (ia 3 only) cannot draw this mesh.
- **Same albedo:** SKIN-BLEND's census (`skin-blend-evidence-1/scripts/out/blend_albedo_census.out.txt`) puts 1835/2007 in shape 11 and 1879 in shape 55. The two texts differ only in `R.w * R.z` against `R.w * R.y`, a register name. So the albedo, `lerp(a²·fAlbedoColor, b²·C.rgb, b.a·C.w)` with alpha `max(a.a, b.a)`, is the same whichever of the three is bound.
- **For comparison, skin** (`spkg_pick.out.txt`): each candidate pixel program has one SHADER per vertex program and input layout. 2185, 2189 and 1714 have 7 layouts each; 2092 has 1, 2448 has 3, 1730 has 2. With ia 17, the skin candidates left would be 2185, 2189, 1714 and 1730. Leo's body uses five layouts (17× IASkinTB4wt, 7× IASkinTB8wt, IASkinTB1wt, IASkinTB2wt, IASkinBridge4wt), and I did not map each face primitive to its layout.
- **No exact id for the makeup:** the material's function choices plus brute force over 1,440 combinations of the draw-time slots gave 0 hits (`material_pick.mk120000.out.txt`, `material_brute.mk120000.p12.out.txt`):
  - the slots: FSkinning ×12, FLinearColor ×2, FAlphaTest ×9, FDeferredLightingEncodeParameter ×5;
  - textures set to 0 or `slot | 0..3`;
  - `encode_targets` 0–63, on the G-buffer passes 1 and 2.
- **What blocks it:**
  - **texture values:** each texture state's `getCRC()` value is unknown (`nDraw::Resource::mCRC` @0x10; `setCRC` has no inlined copy in the ELF);
  - **draw-time slots:** pass 1 reaches 15 slots the material does not set, and pass 0 reaches many more (FWorldCoordinate, FDynamicLight0–7, FLightMask, FFog…), listed in `reached_slots.mk120000.pass{0,1}.out.txt`;
  - **`encode_targets`:** its value for each pass is unknown.
- **Does it explain the blend?** As far as the albedo goes, yes: it is the same in every program that can draw this mesh. How the result composites over the face is not picked by `calcShaderID`. It is the material's `bsstate` handle (`MATERIAL_INFO`, remapped in `rMaterial::load`), together with the pass's `blend:10` state.

## 4. B121

- **The name:** `dti 0x17ebebb4` = `nDraw::DDMrlStdEstScrVtxAlpBld` (JAMCRC & 0x7fffffff = 0x17ebebb4, in `out/technique_ids.out.txt`).
- **The cited class-to-technique link** (`out/alpbld_newInstance.disasm.txt`):
  - `_ZNK5nDraw23DDMrlStdEstScrVtxAlpBld5MyDTI11newInstanceEv` at 0x005b6d60 runs `movl $0xf5c0bb53,0x14(%rbx)` at 0x5b6da6;
  - this is the inlined `nDraw::Material::setTechnique`, `nDrawDDMaterialStd.cpp:254` (bundle `nDrawMaterial.cpp` l.1309);
  - the handle's id 0xf5c0b = JAMCRC("TDDMaterialStdScrVtxAlpBld") & 0xfffff.
- **The same pattern on the siblings:** EstScr sets 0x67026b52 = TDDMaterialStdEstScr (0x67026), and EstObj sets 0xd8325b56 = TDDMaterialStdEstObj (0xd8325).
- **For the explorer:** it can take each class's technique from these `newInstance` constants. The low 12 bits are stale PS4 indexes, which `remapObjectHandle` replaces.

## 5. Draft package line (explorer)

`SHADER-PICK-1` (explorer, `crates/ddon-client/src/shader_package.rs`, `shader_package/key.rs`, `shader.rs`, about 500 lines with tests):
1. Read the PC `nDraw::SHADER` (36 bytes) and the PS4 form (0x70 bytes) as typed records instead of bytes:
   - `desc`, `params`, the two param-info words kept raw on the PC, `pvs`, `pps`, `playout`, `resources`, `resource_num`;
   - add `Package::shader(id: u64)` (bucket `id & 0xfff`, then the `next` chain).
2. Decode a FUNCTION's `depend_num` and `depends`/`objects` lists, and a technique's PASS records (40 bytes on the PC), while still writing the kept bytes back byte for byte.
3. Add `key::request_words(effect, pass, states, head)`: the `addShaderCRC` walk, plus `rMaterial::load`'s state rule for functions.

**Canary:** with default states, TSystem pass 1, `encode_targets` 0, head [0x7fa75000] gives an id that `Package::shader` resolves to shader 5362. The other 8 hits from `scan_defaults.xor.out.txt` go in as rows of the same case table. The round trip is unchanged.

**Follow-up (not in this package):** texture `getCRC`, the draw-time slots and `encode_targets`, which are needed for an exact material-to-program answer; and reading `bsstate` from the `.mrl` for the makeup composite.

## Not verified
- The exact program the makeup and the skin bind: 0 hits for `mk120000`, for the reasons in §3.
- What the PC SHADER's words 1–3 mean, and PASS words 6, 8 and 9.
- SHADER_DESC, SHADER_CODE and SHADER_PARAMINFO bit positions: given by the LSB-first rule, not read from their own DIEs.
- Whether the makeup draws in pass 0 (forward) or in the G-buffer passes.
- `out/mfx_probe.out.txt` holds the traceback from the probe's first version, which used the wrong kept-byte base. I fixed the script (`− 0x18`), but its output was not regenerated. `walk_core.py`, which produced the hits, has the correct base.

## Files
Under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep11-037-shader-pick/scripts/`:
- `regenerate.sh` rebuilds `out/`. It deletes the bulky exports (`out/mfx`, `out/mk120000`, `out/pl000000_00`) when it finishes; I already removed them.
- Scripts: `spkg_shaders.py`, `spkg_pick.py`, `spkg_ia.py`, `mfx_probe.py`, `walk_core.py`, `walk.py` (superseded by `walk_core.py`), `scan_defaults.py`, `material_pick.py`, `material_brute.py`, `reached_slots.py`, `dti_name.py` (not run: B121 was checked inline).
- Outputs in `out/`:
  - the disassembly of `calcShaderID`, `addShaderCRC`, `requestShader`, `initObjectTable` and `alpbld_newInstance`;
  - `dwarf_PASS.txt` and `dwarf_FUNCTION.txt`;
  - the `*.out.txt` results cited above.
