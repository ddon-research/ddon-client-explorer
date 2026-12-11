Slots: none.

# Brief: plan-MODEL-IBM-1: `model export`'s skin, alpha and draw mode follow the model's data; every export imports in Blender (037 B63)

Role: implementer, plan-MODEL-IBM-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02, importing the NPC n0005 sample in Blender: "This looks very broken"; only the joints showed. The exported skins carry MT's inverse bind matrices, which hold the vertex dequantisation: IBM_MT = inv(W) · T(bbmin) · S(extent). That is exact on every joint of all 15 sample models (B63). The coordinator found three more faults:
- every material is exported OPAQUE, although the albedo PNGs carry alpha;
- the body's shadow-caster proxy (lod 255, 400 vertices) is exported as visible geometry;
- the combined sample showed the Pawn crack parts.

The crack parts belong to plan-PARTS-DISPLAY-1, not here.

## Where you work

**After CRATES-1 has merged**, in the kept explorer worktree `D:/ddon-client-explorer-wt/model-vertex-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c model-ibm-1 main`, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1`. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-ibm-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. Each rule is decided from the model's or material's data (a matrix, a blend state, a bit field), never from a name. Tests drive public entries. Never push; never write into the client folders. MODEL-IMPORT-FOLLOWUPS-1 runs after you in this worktree and edits the same import files.

## Do

1. **Measure first** (a conformance print over the 14,048 PC models). Count:
   - the joints whose stored inverse bind matrix equals inv(W) · T(bbmin) · S(extent) within 1e-4, and the joints where it does not, by model;
   - the materials whose `alphatest` bit is set, and those whose blend state is not opaque. Use the material's blend-state handle against the effect file's states; name the field you used;
   - the primitives with the field value that marks the body's `OBJ_Shadow__` proxy. Candidates: `lod` 255, the material's technique or draw mode. Take the field that singles out shadow-only geometry, and count how many primitives it marks, by field value.
2. **Skins.** Export writes IBM = inv(W), the stored matrix with the dequantisation divided out. Import rebuilds MT's matrices from the model's own bounding box, so the unedited round trip stays byte for byte. Where step 1 found a joint that does not fit the rule, keep its stored matrix in the sidecar.
3. **Alpha.** Each glTF material's `alphaMode` follows the MT material:
   - `MASK` with `alphaCutoff = alphatest_ref / 255` where `alphatest` is set;
   - `BLEND` where the blend state blends;
   - else `OPAQUE`.
4. **Shadow-only geometry.** Primitives step 1's field marks as shadow-only are kept in the document as a node that is not in the scene, with the sidecar recording which. The round trip keeps them, and a viewer does not draw them.
5. **Tests** (a new `crates/ddon-cli/tests/model_skin.rs`, rstest tables):
   - W · IBM = I on every exported skin of synthetic models, one row per quantisation class: unit, scaled, offset;
   - an unedited round trip stays byte for byte;
   - alphaMode, one row per class: none, alphatest, blend;
   - shadow-only geometry is kept out of the scene and back after import.
6. **Blender:** re-export the n0005 sample's 15 models and run `C:/Tools/blender-5.3/blender.exe -b --factory-startup --python C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/npc-sample-1/blender_probe.py -- <gltf>` on each. Every evaluated mesh's bounds must lie inside the model's bounding box, and the body inside its bone heads' extent within 10%. Also run the Khronos glTF validator. Check why the textured render is very dark (the base colour map chosen, sRGB, or only the missing palette tints) and name the cause.

## Files

`crates/ddon-cli/src/model/{export,document,attributes,invert,import}.rs`, `crates/ddon-cli/src/model/sidecar.rs` (only an optional field for kept matrices or shadow-only primitives), new `crates/ddon-cli/tests/model_skin.rs`, `crates/ddon-cli/tests/conformance/model_gltf.rs`, and the README's `model export` row. Not `crates/ddon-cli/tests/models.rs` and not `model.rs` or `model/textures.rs`: TEXTURE-RESOLVE-1 edits those.

## Done

- Step 1's counts.
- 14,048 of 14,048 models still round-trip byte for byte.
- W · IBM = I on every exported skin.
- The 15 sample models import in Blender with bounds inside their boxes, the probe's output given.
- The validator is clean.
- The dark-render cause is named.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
