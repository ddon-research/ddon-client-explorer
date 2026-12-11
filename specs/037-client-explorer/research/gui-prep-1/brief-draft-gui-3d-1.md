Slots: none.

# Brief: plan-GUI-3D-1: the 3D tab, one model and collision, drawn by ddon-render inside the window (037 B2157)

Role: implementer, plan-GUI-3D-1. Backlog B2157 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

**Draft (GUI-PREP-1, 2026-12-04).** Before sending it, the coordinator checks every item name below against the merged cut and GUI-0's handoff.

## Why

- **The user, 2026-12-04:** "streaming support, lazy loading and can render files directly from .arc in-memory without needing to fully unpack it".
- **The plan:** GUI-PATHWAY-1's package 6 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/report.md`): one model and collision, drawn through `egui_wgpu::CallbackTrait`.
- **The base:** RENDER-0 (`research/render-0/handoff.md`). Its `ddon-render` draws an in-memory glTF offscreen through wgpu 30, and the explorer's `render` command writes that draw as a PNG.

**The count:** none of 037's counts move.

## Waits on

- **GUI-0**, merged.
- **LIB-SPLIT-1**, through GUI-0. ddon-export's `gltf` feature must give a model's GLB in memory, finding its materials and textures through `ResourceIndex` when the document needs them, without building the dependency tree first (GUI-PREP-1 gaps.tsv, row 8).
  - RENDER-0 measured about 21 of a thumbnail's 23 s in the export's client lookups for a tree the draw never reads (measured: render-0 handoff, "Where the time goes" and "Left").
  - If LIB-SPLIT-1 did not take this, take it here, in ddon-export. It is B2172's first item.
- **RENDER-0** is merged (explorer 63b737c).

## Crates

- Add `ddon-render` to `ddon-gui`'s row in `crates.tsv`. ddon-render is an adapter, so the layer rule allows it.
- Turn on ddon-export's `gltf` feature in `ddon-gui`'s manifest.
- **One wgpu:** egui-wgpu 0.38 and ddon-render must resolve to the same wgpu 30.
  - `cargo tree --locked -d -p ddon-gui` must show one version of `wgpu`. Add a row to the handoff that shows it.
  - Take wgpu through `eframe::egui_wgpu::wgpu` in ddon-gui, so `externals.tsv`'s `wgpu` row stays `ddon-render` alone.

## Do

1. **ddon-render draws into a pass it is given.**
   - Today `Renderer::new()` opens its own device, and `draw` reads an image back (render-0 handoff, "The crate").
   - Add a route that takes the window's `Device`, `Queue` and target format, and the sample count egui-wgpu draws with. It prepares the scene's buffers and textures once, then records its draw into a `RenderPass` it is given.
   - The offscreen route and the `render` command stay byte-identical. RENDER-0's two real renders were deterministic, so rerun one and compare it with `cmp`.
   - Keep the logic on the CPU side, where the tests can reach it.
2. **The 3D tab:**
   - An `egui_wgpu::CallbackTrait` implementation. `prepare` uploads the scene the first time and updates the camera on later frames; `paint` draws.
   - Orbit, pan and zoom with the mouse, and a key to fit the view, all built on `Camera::fit` and `Bounds`.
   - The scene's notes (primitives, textures and images left out, with their reasons) go in the notes pane.
3. **The model's dependencies load lazily, through `ResourceIndex`.**
   - Selecting a `.mod` reads that entry.
   - The export's in-memory GLB asks for each material file and texture as it needs it, one lookup and one `ByteSource` read each.
   - Textures decode on the worker through ddon-export's texture feature, the image codec that `ddon-render`'s `Input.decode` asks for.
   - Before the first draw, the tab shows the mesh untextured, then adds the textures as they arrive.
   - It reads no other entry.
4. **Collision** (rCollision): drawn through ddon-export's collision glTF, using the same route.
5. **No device:** without a wgpu adapter, the tab shows `unavailable` with the reason. The tab never panics.

## Tests

- **ddon-render's new route,** as rows in its `tests/`:
  - It records into a given pass: one row in each of the existing GPU suite's colour classes, reported `unavailable` without an adapter.
  - The prepared scene is reused across frames: buffers are created once.
  - A size or format refusal.
- **ddon-gui's lazy reads,** with the counting source over a synthetic model whose material names two textures:
  - Selecting the model reads its entry, then one entry per material and texture, each read exactly once.
  - A missing texture becomes a note, not a failure.
- **kittest:** the 3D tab shows `unavailable` when there is no adapter, and the notes pane lists the scene's notes.
- **The real client:** one row over `DDON_CLIENT_DIR`, reporting `unavailable` without it, that draws the goblin `EM/EM010100/obj/em/em010100/model/em010100.mod` from its archive in memory.
  - Report the counts: primitives, triangles, materials, images.
  - RENDER-0 drew 33 primitives, 7,319 triangles, 11 materials and 4 images (measured: render-0 handoff, "The real renders").
  - Report the wall time from selection to the first textured frame.

## Where you work

- An idle explorer lane the coordinator names, on a branch `gui-3d-1` from main after GUI-0's merge. Build on D, in the lane's own `target/`.
- The handoff and what it cites go under `specs/037-client-explorer/research/gui-3d-1/` on your agent worktree's branch.
- The explorer's AGENTS.md binds you.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test --locked -p ddon-render` (built; the GPU rows open one device, about 1.1 s, measured: render-0 handoff "Rows") | under 5 |
| `cargo test --locked -p ddon-gui` (built) | under 10 |
| `cargo xtask conformance model collision` | measure it |
| `cargo xtask check` | GUI-0's measured time |

Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

## Done

- The 3D tab draws one model and one collision file from entries in memory.
- The model's dependencies are read lazily, and the counting rows show it.
- ddon-render's offscreen output is unchanged, shown by `cmp`.
- The tip holds main.
- The handoff is at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-3d-1/handoff.md`, with each gate's seconds and the goblin's time to its first frame.
