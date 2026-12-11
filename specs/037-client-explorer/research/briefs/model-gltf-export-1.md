Slots: none.

# Brief: plan-MODEL-GLTF-EXPORT-1: `model export` writes a model as glTF with its skin, materials and textures (037 B43)

Role: implementer, plan-MODEL-GLTF-EXPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants models converted to common formats and back. MODEL-VERTEX-1 (merged) decodes every PC primitive's vertices; this package puts them in a format other tools open.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/model-vertex-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c model-gltf-export-1 main` (main has MODEL-VERTEX-1, MOD-PACK-1 and DOCS-CHECK-XTASK-1), with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` (warm) for every cargo call. The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse. Never push; never write into the client folders. MOD-FORMAT-1 runs beside you in core-1 (the CLI's mod and archive commands): add your own command module, and touch `lib.rs` only for its one subcommand line.

## What MODEL-VERTEX-1 gives you

`crates/ddon-schema/src/model/vertex.rs` and `vertex/format.rs`: each primitive's layout (the handle's low 12 bits plus the stride), its vertices typed by the 14 IEF formats, `Model::quantisation()` for the S16N positions, and `Vertices::influences()`: a weighted joint value is a direct index into the model's joint array (in `IASkinBridge2wt` with the top bit set; the rule takes the low 15 bits), weights from the `Weight` elements, the last joint getting one minus their sum. 188,918 of 188,918 PC primitives decode and encode back byte for byte.

## Do

From MODEL-SHADER-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/model-shader-research-1/report.md`, the glTF export section):

1. **`model export <.mod> [--mrl <.mrl>] [--tex-root <dir>] --out <.gltf|.glb>`:** one node and mesh per primitive (positions dequantised, normals, tangents, UVs, colours as glTF accessors in their natural types), the skeleton as nodes with a skin (inverse bind matrices from the joints), materials from the `.mrl` when given (base colour and normal textures written as PNG beside the file through the existing texture decoder), and every MT field glTF has no slot for in `extras` or a `.ddon.json` sidecar (technique, LOD mask, layout handle, the quantisation), enough for MODEL-GLTF-IMPORT-1 to rebuild the file.
2. **The glTF library:** a maintained crate for writing (name its version and licence in the handoff); no hand-written JSON schema.
3. **Validation:** the Khronos glTF-Validator if it can be a pinned xtask tool (a download, not a system install), else the crate's own validation, said which; zero errors on every exported sample.
4. **Tests** (`tests/`): one row per vertex-format family into its accessor type, a skinned and an unskinned model, a model with no `.mrl`, a missing texture (exported without it, said in the sidecar), and the sidecar's fields round-tripping through serde.
5. **Conformance:** export every PC `.mod` (or the largest sample the run time allows, named), count validator errors (target 0) and the failures by class.

## Done

The tip with `cargo xtask check` green, the export and validation counts, and the handoff. Hand back the tip; the coordinator reviews and merges.
