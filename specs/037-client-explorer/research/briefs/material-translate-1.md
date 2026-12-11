Slots: none.

# Brief: plan-MATERIAL-TRANSLATE-1: `model export` writes the game's materials: specular, roughness, the colour mask per colour set as `KHR_materials_variants` (037 B71)

Role: implementer, plan-MATERIAL-TRANSLATE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02, on the n0005 sample: "The chains across his armor have black rectangular backgrounds. Same for his belt"; the armour is colourless. The black rectangles are MODEL-IBM-1's (alpha MASK, merged before you). The colour is this package's: the montage's colour set, through the material's colour mask, baked into the base colour, each set a variant a viewer cycles. Blender is a preview; the acceptance is a Rust check.

## Refresh (coordinator, 2026-12-02 ~08:45Z): read this first; it overrides the sections below where they differ

- **Worktree:** the core lane's `D:/ddon-client-explorer-wt/core-1` (not `material-1`), by reuse: `git -C D:/ddon-client-explorer-wt/core-1 switch -c material-translate-1 main` (main 3a8989d: MODEL-EFFECT-PATH-1 and MATERIAL-STATES-1 merged). Its target stays in the worktree; D must keep over 20 GB free.
- **The alpha rule changed** (MODEL-EFFECT-PATH-1, B114, in `model_skin.rs`): BLEND when the blend state blends; otherwise MASK at `(ref + 1)/255` for GREATER, `ref/255` for GREATER_EQUAL, OPAQUE for ALWAYS, `MaterialMap::alpha_warning` for others. "What is already done" below describes the older cutoff: keep the new rule, do not move it.
- **Names come from MATERIAL-STATES-1** (B69): `Materials::named(material, &EffectNames) -> NamedMaterial` (`EffectNames::new(&Effect)` once per effect file): `functions` (`FAlbedo=FAlbedoMapAddColorMask`), `textures` (`tColorMaskMap`), `constants` by `<buffer>.<member>`. `CBColorMask.fColorMaskRate` and `fColorMaskThreshold` hold **3** values (the effect file sizes them 3 words). Build every rule on `NamedMaterial`, never on state positions.
- **The colour set** is MONTAGE-COLOR-1's `color_set(ItemColor {model_parts, color_no}, material_count)` (B70); reach the `.mrl` material through the model's material **name** (`Materials::find`), never by position: 322 of 1,944 models order them differently.
- **Check on Leo:** ab210000 material 0 is DDMrlStdEstObj, `tColorMaskMap` `…_0_CMM`, fColorMaskRate [1,1,1], fColorMaskThreshold [1,1,0.9], fShininess 30, fSpecularColor [1.166716, 0.974181, 0.540976]; Leo's pieces pick colour set 20. Re-render Leo's armour in Blender 5.3 headless with LEO-PREVIEW-2's scripts (`specs/037-client-explorer/research/scripts/leo-preview-2/`, cameras front, chest, belt) into a new `target/explorer-samples/npc-n0005/rust-export-3/`, never over the baseline, and name the sheet a user should see first.

## Where you work

**After MODEL-IBM-1, MATERIAL-STATES-1 and MONTAGE-COLOR-1 have merged.** By reuse in MATERIAL-STATES-1's worktree `D:/ddon-client-explorer-wt/material-1`, on a new branch: `git switch -c material-translate-1 main` from its root. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/material-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/material-translate-1/`.

The explorer's `AGENTS.md` is binding (each rule from the material's or montage's data, never a name; comments as the code is now; tests in `tests/` as rstest tables; no Python in the explorer or its gates). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## What is already done (check, do not redo)

MODEL-IBM-1 writes `alphaMode` MASK with `alphaCutoff = alphatest_ref / 255` where `alphatest` is set, BLEND where the first target's blend is enabled, metallic 0 and the emissive texture (its diff in `crates/ddon-cli/src/model/export.rs`). That matches the ELF (EQUIP-DISPLAY-EVIDENCE-1 rule 10, §5): `alphatest_func` 4 is GREATER; `cDraw::setupDraw` writes `alphatest_ref`/255 to `CBROPTest.fAlphaRef`; the ref byte is PS4 MATERIAL_INFO+0x21 = PC +0x1d. Keep a test row for it.

## The rules you translate

- **Colour mask** (`research/shader-apply-research-1/report.md` §2, pixel program 1929, l.171-188): m = (1 − CMM.rgb) × fColorMaskRate; albedo ×= lerp(1, fColorMaskColor1, m.r); then ×= lerp(1, Color2, m.g) where thr.x − m.r ≥ 0; then ×= lerp(1, Color3, m.b) where thr.z − m.g ≥ 0 and thr.y − m.r ≥ 0. Colours are squared on read and the output square-rooted (gamma 2.0, l.155, l.348-354).
- **The colour set** (MONTAGE-COLOR-1's `color_set`, ELF rule 3): ColorNo 0-based and wrapping, < 0 none, modelType 9 its own `modelColor`; each set gives `CBColorMask.fColorMaskColor1..3`, `$Globals.fSpecularColor`, `CBMaterial.fReflectiveColor` per material slot.
- **Specular:** `pow(N.H, fShininess) × fSpecularColor`, masked by the specular map's `.y` (MM) (l.231-232).

## Do

1. **Measure first:** after MODEL-IBM-1, `crates/ddon-cli/src/model/export.rs` is near the 800-line pin: move the glTF material building into a new `crates/ddon-cli/src/model/materials.rs` (split by concept, no behaviour change, the round trip unchanged), then count over every PC model the materials with a `tColorMaskMap`, with `fShininess`, with a montage of the same path, and the montages' `color_num` (the variant count per model).
2. **Base colour per set:** for a material with a colour mask and a montage, each colour set gives a baked base-colour PNG (albedo × the three tints, in gamma 2.0) and a glTF material; `KHR_materials_variants` (gltf-json 1.4.1's feature of that name: add it to the workspace `gltf` features) maps each set to its material, the default the set `--color <N>` names (else set 0). A model without a montage keeps one material.
3. **Specular and roughness:** `KHR_materials_specular` (the feature of that name): `specularColorFactor` = fSpecularColor; the MM map's `.y` written as the `specularTexture`'s alpha. Roughness from fShininess by a stated conversion (decision C2 in the report; the raw value in extras either way).
4. **The raw states in extras:** the material's named states (MATERIAL-STATES-1) under `extras.ddon.states`, so no value is lost. The `obj_b_BM` matcap (`tAlbedoBlendMap` with `FUVViewNormal`, added to the albedo by the view-space normal) depends on the view, so it is not baked: its map and `fAlbedoBlendColor` go to extras and the sidecar lists it as not applied, unless the coordinator rules otherwise (decision U1 in the report).
5. **The montage input:** `model export --montage <.dmt>` and `--color <N>`; without `--montage`, the `.dmt` of the model's path beside it or in its own archive. RESOLVE-1 later finds it through the index; keep the lookup in one function it can replace.
6. **Data checks reported as warnings:** the material order against the `.mrl` (MONTAGE-COLOR-1's warning; when the `.mod`'s order differs, the variant is still written by COLOR_INFO.index and the warning names the model); a colour set whose `index` is past the model's material count.
7. **Tests** (rstest, synthetic models, `crates/ddon-cli/tests/model_materials.rs`): no mask; a mask with one, two and three regions and each threshold boundary; ColorNo −1, 0, past `color_num`; modelType 9; the alpha MASK row; a material with no montage.

## Files

New `crates/ddon-cli/src/model/materials.rs`, `crates/ddon-cli/src/model/export.rs` (the move out), `crates/ddon-cli/src/model.rs` (`--montage`, `--color`), `crates/ddon-cli/src/model/sidecar.rs` (the chosen set, optional field with `#[serde(default)]`), `Cargo.toml` (the two gltf features), new `crates/ddon-cli/tests/model_materials.rs`, `crates/ddon-cli/tests/conformance/model_gltf.rs` (the checks), the README's `model export` row. **Coupling:** TEXTURE-RESOLVE-1 and RESOLVE-1 also edit `model.rs` and `sidecar.rs`; whichever lands second rebases (additive arguments and fields).

## Done

- Step 1's counts.
- **ab210000 with ColorNo 20** (`armor/ab210000_00/obj/ab/ab210000/model/ab210000_00.mod`), checked in Rust: 21 variants (measured: `research/shader-apply-research-1/report.md` §3, `color_num` 21); the default variant's baked texels at fixed sample points equal the formula over the CMM and NUKI texels and set 20's constants within 1/255; alphaMode MASK at 120/255; the document valid through the `gltf` crate; the chains and the ac260000 belt cut out.
- 14,048 PC models still round-trip byte for byte.
- One Blender EEVEE preview of Leo's ab210000 for the receipt (`research/scripts/npc-sample-1/blender_parts.py`, `DDON_ENGINE=BLENDER_EEVEE`), compared by eye with route A's render (`research/shader-apply-research-1/report.md` §4); the Khronos validator if installed, never a gate.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
