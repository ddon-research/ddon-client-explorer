Slots: none.

# Brief: plan-COLLISION-GLTF-1 (export half): `.sbc` and `.col` as glTF, read-only (037 B47, B64)

Role: implementer, plan-COLLISION-GLTF-1. Time box: 2 hours. At 1.75 hours, commit and end with a handoff.

IDA: none.

Usage: a stage scene needs its collision as its own layer (the user's B64). SCENE-EXPORT-RESEARCH-1 built that layer by hand from `export --to json`:
- the four stage meshes of st0200 hold 49,088 triangles;
- each part's `vert_index` is relative to the part's `vertex_index`. This held for all 4,418 triangles of `lb000_00_h00`; absolute indices held for 74;
- the collision and the scenery share one frame, measured as a median ground distance of 0.08 m under 388 placed objects.

The way back is a separate package, after MOD-BYTES-1 (B38). The research found that an edited vertex passes `check` and `import` with the BVH and the part boxes left stale (report §3). This half therefore only writes glTF.

## Where you work

The model lane (`model-vertex-1` worktree), after MODEL-IBM-1 (P1), on a new branch `collision-gltf-1` from `main`. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/collision-gltf-1/`. The explorer's `AGENTS.md` and gate apply.

## Do

1. **Measure first**, over every PC `.sbc`:
   - the parts, triangles and vertices;
   - every index inside its part's range;
   - the materials and attributes, with their distinct values.
2. **`collision export <file.sbc|.col> --out <.gltf|.glb>`**:
   - one mesh per part, in the model export's frame (centimetres, y up, as `model export` writes);
   - the triangle's material index and attribute word as a per-face attribute (`_MATERIAL`, `_ATTRIBUTE`), and the adjacency codes as `extras`;
   - a material per collision material, flat coloured.
   - rObjCollision (`.col`) is shapes, not triangles, so its shapes become empties with their extents in `extras`.
3. **Tests:** one synthetic `.sbc` of two parts with part-relative indices, and one `.col`; the glTF is checked by its accessors.

## Files

A new `crates/ddon-cli/src/collision.rs`, the CLI registry line, `tests/collision.rs`, the README row. The collision reader itself is unchanged.

## Done

- Step 1's counts.
- The four st0200 meshes export, and Blender headless imports them, each inside the bounds the research measured (report §2).
- The Khronos validator is clean.
- `cargo xtask check` is green, and the handoff is written.

Hand back the tip; the coordinator reviews and merges.
