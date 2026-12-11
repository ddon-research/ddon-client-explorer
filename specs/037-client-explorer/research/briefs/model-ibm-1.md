Slots: none.

# Brief: plan-MODEL-IBM-1: `model export`'s skin, alpha and draw mode follow the model's data; every export imports in Blender (037 B63)

Role: implementer, plan-MODEL-IBM-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02, importing the NPC n0005 sample in Blender: "This looks very broken"; only the joints showed. The exported skins carry MT's inverse bind matrices, which hold the vertex dequantisation: IBM_MT = inv(W) · T(bbmin) · S(extent). That is exact on every joint of all 15 sample models (B63). The coordinator found three more faults:
- every material is exported OPAQUE, although the albedo PNGs carry alpha;
- the body's shadow-caster proxy (lod 255, 400 vertices) is exported as visible geometry;
- the combined sample showed the Pawn crack parts.

The crack parts belong to plan-PARTS-DISPLAY-1, not here.

NPC-SAMPLE-2 and SHADER-APPLY-RESEARCH-1 found three more faults, which are this package's too:
- **Normals:** the vertex decoder reads MT's `S8N` bytes as signed (`crates/ddon-client/src/model/vertex/format.rs`, `Self::S8N => signed8(word) * 1/127`). They are unsigned with a bias of 127: `(b - 127) / 127`.
  - On 704 vertices whose raw bytes the sidecars keep, the biased reading has length 0.999 and |cos| 0.86-0.94 to the surface. The signed reading has 0.42-0.68.
  - 95% of the sample's corners were more than 60 degrees off.
  - Check the tangents' format too.
  - The byte-exact round trip never caught this, because the decode and the encode are wrong together (`research/npc-sample-2/report.md`).
- **Metallic:** every material is written `metallicFactor` 1.0. Write 0. The game's shader has no metalness; roughness and specular are MATERIAL-TRANSLATE-1's (B71).
- **Alpha:** the armour's alpha test is confirmed in the shader (`research/shader-apply-research-1/report.md` §2): blend state `BSSolid`, `alphatest` on, `alphatest_ref` 120, `alphatest_func` 4, and the pixel program discards at or below the reference. The cut-out albedo is the `<model>_NUKI` map. The chains and belt of Leo's ab210000 and ac260000 are the canaries.

**Never leave geometry out of a glTF by dropping its node from the scene list.** Blender imports nodes that no scene lists into an "Orphan Nodes" collection and draws them. That is why step 4 below says "no node".

## Where you work

In the explorer worktree you used for CRATES-1, `D:/ddon-client-explorer-wt/core-1`, on a new branch from main, which holds CRATES-1 (merge f121e24): `git -C D:/ddon-client-explorer-wt/core-1 switch -c model-ibm-1 main`, with that worktree's warm target. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-ibm-1/`.

Do not touch `D:/ddon-client-explorer-wt/model-vertex-1`: TEXTURE-IMPORT-1 is paused there on its own branch.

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
4. **Shadow-only geometry.** ENEMY-RENDER-RESEARCH-1 found the field: a primitive whose `draw_mode` lacks `nDraw::MODE_DEFAULT` (bit 1; shadow casters carry 0xE6C8, both SHADOW_CAST bits) is not drawn in the normal view (`research/enemy-render-research-1/report.md` §2; checked on 3 models, so confirm it over all 14,048 in step 1, including the 0x1020 `IASkinBridge` primitives). Those primitives, and LOD masks without bit 0 by default, get no node at all. Their data stays in the document for the round trip, as accessors no mesh node uses or in the sidecar, and the sidecar records which primitives they are. The round trip keeps them, and no viewer draws them.
4a. **Normals and tangents.** Decode `S8N` biased, `(b - 127) / 127`, and encode it back the same way, so the round trip stays byte for byte. Check each other packed normal and tangent format the effect file's layouts use against the same rule. The conformance run checks every model's normals:
   - unit length within a tolerance;
   - the share of corners more than 60 degrees from their face's normal, under a bound you measure and state. Double-sided cards and hard edges keep some.
4b. **Metallic and emission.** Every exported material gets `metallicFactor` 0, and a `tEmissionMap` becomes the material's `emissiveTexture` (with `emissiveFactor` 1; the dragon has 4, the healthy hobgoblin 1).
5. **Tests** (a new `crates/ddon-cli/tests/model_skin.rs`, rstest tables):
   - W · IBM = I on every exported skin of synthetic models, one row per quantisation class: unit, scaled, offset;
   - an unedited round trip stays byte for byte;
   - alphaMode, one row per class: none, alphatest, blend;
   - shadow-only geometry is kept out of the scene and back after import.
6. **The checks are Rust** (the user, 2026-12-02: "Make sure that the explorer is properly and correctly expanded in Rust. It's fine if the research happens in Python to drive Blender, but this is not sustainable and not a goal in the long-term"). Add a conformance check over every PC model, in Rust:
   - each exported skin satisfies W · IBM = I;
   - the bind-pose vertices, skinned on the CPU from the exported document, lie inside the model's bounding box;
   - the normals are unit length and near their faces;
   - the documents are structurally valid through the `gltf` crate's validation.

   No Python in the explorer or its gates. Blender is a preview only: render Leo's ab210000 once with `blender_parts.py` (`DDON_ENGINE=BLENDER_EEVEE`) for the receipt, to show the chains and belt cut out. The Khronos validator is an optional extra if installed, never a gate.

## Files

`crates/ddon-cli/src/model/{export,document,attributes,invert,import}.rs`, `crates/ddon-client/src/model/vertex/format.rs` (the packed normal and tangent formats), `crates/ddon-cli/src/model/sidecar.rs` (only an optional field for kept matrices or shadow-only primitives), new `crates/ddon-cli/tests/model_skin.rs`, `crates/ddon-cli/tests/conformance/model_gltf.rs`, and the README's `model export` row. Not `crates/ddon-cli/tests/models.rs` and not `model.rs` or `model/textures.rs`: TEXTURE-RESOLVE-1 edits those.

## Done

- Step 1's counts.
- 14,048 of 14,048 models still round-trip byte for byte.
- W · IBM = I on every exported skin.
- The Rust conformance check over every model (skins, bind-pose bounds, normals, glTF structure), with its numbers; one Blender preview of Leo's ab210000 for the receipt.
- No Python added to the explorer.
- The normals check over every model, with its numbers.
- The chains and belt cut out in the render.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
