
Summary:
1. **Texture `getCRC()`** is settled from the code on both builds. A loaded texture's `mCRC` is `(misc_flags >> 12) & 0xff`, which `nDraw::Texture::init` sets from the texture's format. The PC map differs from the PS4 map. For the makeup's textures on the PC: `dummy_NM` (format 31) gives 3, `dummy_MM` (25) gives 5, and `mk120000_000_BM` (24, BC3 sRGB) gives 0, or 0x80 if the PC's sRGB bit applies (that branch is not settled).
2. **`encode_targets`** is a run-time value, not a file field. `cDraw::setRenderTarget(s)` builds it from the bound render-target views' `mMiscFlags`, and it is 13 when no target is bound. I could not find statically which flags the PC's G-buffer targets carry.
3. **Draw-time slots:** I found the code and the value for each slot a plain skinned character draw sets. The PC's `.mfx` uses the same object indexes as the PS4, and its version of `setPrimState` writes the same state-crc constants, so the PS4 facts carry over to the PC. For the makeup (IASkinTB8wt, 8 weights), FSkinning is FSkinning8WeightBranch and FSkinningPF is FSkinningPF8WeightBranch. The other slots stay at their defaults, except FLinearColor (beginScene sets it to SRGB) and FDeferredLightingEncodeParameter (set per draw pass).
4. **Program per pass: not found.** With these inputs, 0 of about 1.1 billion request ids match `root.spkg`, for the makeup and equally for all 19 of Leo's body materials. So the gap is not specific to the makeup: some input is still wrong for every character material. Each candidate program (1835 / 2007 / 1879, shaders 429 / 3181 / 5293) has exactly one table id.
5. **The question that would settle it:** what words does the PC client's `calcShaderID` (PC `sub_1571560`) receive for Leo's makeup draw? Logging its arguments and word buffer at run time would answer all three inputs at once.

---

# plan-SHADER-PICK-2-PREP: the shader request's three unknown inputs (037 B2066)

Read-only, 16:21–16:46. Inputs:
- **PS4:** a private copy of the IDA 9.5 database, `C:/ddon-dwarf-reconstructor-rust/target/ida/shaderpick2/DDOORBIS.elf.i64`. I checked `get_idb_path`, that it is 64-bit and that the image base is 0. Nothing was renamed, retyped or saved.
- **PC:** the read-only decompiled dump `D:/research/DDON-binaries/IDA9.5/PC_DDON_03040008/2022_01_29_DDO_DUMP_FIX.exe.c`, searched with `rg`/`sed`. I did not open the PC `.i64`. These are leads from decompiled text.
- **PC client files:** `D:/DDON_02030004/nativePC` (`root.spkg`, `DDOShaderPackage.mfx`, and the makeup and `dummy_*` textures).
- **Leo's body:** `target/scratch/npc-n0005/arc/Human/obj/pl/pl000000/model/*.tex`.
- **Tools:** the explorer release `target/explorer/main-release/release/ddon-client-explorer.exe` (`export --to json`), and PREP11's `walk_core.py` as the walk and hash.
- **Not used:** SHADER-PICK-1's `key::request_words`. I did not build the explorer.

## 1. Texture state: `getCRC()`

**PS4 ELF (IDA):**
- **The value.** `nDraw::Texture::init` (0x1161aa0):
  - It first ORs the format's decode mode into `misc_flags` (jump table at 0x1161b79).
  - Then at 0x1161cac/0x1161cb6, `bextr ecx, r10d, 0x80c` and `mov [this+mCRC], ecx`, so `mCRC = (misc >> 12) & 0xff`.
- **The PS4 map:**

| Format | Decode mode → `mCRC` |
|---|---|
| BCX_GRAYSCALE (25) | 0x4000 → 4 |
| BCX_NM1/NM2 (30/31) | 0x2000 → 2 |
| BCX_RGBI (32/35) | 8 |
| BCX_RGBY (33/36) | 9 |
| BCX_NH (37) | 0xf |
| BCX_RGBNL (41) | 0x14 |
| BCX_YCCA (42) | 0x15 |
| BCX_YCCA_SRGB (43) | 0x16 |
| BCX_SRGBA (47) | 0x18 |
| any other format | 0 |

- **The sRGB bit (0x80000).** It is added only when `(mUsageType|4)==6`, that is, for render targets and display buffers.
- **A loaded texture.** `rTexture::load` (0x11e1ee0) builds it through `Texture::Texture_0` (0x1162640) with `USAGE_DEFAULT` (0) and `misc_flags` 0 (8 for a cube). So its `mCRC` is the format's decode mode.
- **`mCRC` starts at 0.** The `Resource` constructor (0x115dc00) sets `mCRC = 0`.
- **`calcCRC` does not touch textures.** `Resource::calcCRC` (0x115dc90) is called only by the Blend, DepthStencil, Rasterizer, Sampler and InputLayout state constructors. This is why there is no texture `setCRC`.
- **Where the state crc is set:**
  - `Material::setTexture` (0x1166c44): `state.crc = ptex->mCRC | handle & 0xFFFFF000`.
  - `rMaterial::loadEnd` (0x11d3bf0): `*p_crc = mpTexture->mCRC | (slot & 0xFFFFF000)`.
  - For functions, `rMaterial::loadEnd` sets `crc = (f & 0xFFF) | ((f ^ slot) & 0xFFFFF000)`, which confirms PREP11's XOR rule.

**PC (`.exe.c`):**
- **Texture init is `sub_16888A0`** (l.3504245). Its format switch differs from the PS4's:
  - 15 → 0xA000, 25 → 0x5000, 30 → 0x1000, 31 → 0x3000;
  - 32/35 → 0x8000, 33/36 → 0x9000, 37 → 0xF000;
  - 41/42/43/47 → 0x14000/0x15000/0x16000/0x18000.
- **`mCRC` (PC `this+12`)** is `(unsigned __int8)(misc >> 12)`.
- **The sRGB formats** (9, 20, 22, 24, 35, 36, 40, 47) set `isSRGB`.
  - When the usage (`this+16`, set by `sub_18084B0`) is not 2, the PC ORs in 0x80000, so `mCRC` gets 0x80.
  - I did not read the usage that the PC's `rTexture::load` passes, so the 0x80 is unsettled.
  - The PC constructor `sub_1687630` passes the usage on to `sub_18084B0`.
- **The makeup's values on the PC.** Formats, from the explorer's JSON export: NM 31, BM 24, MM 25.
  - tNormalMap word: `0x22660000 | 3`;
  - tAlbedoMap and tAlbedoBlendMap: `slot | 0` (or `| 0x80`);
  - tSpecularMap: `slot | 5`, which only pass 0 reaches.
- **Verdict:** the value comes from a file field, the `.tex` format byte, through a fixed map. The PC map is in the PC dump, not in DWARF.

## 2. `encode_targets`

**PS4 ELF:**
- **`cDraw::setRenderTarget`** (0xe57fb0; 0xe5806b–0xe58093):
  - `v = ((rtv.mMiscFlags >> 20) & 0xf) | ((rtv.mMiscFlags >> 8) & 0xf0000)`. The mask is the immediate 0xf0000, which IDA shows as `offset cMenuBase__isUpdateTab`.
  - It is 13 when there is no target, and stored at `mContext.encode_targets` (cDraw+0x23c).
- **`cDraw::setRenderTargets`** (0xe5b200) ORs each target `i`'s value shifted left by `4*i`.
- **The request.** `cDraw::setupDraw` (0xe518d0, call at 0xe522b6) passes `mContext.encode_targets` to `requestShader`.
- **Where the bits come from:**
  - **Encode mode (bits 20–23):** `Texture::setEncodeMode` / `getEncodeMode`, mask 0xF00000. Its only xref is `createProperty`.
  - **Texture init** adds 0xB00000 for some formats, and 0x500000 to some encode modes when the usage is 2 (render target). Both apply on the PS4 and on the PC.
- **Verdict:** a run-time state, decided by the render-target views the G-buffer pass binds. I did not settle the PC G-buffer targets' flags.
- **Enumerated:** 0..0xfffff on the makeup (18 slot combinations × 3 passes) and on Leo body material 0: 0 hits.

## 3. Draw-time slots

All addresses are in the PS4 ELF.
- **Indexes carry over to the PC.** The PC `.mfx` gives the same object indexes as the PS4 code: FLightMask 1420, FSkinning 1290, FAlphaTest 1075, FLinearColor 1024, FDeferredLightingEncodeParameter 1784, FLighting 1372, FColorModifier 1505, FMorph 1562, FWorldCoordinate 1564.
- **The PC writes the same constants.** PC function 0x0154EBC0 (`.exe.c` around l.3302440–3302520) writes the same literals 0x53E4E6F1, 0x20ED86F2, 0x845366EF and 0xF75A06F0 to the FLightMask state.
- **How the constants were found** (`scripts/ida_slot_constants.py`, `out/ida_slot_constants.imm.out.txt`, 123 immediates): every immediate equal to a slot's handle or to a `(slot^function)<<12|index` crc, named by JAMCRC of the PC `.mfx` names.

| Slot (PS4 index) | Set by | Value for a plain skinned model |
|---|---|---|
| Defaults | `sShader2::initShader` 0x127acc0: a function's crc is its own index; every other kind is 0 | — |
| FSkinning (1290), FSkinningPF (1298) | `uBaseModel::setPrimState` 0xe6acb0, from the primitive's weight count `(pp[2]>>3)&0x1f`: 1 → 1Weight; 2 → 2Weight; 3–4 → 4WeightBranch; else → 8WeightBranch, or 4WeightBranch for layout 0x2f55c03d | IASkinTB8wt: FSkinning8WeightBranch (crc 0x8A480511), FSkinningPF8WeightBranch (0x8AE8B519). Fixed by the mesh |
| FMorph (1562) | same function: layouts 0x2f55c03d / 0x4325a03e → FMorphPosition (0x5CC2D61B) | default |
| FLightMask (1420) | same function (Enable, RTSolid0/1, RTTransparent0/1) | not reached by passes 1–2 |
| FAlphaTest (1075) | `cDraw::setupDraw`: material flags word +0x18 (bit 8 = enable, bits 9–12 = function, bits 14+ = ref, via `Material::setTechniqueState` 0x11691f0) → `dword_1C1CC50[func] ^ 0x84F11000`; AlphaToCoverage variants 0xCE03A43C / 0xCD3AD43D | default when the material's alpha test is off (I did not read the makeup's flags) |
| FLinearColor (1024) | `cDraw::beginScene` 0xe53042 → FLinearColorSRGB (0x45EF7401) | SRGB; the condition was not read |
| FDeferredLightingEncodeParameter (1784) | `MaterialStd::beginDraw` 0x116c100: draw pass 15 → Overlap (tech pass 1); 17 → GBUFFER_TRANS (tech pass 2); other → GBUFFER (tech pass 1), HalfLambert when material bit 63 and scene attribute 0x200000 | default (GBUFFER) |
| Tangent pass (technique pass 0) | same function, pass 1: FLighting = FBump (0xDC240582), FColorModifier = FTangentModifier (0x88F81891), slots 1420/1402/1392/1479/1433/1473/1483/1493 reset to default | — |
| FWorldCoordinate (1564) | only uScrModel, cSwingModel, cPrim, uModel or sBakingJointOrder special cases | default |
| FDissolve | `uBaseModel::setCommonState` → FDissolveTexture while fading | default |
| FFog, FBlendFog | `sScene::setFogState` → Uber (per scene) | pass 0 only |
| FDeferredLightingEncodeNormal | no write found; `sRender::mDeferredLightingNormalType` is 0 (constructor), and only `createProperty` sets it | default |
| `mReferenceFunction` and `mUseReferenceShader` | written only by `sShader2::createProperty` | none |

## 4. Request ids for the makeup: 0 hits

**The check of the fast route** (`scripts/check_fastcrc.py`):
- PREP11's canary (TSystem pass 1 → shader 5362) still reproduces.
- The zlib high half equals `walk_core.ident`'s high half.

**Probes**, all on `root.spkg` and the PC `.mfx` JSON. Every one found 0 hits:

| Script | What it tried | Ids tried |
|---|---|---|
| `makeup_probe.py` | PS4 texture values, slot combinations, et 0..255 | 414,720 |
| `makeup_wide_et.py` | et 0..0xfffff, PS4 and PC texture maps | 56,623,104 |
| `brute_defaults.py` | 1,327 single and paired slot choices (by name prefix) × 3 texture maps (8,088 tails) | 2,070,528 |
| `brute_any_function.py` | each reached default slot set to any of 1,814 functions (288,615 tails) | 73,885,440 |
| `product_probe.py` on mk120000 | full product of 11 slots incl. FJointMatrix and the tangent pass (76,032 tails) | 19,464,192 |
| `product_probe.py` on Leo body material 0 | same product without the tangent-pass slots (31,680 tails) | 40,550,400 |
| `material_any.py` | all 19 Leo body materials × 76 layout heads × one-slot variants | 188,160,000 |
| `body_wide_et.py` on Leo body material 0 | et to 0xfffff | 150,994,944 |

**Counts in `root.spkg`:**
- Shaders 429, 3181 and 5293 each have exactly 1 table id.
- 51 shaders use ia 17; together they have 54 ids.

**What the 0 hits mean:** the request rule finds the default-state system techniques (PREP11's 9 hits) but no character material at all. So the missing step is systemic: an input, or a word, in the material techniques' requests on the PC.

**Ranked guesses:**
1. A draw-time slot whose PC value comes from handle tables at run time. The PC builds `(handle ^ 0x84F11FFF) & 0xFFFFF000 | idx` at run time, so static constants miss it. It could also be several slots changed at once, which the probes did not cover.
2. The G-buffer `encode_targets` combined with (1).
3. The PC texture usage (the 0x80 bit), or a texture creation path I did not read.

I did not try triples, or et above 0xff, together with the any-function search.

## 5. The question, and where to look

**Question:** what words does the PC `calcShaderID` (`sub_1571560`, `.exe.c` l.3321497; FNV `sub_15714F0`, walk `sub_1571100`) receive, through `a2..a5`, for the makeup's draw?

**Ways to answer it:**
- **Run time:** a logging breakpoint (x32dbg or Frida) on `sub_1571560` on the PC client in the town, filtered on `a4[0]` = IASkinTB8wt (`0xbb424xxx`). It gives all three inputs and the id at once.
- **Statically:** on the PC `.i64` (private copy):
  - the PC `cDraw` G-buffer target creation (the encode mode in `mMiscFlags`);
  - the PC handle table that `setPrimState` and `setCommonState` read (`*(a2+16)+14200…`).

## 6. Draft package line (explorer)

`SHADER-PICK-2a`, in `shader_package/key.rs`, about 150 lines.
- **`texture_crc(format, Usage) -> u32`**, with the PC map from §1.
  - Canary table: dummy_NM (31) → 3; dummy_MM (25) → 5; mk120000_000_BM (24) → 0, or 0x80 with usage other than render target.
  - The PS4 map as a separate table of rows.
- **`DrawState`:**
  - FSkinning and FSkinningPF from the primitive's weight count and layout (rows 1, 2, 3, 4, 8 and the bridge layout 0x2f55c03d);
  - FDeferredLightingEncodeParameter from the draw pass (15 / 17 / other);
  - `encode_targets` as an explicit argument.

`Package::shader` for a material waits for the §5 capture. Until then there is no table-hit canary: the canary rows are the decoded crc constants (FSkinning8WeightBranch = 0x8A480511, …) recomputed from names, plus PREP11's 9 system hits.

## Not verified
- Which PC usage `rTexture::load` passes (the 0x80 bit), and the PC G-buffer targets' `mMiscFlags`.
- The makeup material's alpha-test flags, and the condition under which `cDraw::beginScene` sets FLinearColorSRGB.
- That the PC `.exe.c` dump names the same functions as the current PC `.i64`. I read the decompiled text only.
- Which pass the makeup draws in (GBUFFER, GBUFFER_TRANS or Overlap).

## Files
Under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-pick-2-prep/`:
- **`scripts/`:**
  - `ida_slot_constants.py` (run through IDA's `execute_python`)
  - `makeup_probe.py`, `makeup_wide_et.py`, `brute_defaults.py`, `brute_any_function.py`, `product_probe.py`, `material_any.py`, `body_wide_et.py`
  - `check_fastcrc.py`, `debug_walk.py`, `annotate_tail.py`, `pc_slot_patterns.py`
- **`out/`:**
  - each script's `*.out.txt`;
  - `uBaseModel_setPrimState.ps4.c` and `MaterialStd_beginDraw.ps4.c` (decompiled text);
  - `pc_slot_*`, `tex_formats.tsv`.
- **Bulky exports for you to judge** (left in place; the brief forbids deleting by hand): `out/mfx/DDOShaderPackage.mfx.json` (3.8 MiB), `out/tex/` and `out/tex_pl/` (texture JSON plus `.pixels` sidecars, about 5.8 MiB).
- **IDA copy:** `C:/ddon-dwarf-reconstructor-rust/target/ida/shaderpick2/`.

I could not write `report.md` myself (the report-file refusal), so this handback is the report.

**The three inputs:**
- **Texture `getCRC`:** the format's decode mode. On the PC: NM 3, MM 5, BM 0 (or 0x80).
- **Draw-time slots:** FSkinning8WeightBranch and FSkinningPF8WeightBranch from the mesh; FLinearColor SRGB from beginScene; FDeferredLightingEncodeParameter from the draw pass; the rest at their defaults.
- **`encode_targets`:** a run-time value from the bound render-target views' `mMiscFlags`, 13 with no target.

**Program per pass: still missing.** 0 hits for passes 0, 1 and 2, and for every Leo material. The step that still misses is the PC request's actual word list for a character draw. Settle it with a run-time capture of `sub_1571560`.
