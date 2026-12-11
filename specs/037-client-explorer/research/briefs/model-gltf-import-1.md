Slots: none.

# Brief: plan-MODEL-GLTF-IMPORT-1: `model import` rebuilds a .mod from glTF and its sidecar (037 B44)

Role: implementer, plan-MODEL-GLTF-IMPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants models converted to common formats and back (modding). MODEL-GLTF-EXPORT-1 (merged 14c2092) writes every PC model as glTF with a `.ddon.json` sidecar; this package closes the loop.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/model-vertex-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c model-gltf-import-1 main` (main 14c2092), with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` (warm) for every cargo call. The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance (the game's own function names are domain words); dev tooling lives in xtask; shared behaviour through traits, generics and macros; tests in `tests/` against the public API; a version is data and never a reason to refuse. Never push; never write into the client folders. SHADER-HLSL-1 runs beside you in core-1 (`shader hlsl`): touch `lib.rs` only for your subcommand line.

## What the export gives you

`ddon_cli::model::{export, Source, Container, Exported, Sidecar, …}`: one node and mesh per primitive, the joints as nodes with one skin, materials with albedo and normal textures; the sidecar holds the whole model but its vertex and index buffers, the quantisation, each element and the attribute it went to, the buffer bytes no primitive covers, the texture files, and every value glTF cannot hold (`replaced`: the original bit patterns of non-finite values and zero-length normals and tangents; the original joint and inverse bind matrices; the stored `_JOINT`/`_WEIGHT` attributes). The rules the data forced are in the export's handoff: a primitive's local index is the stored index minus `vertex_ofs`; texture sets renumbered by rank; joints named twice merged with weights rescaled.

## Do

1. **`model import <.gltf|.glb> --sidecar <.ddon.json> --out <.mod>`:** rebuild each primitive's vertex buffer through MODEL-VERTEX-1's encoder in its layout (requantise positions with the sidecar's scale and offset), its indices (plus `vertex_ofs`), the bounds the file stores (recompute them from the positions), the joints and skin from the nodes, and everything else from the sidecar. Where an edited glTF changes a count (vertices, primitives), rebuild the buffers and the counts the file stores; where it changes what the sidecar cannot follow, refuse by name.
2. **Unedited round trip:** export then import is byte-identical on every PC `.mod` (count them; name every failure class).
3. **An edited model:** move a vertex and add a triangle in one fixture through the library (not Blender), import, and the result reads back through the reader with its invariants (bounds contain every vertex, every index in range, counts agree).
4. **Blender** (`C:/Tools/blender-5.3/blender.exe`, headless): one integration test that imports a sample's glTF into Blender, writes it back, and imports the result; `unavailable` when Blender is absent. MODEL-SHADER-RESEARCH-1 found Blender merges primitives that share a material, drops primitive `extras` and re-splits vertices: say what the import does with each.
5. **Refusals** (one case table): over 65,535 vertices in a primitive, over the layout's joint influences, a missing attribute the layout needs, a sidecar from another model.

## Done

The tip with `cargo xtask check` green, the round-trip count and failure classes, the Blender result, and the handoff. Hand back the tip; the coordinator reviews and merges.
