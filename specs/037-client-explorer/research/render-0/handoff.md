# RENDER-0 handoff (037 B2154)

A new UI-free crate, `ddon-render`, draws an in-memory glTF document into an offscreen image through wgpu 30. A new CLI command, `render <.mod|.gltf|.glb> --out <.png> [--size N]`, writes it as a PNG thumbnail. For a `.mod` file, the command runs `model export`'s export in memory and draws that document.
- The goblin (`em010100`) and the NPC part `np400000` draw textured and lit in their bind poses. They take 23.6 s and 17.3 s on a quiet machine.
- In each run about 1.5 s of that is the draw. The rest is the export's client lookups.
- The count: none of 037's counts move. This is the GUI line's 3D base, which GUI-3D-1 puts into egui through `egui_wgpu::CallbackTrait`.

Explorer branch `render-0` in `D:/ddon-client-explorer-wt/nav-read-1`, made from main 819641f:
- `e969f04`: the crate, the command, their rows.
- `04c6494` (the tip): main c853551 merged in, with no conflict. `model.rs` merged by itself.
- `git merge-tree --write-tree main HEAD` gives tree `bb678f5e410b18607c4bc80938b6485db3a6a7c9`. That is the tip's own tree, so the tip holds main.

## The crate (`crates/ddon-render`)

It depends on wgpu, glam, gltf and thiserror. thiserror is there because the workspace rule wants typed library errors. It reads no file, opens no window and reads no environment variable.

- **`Scene::read(&Input)`** (`src/scene.rs`, `src/scene/build.rs`). `Input` has three parts:
  - the `.gltf` text or `.glb` bytes;
  - a `file(uri)` closure for the buffers and images the document names;
  - a `decode(bytes)` closure that turns an encoded image into RGBA. The caller owns the image codec, so the crate carries none.

  It walks the default scene, or the first scene, and builds:
  - **`Draw`s:** one per triangle primitive, its vertices in world space under the node chain. A skinned mesh is drawn in its bind pose, where its vertices already are, so its node transform is skipped. Strips and fans become lists. A primitive with no normals gets face normals.
  - **`Material`s:** the base colour factor, the base colour texture with its sampler's wrapping and filter and `KHR_texture_transform`, `COLOR_0`, the alpha mode (opaque, mask at the cutoff, blend) and double-sided.
  - **`Image`s:** the decoded images.
  - **`notes`:** each primitive, texture or image left out, with its reason (points or lines, an index past the vertices, an image that is missing or does not decode).

  A document that does not parse, or a buffer it cannot get, is a `SceneError`.
- **`Bounds` and `Camera::fit(bounds, aspect)`** (`src/camera.rs`). The camera fits a 40° perspective view to the sphere around the box, looking from the front (+Z), a little left and above. Its near and far planes hold the sphere, and depth runs 0 to 1 for wgpu.
- **`Renderer::new()`** (`src/gpu.rs`) tries Direct3D 12 before Vulkan, a hardware adapter before the software one. Without an adapter it returns `Unavailable(reason)`, which the tests report. It builds four pipelines, opaque or blended crossed with one-sided or double-sided, each on first use from one WGSL module (`src/shader.wgsl`).
- **`Renderer::draw(&Scene, &View) -> Image`** (`src/gpu/frame.rs`, `src/gpu/upload.rs`):
  - It draws at 4× MSAA into `Rgba8UnormSrgb` with a 32-bit depth buffer.
  - Images upload as sRGB textures with a CPU box-filtered mip chain. A one-pixel white texture stands in where there is none.
  - Light is a fixed key light plus ambient. Blended primitives draw after the rest.
  - It reads the image back with the row padding stripped.
  - Device errors come back through an error scope as `RenderError::Device`, never as a panic. A size of zero, or one past the device's largest texture, is `RenderError::Size`.
- **Determinism:** two runs of each real render wrote byte-identical PNGs (`cmp`).

## The command (`crates/ddon-cli/src/render.rs`)

- A `.mod` goes through `model::exported` as a GLB in memory, with `--effect`, `--client [dir]` and `--arc` taken as `model export` takes them. Its images are found by the names the document gives them.
- A `.gltf` or `.glb` is read with its files beside it, through `motion::buffer_under`. A `data:` URI is refused with its reason.
- It prints `wrote`, `adapter`, a `drawn` line with the primitive, triangle, material and image counts, and one `note` line per scene note. A scene with nothing to draw is refused with its notes.

**Hooks outside the new module:**
- `crates/ddon-cli/src/model.rs`: the body of `run_export` up to the dependency tree moved into `pub(crate) fn exported(args, context, container, name) -> Result<Exported, Failure>`. `run_export` now calls it and writes the files as before.
  - Added `ExportArgs::of_model(model, layout, effect, client, arc)`: the arguments `model export` has with no other option.
  - `model export`'s behaviour is unchanged: its rows pass in `check`.
- `crates/ddon-cli/src/lib.rs`: `mod render;`, the `Render` variant and its arm.
- `crates/ddon-cli/Cargo.toml`: `ddon-render`.
- Workspace `Cargo.toml`:
  - the member and the `ddon-render` path dependency;
  - `wgpu = { version = "30.0", default-features = false, features = ["std", "parking_lot", "dx12", "vulkan", "wgsl"] }`;
  - `opt-level = 3` in dev for naga, wgpu-core and wgpu-hal. Without it a test's device took 4 to 12 s to open; with it, about 1 s.
- `deny.toml`: `ISC` (libloading, through ash) and `Zlib` (foldhash, through hashbrown), each with its reason.

**Crates:** wgpu 30.0.2 (MIT OR Apache-2.0) with naga 30.0.2, and the workspace's glam 0.34.3 and gltf 1.4.1. Each is the newest stable release.

## Rows

| Suite | Rows | Seconds |
|---|---|---|
| `ddon-render/tests/scene.rs`: world space (root, translated, scaled, child, skinned, GLB), modes to lists, no-triangle modes noted, attributes, material mapping (9 classes), missing image (2), index past vertices, refusals (3), UV transform (3) | 34 | 0.01 |
| `ddon-render/tests/camera.rs`: bounds (none, one, many, NaN), fit frames every corner (7 classes: square, wide, tall, far, flat, point, no aspect), direction | 12 | 0.01 |
| `ddon-render/tests/draw.rs` (GPU, `unavailable` without an adapter): vertex colours, GLB, texture, mask, blend, back face culled, empty scene, 3 size refusals | 10 | about 1.1 (one device) |
| `ddon-cli/tests/render.rs`: a `.gltf` drawn at `--size`, a `.mod` exported in memory and drawn, refusals (no file, nothing to draw, not a document) | 5 | about 0.8 |

- In the GPU rows, pixels are checked against the expected colour classes, such as "red over blue" for the blend.
- `ddon-render` line coverage is 93.1% (895 of 961).

## The real renders

- Release CLI, adapter `NVIDIA GeForce RTX 5070 Ti (Dx12)`, `--client D:/DDON_02030004/nativePC`, 512×512. Each reads the extracted `.mod` in the client folder, read only.
- The outputs are in `scripts/em010100.out.txt` and `scripts/np400000.out.txt`.
- The PNGs are in the agent worktree's `target/scratch/render-0/` and are not committed.

| Model | Drawn | Seconds |
|---|---|---|
| `EM/EM010100/obj/em/em010100/model/em010100.mod` (goblin) | 33 primitives, 7,319 triangles, 11 materials, 4 images | 23.6 (first run 64.6, beside `check`'s coverage) |
| `armor/np400000/obj/np/np400000/model/np400000.mod` (an NPC part) | 19 primitives, 10,130 triangles, 4 materials, 4 images | 17.3 (first run 49.3, beside `check`) |

- **Where the time goes:** `model export` of the goblin to a GLB on disk takes 25.4 s alone. `render` of that GLB takes 2.0 s, including the device, the PNG decode and the encode. The export's client lookups (the index and the dependency tree) are the cost, not the draw.
- **The goblin:** a T-pose, front three-quarter view, textured and lit. You can see:
  - the reddish-brown skin;
  - the spiked club in its right hand, the round wooden shield on its chest and the metal pan or buckler at its left hand;
  - the shin guards, a loincloth and a pouch at the hip;
  - the head with its crest.

  Nothing is missing or black. The mid-grey background shows at the edges.
- **`np400000`:** a hooded robed figure in a T-pose. It has a dark grey hood and mantle, a long blue-violet robe, olive sleeves and tabard with frayed hems, a shoulder strap and a pouch, and brown boots. The face is in the hood's shadow, and the hood's opening shows as dark.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| My rows (above) | pass | under 3 together |
| `cargo xtask check` on `e969f04` (before the merge): schemas 0.6, lint 133.3, deny 7.6, coverage 357.1 | pass | 707.8 |
| `cargo xtask check` on the merged tip `04c6494`: schemas 1.0, lint 206.8, deny 31.8, coverage 558.4 (beside other agents' builds) | pass | 1,007.3 |
| The real renders | as above | 23.6 and 17.3 |

`conformance` was not run: `DDON_CLIENT_DIR` was unset, so `check` skips it.

## Left (deferred; each moves none of 037's counts)

- **The export dominates a `.mod` thumbnail.** The dependency tree is always built when `--client` is given, though `render` never reads it. `exported` could skip it with a flag the caller passes. The index and archive reads are most of the rest. A GUI keeps the client index open, so it would pay this once.
- **Out of scope for this draw:** `KHR_materials_variants` (the default material is drawn), the other textures (normal, metallic-roughness, emissive) and skinning to a pose. `KHR_texture_transform` rotation follows the extension's matrix but no row pins its sign.
- **Size:** `--size` sets one square size, and wider aspects exist only in the API (`View`).
