Slots: none.

# Brief: plan-COLLISION-GLTF-1 (export half): `collision export`: `.sbc` meshes and `.col` shapes as glTF, read-only (037 B47, B64)

Role: implementer, plan-COLLISION-GLTF-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: a stage scene carries its collision as its own layer (the user's B64). SCENE-EXPORT-RESEARCH-1 built stage 200's by hand from `export --to json`: the four stage meshes hold 49,088 triangles; each part's `vert_index` is relative to the part's `vertex_index` (4,418 of 4,418 triangles of `lb000_00_h00`, against 74 for absolute indices); collision and scenery share one frame (median ground distance 0.082 m under 388 placed objects) (measured: `research/scene-export-research-1/report.md` §1, §2). The way back (an edited mesh with its BVH rebuilt) waits for B38 MOD-BYTES-1; LAYOUT-CHECK-1 makes `check` refuse a stale one meanwhile.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/collision-1 -b collision-gltf-1 main`, once MODEL-IBM-1 has merged (it fixes the frame helpers this export shares; its commit 23933dc is ready to merge). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/collision-1`. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/collision-gltf-1/`. Not the `model-vertex-1` worktree (TEXTURE-IMPORT-1 holds it). Never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (domain on bytes; comments as the code is now; tests in `tests/` as rstest tables; no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

## Do

1. **Measure first** (conformance print over the 3,350 `.sbc` and 1,383 `.col` (measured: `research/scripts/prep4-scene/counts.sh`)): parts, triangles and vertices; the triangles whose part-relative indices fall outside their part's range (expected 0); the distinct material and attribute values.
2. **The domain accessor** (`crates/ddon-client/src/collision/mesh.rs`): `Collision::parts() -> Vec<PartMesh { positions, triangles (absolute), material, attribute }>`, pure, no change to the write; `ObjCollision::shapes()` for `.col` (`obj_collision.rs`): each shape's kind and extents.
3. **`collision export <file.sbc|.col> --out <.gltf|.glb>`** (new `crates/ddon-cli/src/collision.rs`): one mesh per part, in `model export`'s frame (centimetres, y up, the same axis conversion: reuse `model/document.rs`'s builder, moved to a shared module if needed, never copied); each triangle's material index and attribute word as per-vertex attributes `_MATERIAL`, `_ATTRIBUTE` on unwelded corners; the adjacency codes in extras; one flat-coloured material per collision material. A `.col`'s shapes as empties with their extents in extras.
4. **Tests** (`crates/ddon-cli/tests/collision.rs`, rstest, synthetic files): one part, two parts with part-relative indices, an empty part; a `.col` with each shape kind; the glTF checked through its accessors.

## Files

New `crates/ddon-client/src/collision/mesh.rs`, `collision.rs` and `obj_collision.rs` (accessor lines), new `crates/ddon-cli/src/collision.rs`, `crates/ddon-cli/src/lib.rs` (the subcommand), possibly a shared glTF builder module moved out of `model/document.rs`, new `crates/ddon-cli/tests/collision.rs`, a conformance family `crates/ddon-cli/tests/conformance/collision.rs` and its `families!` line, the README row. **Coupling:** LAYOUT-CHECK-1 adds `collision/bounds.rs` beside your `collision/mesh.rs`; both add one line to `collision.rs`.

## Done

- Step 1's counts.
- **Stage 200 in Rust:** the four meshes `lb000_00_{h00,h01,e00,e01}.sbc` export with 3,216/4,418, 7,375/9,782, 14,826/22,021 and 9,530/12,867 vertices/triangles (49,088 triangles; measured: scene research §1); every vertex inside x −154.8 to 185.0, y −271.2 to 182.0, z 24.8 to 237.6 m after the 0.01 scale (measured: scene research §2); each document valid through the `gltf` crate.
- A Blender headless import of `h00` for the receipt (preview only); the Khronos validator if installed, never a gate.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
