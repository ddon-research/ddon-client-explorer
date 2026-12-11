# plan-SHADER-PICK-2a handoff (037 B2066)

**Branch:** `shader-pick-2a` in `D:/ddon-client-explorer-wt/core-1`, from explorer main 7050c64. The tip, the merge-tree and the gate are in the handback.

## Step 1: the three candidates compared

**Finding:** programs 1835, 2007 and 1879 compute the albedo and the alpha identically. They differ only in the lighting they add. So EDIT-COLOR-APPLY-2 can bake the makeup without knowing the pick; mark it "not proven" until the pick is settled.

**How:** the explorer's `shader hlsl` (the main-release build, Dec 2) on `D:/DDON_02030004/nativePC/sa/DX9/root/sc/DX9/root.spkg`, run with `--program N` for each program. The output is under `target/scratch/shader-pick-2a/hlsl/` in the agent worktree: `1835_ps_003ccf78.hlsl`, `2007_ps_004634b0.hlsl` and `1879_ps_003f72f4.hlsl`.

**None of them writes a G-buffer.** All three are forward-lit pixel programs with one output, `oC0 : COLOR0`: lighting, fog, outline and dissolve, with no MRT. 1835 l.61, 2007 l.50 and 1879 l.46 show the signature.

**Albedo.** The block is the same text in all three; only the register names differ (1835 l.158–174, 2007 l.147–163, 1879 l.138–154):
- `a = tex2D(tAlbedoMap)` and `b = tex2D(tAlbedoBlendMap)`, read at the same UV;
- `base = a.rgb² * Globals.packed0.yzw`, the albedo colour constant;
- `col = lerp(base, b.rgb² * fAlbedoBlendColor.rgb, b.a * fAlbedoBlendColor.w)`;
- then the character-edit detail layer: `col = lerp(col, ex.rgb², ex.a * fDDMaterialFactor.x)`, with `ex = tex2D(tDDMaterialAlbedoMapEx, uv * fDDMaterialUV.z + fDDMaterialUV.xy)`.

**Alpha.** The chain is the same in all three:
- `alpha = max(a.a, b.a) * vertex alpha (v1.w) * CBMaterial.packed0.w * fGlobalTransparency`;
  - 1835: l.166, l.174, l.345;
  - 2007: l.155, l.163, l.311;
  - 1879: l.146, l.154, l.315;
- then `oC0.w = saturate(alpha * k + CBDissolve.z)`, after the dissolve clip (1835 l.366, 2007 l.332, 1879 l.336).

**The differences, lighting only:**

| Program | Lights | Light inputs | Output |
|---|---|---|---|
| 1835 | two directional, `sLightParamDL0` and `sLightParamDL1` (l.210) | `tLightMaskMap`, `tLightAccumulationTexture0` (l.175) | √(colour × `CBHDRFactor`) (l.367) |
| 2007 | one directional, `DL0` | same as 1835 | same as 1835 |
| 1879 | one local light, `sLightParam0` with range matrix and attenuation (l.157) | no light mask, no accumulation | colour without the HDR factor (l.329) |

- 1835 against 2007: `diff` of their `main` bodies differs only in the DL1 block.
- So what chooses between them is the scene's light set, a draw-time light slot, not the material or its textures.

**Blend.** None of the programs reads the target or blends. Each only writes alpha to `oC0.w`. The composite over the face is the pipeline's blend state:
- the material's `bsstate`, MATERIAL-BLEND-1's BSBlendAlpha;
- `nDraw::MaterialStd::beginDraw` binds `pdraw->mContext.dstate.pbstate` from a blend state slot (`states[389]`, or `states[422]` in the overlap pass). This is in SHADER-PICK-2-PREP's `out/MaterialStd_beginDraw.ps4.c`.

## Step 2: the known inputs (explorer `crates/ddon-client/src/shader_package/key.rs`)

**Textures:**
- `texture_crc(format, TextureUsage)`: the PC decode-mode map (`PC_DECODE_MODES`), plus 0x80 for the sRGB formats (`PC_SRGB_FORMATS`) unless the texture is a render target.
- `ps4_texture_crc(format)`: the PS4 map (`PS4_DECODE_MODES`).

**`DrawState`**, with fields `weights`, `inputlayout`, `scene_pass`, `lambert`, `color` and `encode_targets`:
- `choices()`:
  - FSkinning and FSkinningPF from the weight count: 1, 2, 3–4, and more, with the bridge layout 0x2f55c03d taking the 4-weight functions;
  - FDeferredLightingEncodeParameter from the scene pass: Overlap for 15, HalfLambert or its own function otherwise;
  - FLinearColor: SRGB or its own function.
- `technique_pass()`: 2 for scene pass 17, otherwise 1.
- `apply(effect, &mut States)` sets each slot through `States::set_function`.
- `head()` builds the request head.

**Rows** (`crates/ddon-client/tests/shader_pick.rs`):
- Texture crcs: dummy_NM → 3, dummy_MM → 5, mk120000_000_BM → 0 as a render target and 0x80 when loaded; the sRGB format 47 → 0x98 / 0x18; unmapped formats → 0; the PS4 rows.
- **Every slot crc that `uBaseModel::setPrimState` and `MaterialStd::beginDraw` write, recomputed from the names** at the client's indexes:
  - FSkinning: 0xF68AC50C, 1998787853, 567784719 and 0x8A480511;
  - FSkinningPF: 0xC2EFC514, 1128666389, 561448215 and 0x8AE8B519;
  - Encode: 0x9AC506FA and 0x86C276F9;
  - FLinearColorSRGB: 0x45EF7401;
  - all match.
- A draw in an effect file without these slots is refused as `UNRESOLVED_HANDLE`.
- PREP11's 9 system hits: the conformance rows in `conformance/shader_pick.rs`, unchanged and still run by the gate.

## No table-hit canary for a material

SHADER-PICK-2-PREP found 0 of about 1.1 billion ids for every character material, so the gap is systemic. A material's request gets no table canary until a run-time capture settles it: log the words that PC `calcShaderID` (`sub_1571560`) receives for Leo's makeup draw.

## State (2026-12-03, ready to merge)

- Explorer tip: `shader-pick-2a` at 22be556 (signed): the package's commit 5d68c12, then two merges of main, e21265c (main 7332310) and 22be556 (main 7d65663). The tree is clean.
- `git merge-tree --write-tree main shader-pick-2a` = 82d7549c, the tip's own tree, with no conflict. Against main the branch changes `crates/ddon-client/src/shader_package/key.rs` (+197) and `crates/ddon-client/tests/shader_pick.rs` (+141) only.
- **The gate on 5d68c12** (`cargo xtask check` with `DDON_CLIENT_DIR`):
  - schemas 0.4 s, lint 53.9 s, deny 10.8 s and coverage 328.8 s passed;
  - the release conformance step ran past 45 minutes and was stopped there, as the brief rules. 133 of ddon-cli's 135 tests had passed, with 0 failures, among them the unread ratchet, `shader::`, the 11 `shader_pick::` tests and both loose-file tests. Still running at the stop: `dependencies::leo_s_models_export_with_the_client_alone` and `model_gltf::every_model_round_trips_through_gltf_byte_for_byte`. `ddon-client-fs`'s conformance suite had not started.
- **On e21265c** (the first merge): `cargo check --locked --workspace --all-targets`, `cargo xtask schemas` (no file changed), `cargo xtask lint`, and in release `shader:: shader_pick:: the_classes_with_files_and_no_reader_only_fall every_loose_file_of_a_known_class_round_trips`: 14 passed, 0 failed.
- **On 22be556** (the tip): `cargo check --locked --workspace --all-targets`, `cargo xtask lint`, and in release `shader:: shader_pick:: the_classes_with_files_and_no_reader_only_fall`: 13 passed, 0 failed (23.8 s of tests).
- No full `cargo xtask check` ran on a merged tree, and the conformance step never ran to its end on any tree.

## Follow-ups
- The run-time capture of `calcShaderID`'s words (settles `encode_targets`, the PC texture usage and the systemic gap).
- Then a material canary: mk120000 material 0 through `DrawState` and the texture crcs to `Package::shader`.
- FAlphaTest from the material's flags; the condition under which beginScene picks FLinearColorSRGB.
- Which of 1835, 2007 or 1879 draws depends on the scene's lights; it does not change the albedo or alpha.
