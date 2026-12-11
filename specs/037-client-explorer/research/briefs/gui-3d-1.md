Slots: none.

# Brief: plan-GUI-3D-1: the resource mode's 3D tab: one model and its collision through ddon-render (037 B2157)

Role: implementer, plan-GUI-3D-1. Backlog B2157 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff (`cut short: …`).

IDA: none.

## Why

The GUI pathway (`specs/037-client-explorer/research/gui-pathway-1/report.md`, "Packages, in order") puts GUI-3D-1 sixth. GUI-0 (86d4a7b), GUI-0b (bcdf270) and GUI-2D-1 (bf69b0b) have merged, so the window shows text, fields, hex, dependencies and 2D images. This package adds a 3D tab: a selected model (rModel) or collision (rCollision) drawn by `ddon-render` (RENDER-0) inside the egui window, through `egui_wgpu::CallbackTrait` on the window's wgpu device.

**The count:** none. It is shown when one model and one collision draw in the window from the client.

## Do

1. **A 3D tab** for rModel and rCollision. Build the mesh through the library's ports, the same route `ddon-render`'s CLI `render` takes, never through `ddon-cli`. Draw it with `ddon-render` through an `egui_wgpu` callback on the window's device. Read `crates/ddon-render`'s API before writing: extend it where the window needs a hook, and name each hook in the receipt.
2. **An orbit camera:** drag to rotate, wheel to zoom, a frame-all button, and wireframe and normal-shading toggles. For collision, show its parts by colour.
3. **A model the library refuses** shows the refusal's reason in the tab, never an empty view.
4. **Tests:** state rows (camera math, the mesh's bounds from a synthetic model) and kittest rows driving the tab by its accessible label with no GPU. The GPU draw reports `unavailable` without an adapter, as `ddon-render`'s own GPU test does. Add a conformance row in the `window` family that opens one named model and one collision from the client.

## Rules

- **The explorer lane:** `D:/ddon-client-explorer-wt/model-vertex-1`. Run `git switch -C gui-3d-1 main` there (main is bf69b0b). Push nothing.
- **Files:** `crates/ddon-gui/**`, and `crates/ddon-render/**` only for a hook the window needs.
- Follow the explorer's `AGENTS.md`. Commit no game bytes. Never write to the client folder.
- **Memory:** `CARGO_BUILD_JOBS=12`. Run `cargo clean` in the lane at the end.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test -p ddon-gui` | under 5 warm |
| `cargo xtask conformance window` on the client | about 330 cold |
| `cargo xtask check` in the lane | about 1,500 |

## Done

- **The handoff and receipt** go under `specs/037-client-explorer/research/gui-3d-1/`, committed on your reconstructor worktree's branch. They give:
  - what draws;
  - the refusals;
  - the hooks in ddon-render;
  - the tests;
  - `done = "B2157"` when one model and one collision draw from the client.
