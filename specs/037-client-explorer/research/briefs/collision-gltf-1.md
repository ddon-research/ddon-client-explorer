Slots: none.

# Brief: plan-COLLISION-GLTF-1 (export half): `collision export`: `.sbc` meshes and `.col` shapes as glTF, read-only (037 B47)

Role: implementer, plan-COLLISION-GLTF-1. Backlog B47 (037). Size M. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the stage 200 export (B81 STAGE-EXPORT-1, after B80) carries collision as its own layer, and waits for this half. SCENE-EXPORT-RESEARCH-1 built stage 200's collision by hand (`research/scene-export-research-1/report.md` §1, §2): the four stage meshes hold 49,088 triangles; each part's `vert_index` is relative to the part's `vertex_index` (4,418 of 4,418 triangles of `lb000_00_h00`, against 74 for absolute indices); collision and scenery share one frame (median ground distance 0.082 m under 388 placed objects). SCENE-EVIDENCE-1 (`research/scene-evidence-1/evidence.md`): `_e`/`_h` meshes are effect and scroll collision, named so in the export, never dropped by name. The way back (an edited mesh with its BVH rebuilt) stays with B38 MOD-BYTES-1.

Measured on explorer main 408745f (refreshed from the 2026-12-02 draft):

- `crates/ddon-client/src/collision.rs` reads rCollision whole (`Mesh`, `Part`, `Triangle`, `Vertex`, `MaterialInfo`, `Leaf`, the BVH nodes; counts computed on write, boxes and ranges kept); no accessor gives absolute triangles. `obj_collision.rs` reads rObjCollision (`ObjCollision`, `CollisionTables`, `CollNodes`). No commit under either since 1b85930.
- `crates/ddon-cli/src` has no `collision` module; the glTF builder is `model/document.rs`'s `pub(super) struct Builder` (182 lines), with a second accessor writer in `motion/gltf_io.rs` (B1945 MOTION-SHARED-HELPERS-1).
- Client: 3,350 `.sbc` and 1,383 `.col` (`fd -e sbc|col D:/DDON_02030004/nativePC/rom`); stage 200's four `stage/st0200/st0200/scr/lb/lb000/collision/lb000_00_{h00,h01,e00,e01}.sbc`.
- MODEL-IBM-1 (79c2df6) merged: the frame helpers are on main. CHECK-CLIENT-RELEASE-1 (3e3d933): `cargo xtask check` runs the client conformance in release when `DDON_CLIENT_DIR` names the client folder; CONFORMANCE-SPEED-1 (188c7e5) parallelised its slowest step.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/collision-1 -b collision-gltf-1 main` (or a lane the coordinator names). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/collision-1`. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/collision-gltf-1/`. The explorer's `AGENTS.md` is binding (domain on bytes; comments as the code is now; tests in `tests/` as rstest tables through public entries; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`). Never push; never write into the client folders. Gate: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask check`.

## Do

1. **Measure first** (a conformance print over the 3,350 `.sbc` and 1,383 `.col`): parts, triangles and vertices; the triangles whose part-relative indices fall outside their part's range (expected 0); the distinct material and attribute values; the `.col` shape kinds.
2. **The domain accessor** (`crates/ddon-client/src/collision/mesh.rs`, new): `Collision::parts() -> Vec<PartMesh { positions, triangles (absolute), material, attribute }>`, pure, no change to the write; `ObjCollision::shapes()` (`obj_collision.rs`): each shape's kind and extents.
3. **The shared glTF builder:** move `model/document.rs`'s `Builder` into a module both exports use (`crates/ddon-cli/src/gltf_builder.rs` or the name the code suggests), `pub(crate)`, never copied; take `motion/gltf_io.rs`'s accessor writer onto it if it fits in the box (that closes B1945; else name it).
4. **`collision export <file.sbc|.col> --out <.gltf|.glb>`** (new `crates/ddon-cli/src/collision.rs`): one mesh per part, in `model export`'s frame (centimetres, y up, the same axis conversion); each triangle's material index and attribute word as per-vertex attributes `_MATERIAL`, `_ATTRIBUTE` on unwelded corners; the adjacency codes in extras; one flat-coloured material per collision material; `_e`/`_h` meshes named effect and scroll collision in extras. A `.col`'s shapes as empties with their extents in extras.

## Tests (rstest tables through public entries)

`crates/ddon-cli/tests/collision.rs` (synthetic files): one part; two parts with part-relative indices; an empty part; a `.col` with each shape kind; a part-relative index past its part refused by name; the glTF checked through its accessors (the `gltf` crate). `crates/ddon-client/tests/collision.rs`: `parts()` on the same shapes.

## Files

New `crates/ddon-client/src/collision/mesh.rs`, a module line in `collision.rs`, accessor lines in `obj_collision.rs`; new `crates/ddon-cli/src/collision.rs` and its subcommand in `lib.rs`/`main.rs`; the shared builder module moved out of `model/document.rs` (and `model.rs`'s module line); tests above; a conformance family `crates/ddon-cli/tests/conformance/collision.rs` and its `families!` line; the README row. **Overlap:** RESOLVE-1 (B107, running) rewrites `crates/ddon-cli/src/model.rs` (197 lines changed) but not `model/document.rs`: take the builder move after RESOLVE-1 merges, or keep the move to `document.rs` and a one-line `model.rs` change and rebase. EVENT-LIST-1 (B2009): `lib.rs`/`main.rs` subcommand lines only. LAYOUT-CHECK-1 (B82, queued) adds `collision/bounds.rs` beside `collision/mesh.rs`; both add one line to `collision.rs`.

## Never

No collision mesh dropped or named by a file-name rule beyond the `_e`/`_h` evidence; no second glTF builder; no write path (MOD-BYTES-1's).

## Done

- Step 1's counts.
- **Stage 200:** the four meshes `lb000_00_{h00,h01,e00,e01}.sbc` export with 3,216/4,418, 7,375/9,782, 14,826/22,021 and 9,530/12,867 vertices/triangles (49,088 triangles; scene research §1); every vertex inside x −154.8 to 185.0, y −271.2 to 182.0, z 24.8 to 237.6 m after the 0.01 scale (scene research §2); each document valid through the `gltf` crate.
- All 3,350 `.sbc` and 1,383 `.col` export in conformance with 0 failures.
- A Blender headless import of `h00` for the receipt (preview only).
- `cargo xtask check` with `DDON_CLIENT_DIR` green, and the handoff with the tip (and whether B1945 closed).
