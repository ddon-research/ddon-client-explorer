# GUI-3D-1 handoff (037 B2157, plan-GUI-3D-1)

Explorer branch `gui-3d-1` in `D:/ddon-client-explorer-wt/model-vertex-1`, from main bf69b0b: four commits, 27774d6 to 77b8ff8 (`git merge-tree` clean against main ed6b9d7). Nothing pushed. Moves none of 037's counts. On the client, one model and one collision mesh build for the 3D tab and draw on the GPU (the conformance row below).

## What draws

**The 3D tab** (`3D`, after `2D`) is offered for every record:
- **rModel:** `ModelFile::read`, then `ddon_export::model::resolved::export` with `Dependencies::Direct`. This is the library route the CLI's `render` takes, not ddon-cli itself. The material file and textures are found through `Records::resolver()`, with the model's own archive as `ClientArchives::own`. The vertices are read through the client's effect file `usershader/DDOShaderPackage.mfx` (`Records::file`, else the native folder's loose file). The GLB and its PNG images go through `ddon_render::Scene::read`, and the PNGs decode through `ddon_export::texture::decode_png`. No montage colours or edit are applied (`Applied` empty), unlike `render --client`.
- **rCollision (`.sbc`):** `ddon_export::collision::export` (`Kind::Mesh`), then `Scene::read`. Each part (a glTF mesh) gets a flat colour of its own, from hues a golden turn apart (`model3d::part_colour`), and is drawn double-sided. rObjCollision (`.col`) has no mesh and is not offered.
- **Drawing:** ddon-render on the window's own wgpu device, through `egui_wgpu::CallbackTrait`:
  - `prepare` puts the scene on the device once per mesh (`Renderer::upload`, keyed by the mesh's `Arc`);
  - it makes a `Target` of the canvas's pixel size when that size changes, and encodes the frame into egui's encoder (`Renderer::encode`);
  - `paint` draws the target into egui's pass (`Blit::paint`).
  - The renderer and blit live in the egui renderer's `callback_resources`. `Explorer::attach_device(creation.wgpu_render_state)` puts them there, and main.rs calls it.
- **The orbit camera** (`model3d::Orbit`): it frames the mesh the way `Camera::fit` does. A drag turns it about the target (yaw, and pitch clamped to ±1.55 rad), and the wheel zooms between 0.05 and 50 framed radii. **Frame all** frames it again. **Wireframe** draws each triangle's edges alone, and **Normal shading** colours a surface by its normal. A collision adds the line "Each part in a colour of its own". The canvas is named `3D view` (Role::Image).

## The refusals

Each refusal shows as `Refused: <reason>` in the tab, never as an empty view:
- a model version with no layout (`model version N has no layout here`), or a model that does not read (the library's error);
- no effect file in the client (`no effect file: the client holds no usershader/DDOShaderPackage.mfx`, as with an archive opened alone), or one that does not read or whose version has no layout;
- the export's own refusal (`ExportError`, `CollisionError`);
- a document `Scene::read` refuses;
- a mesh with nothing to draw (`nothing to draw (<the scene's notes>)`).

A window without a graphics device (or one where `Renderer::on_device` fails) shows the summary, the controls and `Not drawn: <why>` above the canvas. That is what the kittest rows see.

## The hooks in ddon-render

| Hook | What |
|---|---|
| `Renderer::on_device(device, queue, &AdapterInfo)` | the renderer on a device opened elsewhere; `Renderer::new` now opens its device and calls it |
| `Renderer::upload(&Scene) -> Uploaded` | a scene's materials, images and buffers on the device once, with each draw's edge index buffer |
| `Renderer::target(w, h) -> Target` (`Target::size`) | the multisampled colour and depth and the resolved colour, which can now be sampled (`TEXTURE_BINDING`) |
| `Renderer::encode(&Uploaded, &Shot, &Target, &mut CommandEncoder)` | one frame through any camera (`Shot { camera, look, background }`) |
| `Look { shading: Shading::{Lit, Normals}, fill: Fill::{Faces, Edges} }`, `View::look`, `View::BACKGROUND` | the shading (the frame uniform's `light.w`), and a `LineList` edge pipeline with the fragment `fs_edge` |
| `Blit::new(&Renderer, TextureFormat)`, `Blit::source`, `Blit::paint` | a target drawn over another pass's viewport (one sample, no depth); for a target format that is not sRGB, the shader encodes to sRGB (`blit.wgsl`) |
| `Draw::mesh` | the glTF mesh a draw comes from: a collision's part |

`Renderer::draw` now runs on upload, target and encode, so the offscreen route and the window route share one encoder. Outside the explorer's crates, one line changed: `xtask/architecture/crates.tsv` lets ddon-gui depend on ddon-render. The GUI takes wgpu through `eframe::egui_wgpu::wgpu` (deny.toml's wrappers are unchanged).

## Tests

- **ddon-gui `tests/window/model3d.rs`, 26 rows**, on a synthetic client: the model fixture's triangle in `obj/m02.arc`, a 2-part `.sbc`, a model of version 0x20ee, a broken `.sbc`, and a texture, with the effect file loose.
  - **State rows:**
    - the model's and the collision's bounds, kind and summary, with the orbit framed on their centre;
    - each part's colour;
    - 4 refusals: no effect file, an effect file that does not read, a version with no layout, a collision that does not read;
    - a class with no mesh.
  - **Camera rows:**
    - framing equals `Camera::fit`'s eye, the centre projects to the middle, and the corners stay inside the view and the depth range (2 places);
    - a drag turns the camera at its distance, with the pitch clamped up and down (3);
    - zoom within bounds, with 0 and NaN ignored (5).
  - **kittest rows:**
    - the tab driven by Wireframe, Normal shading, the `3D view` image and Frame all, with no GPU;
    - a drag on the `3D view` turns the camera, and the wheel brings it closer;
    - 3 cases of what the tab shows: a collision's line, a refusal, a class with no mesh.
  - **GPU rows** (each prints `3D: unavailable (…)` without an adapter):
    - the built model and collision drawn by `Renderer::draw` on the window's device, with the edges look and normal shading (2). Both fixtures' triangles are degenerate (collinear corners), so only edges show;
    - **the window route**: an egui_wgpu `RenderState` made as eframe makes it without a surface, `Explorer::attach_device`, the tab shown in kittest, its frame's shapes tessellated and rendered by egui_wgpu's own renderer (`update_buffers`, which runs the callback's `prepare`, then `render`, which runs `paint`) into a texture of the window's format. The view's background is read back inside the `3D view` rect (1).
    - One device serves every test of a process (a `OnceLock`): a process's devices on one adapter are one D3D12 device, and opening and dropping a second one in parallel lost it for the other tests (`Parent device is lost`).
- **ddon-render:**
  - `tests/draw.rs`: normals shading's colour at the quad's centre, and edges over the background (2 new rows);
  - `tests/window_pass.rs`: the window route on a device the test opens. `on_device`, `upload`, `target`, `encode` and `Blit` draw the quad into an `Rgba8UnormSrgb` and a `Bgra8Unorm` pass, and the centre has the lit vertex colour in both (2 rows, `unavailable` without an adapter).
- **The conformance row** (window family, the existing row extended): `**/pl000000_00.mod` and `**/lb000_00_h00.sbc` are selected from the client's tree, built for the 3D tab and drawn offscreen at 256×256.

## Gates

| Gate | Result |
|---|---|
| `cargo test --locked -p ddon-gui` | 114 window rows pass (26 new), 1.5 to 2.3 s warm (the GPU rows open the device) |
| `cargo test --locked -p ddon-render` | all pass on the RTX 5070 Ti (draw 12, window_pass 2) |
| `cargo xtask conformance window` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`) | exit 0; the window row 103.5 s. 3D `obj/pl/pl000000/model/pl000000_00.mod`: 19 primitives, 5,613 triangles, 18 materials, 7 images, built in 2,125 ms (debug), 4,966 of 65,536 pixels drawn. `scr/lb/lb000/collision/lb000_00_h00.sbc`: 39 parts, 4,418 triangles, built in 54 ms, 6,734 pixels drawn; both on NVIDIA GeForce RTX 5070 Ti (Dx12) |
| `cargo xtask conformance window` | run on 27774d6; the later commits change tests and comments only |
| `cargo xtask check` (on 77b8ff8) | exit 0, about 1,160 s: lint 28, doc 265, deny 4, coverage 862; ddon-gui 84.0%, ddon-render 94.1%, workspace 87.9%. Earlier runs failed on 2 ast-grep findings (a comment's "golden", a tuple parameter) and then on ddon-gui's coverage (79.4%, then 79.7%: the callback's device side was not run). The window-route GPU test fixed the coverage |

The lane is cleaned (`cargo clean`, 63.8 GiB).

## Left

- **Montage colours and an edit** are not applied in the tab: `Applied` is empty, unlike `render --client`'s `lookup::montage`. That lookup is ddon-cli's.
- **The orbit framing** uses a square view's fit. A view much taller than it is wide frames the mesh a little tight until the wheel moves the camera out.
- **A palette command** for the 3D tab is not added (deferred, moves no count).
