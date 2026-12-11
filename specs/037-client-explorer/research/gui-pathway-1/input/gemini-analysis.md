# Rust GUI Framework Comparison & File Explorer Architecture Report

**Target Platform:** Windows (Mandatory)  
**Licensing Requirement:** Free / Unrestricted Commercial & Open-Source Use (MIT / Apache-2.0)  
**Core Technical Requirements:** 2D Texture Stitching, 3D glTF Visualization, Custom HLSL Shaders, Event-Driven Custom Widgets, and a Multi-Pane File Explorer Layout.

---

## 1. Executive Summary

Building a cross-platform desktop application in Rust that combines **retained desktop UI ergonomics** (resizable split panes, hierarchical file trees, selectable text, custom event-driven buttons) with **low-level GPU graphics** (2D texture compositing, 3D glTF PBR scenes, and HLSL shader injection) eliminates most early-stage Rust UI toolkits.

Under strict **Windows compatibility** and **unrestricted free licensing (MIT / Apache-2.0)** constraints:
1. **Slint** is eliminated due to its dual-licensing model (GPLv3 or commercial/splash-screen restrictions for proprietary desktop apps).
2. **GPUI** and **Makepad** are eliminated due to Windows backend maturity gaps or proprietary shader DSL lock-in that conflicts with native HLSL workflows.
3. **Bevy (`bevy` + `bevy_egui`)** and **Iced (`iced` + `wgpu` / `three-d`)** emerge as the two optimal production architectures, each optimizing for different ends of the engine-vs-application spectrum.

---

## 2. Ecosystem Comparison Matrix

| Framework | Paradigm & Renderer | 2D / 3D Abstraction | Widgets & Styling | Cross-Platform | Performance | License & Maturity |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **egui** (`eframe`) | Immediate mode; `egui-wgpu` (DX12/Vulkan/Metal/WebGPU) | **2D:** Built-in `Painter` (tessellated shapes).<br>**3D:** Embeds into `wgpu`, `three-d`, or `bevy` via render callbacks. | Rich built-in widgets + `egui_ltreeview`. Styling via programmatic `Visuals`/`Style` structs. | Win, macOS, Linux, Web (WASM), iOS, Android. | High for 60+ FPS dynamic tools; CPU tessellation scales with visible widget count. | **MIT / Apache-2.0.** Highest adoption in Rust dev tools and engine editors. |
| **Iced** (`iced_wgpu`) | Elm-inspired reactive retained; `wgpu` + `tiny-skia` | **2D:** `Canvas` widget (lyon vector geometry).<br>**3D:** `Shader` widget exposing raw `wgpu` pipelines. | Core desktop widgets + `pane_grid` + `text_editor`. Type-safe Rust `Theme` traits. | Win, macOS, Linux, Web (WASM). Mobile experimental. | High; event-driven dirty tracking yields zero idle CPU/GPU draw. | **MIT.** High & growing (powers System76's COSMIC desktop). Pre-1.0 API churn. |
| **Bevy** (`bevy_render` + `bevy_egui`) | ECS-driven retained engine; `wgpu` render graph | **2D & 3D Unified:** Native sprites, `RenderTarget` images, PBR glTF scenes, custom materials. | Pair with `bevy_egui` for desktop trees, split panes, and text editors. | Win, macOS, Linux, Web, iOS, Android. | High real-time throughput; requires `WinitSettings::desktop_app()` to throttle idle polling. | **MIT / Apache-2.0.** High maturity for 3D visualization and simulations. |
| **Slint** | Declarative `.slint` DSL; `wgpu`, Skia, Software | **2D:** Declarative `Path` and canvas items.<br>**3D:** Offscreen `wgpu::Texture` mapped to `slint::Image`. | Comprehensive standard widgets; Material/Fluent/Cupertino themes. | Win, macOS, Linux, Web, Mobile, MCUs. | Very high; compiled property bindings and low RAM footprint. | **GPLv3 / Commercial.** *Disqualified for unrestricted free closed-source use.* |
| **GPUI** | Hybrid immediate/retained; custom GPU (Metal / Blade) | **2D:** GPU-instanced quads, shadows, and subpixel text.<br>**3D:** Low-level Metal/Vulkan `Element` hooks only. | Minimal primitives (`div`); relies on `gpui-component`. Tailwind-style Rust builder API. | macOS, Linux, Win (DX backend lagging). No Web/Mobile. | Extreme; built for sub-16ms latency in the Zed code editor. | **Apache-2.0.** Trending rapidly, but lacks 3D abstractions and mature Windows parity. |
| **Dioxus** (Blitz) | React-like Signals; WebView (`wry`) or Blitz (`wgpu`/`vello`) | **2D/3D:** WebGL/WebGPU in WebView; `wgpu` surface embedding in Blitz. | HTML/SVG primitives + `dioxus-components`. Full standard CSS / Tailwind. | Web, Win, macOS, Linux, iOS, Android. | WebView: browser-bound.<br>Blitz: native GPU speed via Taffy + Stylo. | **MIT / Apache-2.0.** Large web community; native `wgpu` Blitz renderer still maturing. |
| **Makepad** | Live-editable DSL + Rust; custom shader engine | **2D & 3D Unified:** Everything is a live-compiled GPU shader (SDFs + forward 3D). | Built-in widget catalog; styling via live-reloading shader DSL properties. | Win (DX11), macOS, Linux, Web, Mobile, VR. | Very high; zero-abstraction GPU execution with sub-second live hot-reloading. | **MIT.** Niche adoption; bespoke shader DSL conflicts with raw HLSL pipelines. |

---

## 3. Implementing Core Graphics Requirements on Windows (`wgpu`)

Both **Iced** and **Bevy** render via `wgpu` (targeting DirectX 12 or Vulkan on Windows), providing direct access to hardware-accelerated pipelines.

### 3.1 Attaching Custom HLSL Shaders
`wgpu`'s shader translator (`naga`) compiles WGSL, SPIR-V, and GLSL frontends into HLSL/DXIL on Windows, but it does not parse raw HLSL directly as an input frontend. To attach existing `.hlsl` shaders:

1. **Compile HLSL to SPIR-V** at build time (`build.rs`) or runtime using **`hassle-rs`** (Rust bindings to Microsoft's DirectX Shader Compiler, `dxcompiler.dll`).
2. **Ingest SPIR-V into `wgpu`**:
   * In **Iced**: Create a `wgpu::ShaderModule` inside `shader::Primitive::prepare` using `wgpu::util::make_spirv(&spv_bytes)`.
   * In **Bevy**: Enable the `shader_format_spirv` Cargo feature and load the binary via `Shader::from_spirv(spv_bytes, file_path)` inside a custom `Material` or `Material2d`.
   * *(Optional Windows-only optimization)*: Pass precompiled DXIL bytecode directly to `wgpu` via `unsafe { device.create_shader_module_passthrough(...) }` to bypass SPIR-V translation.

```rust
// Example: Compiling HLSL to SPIR-V via hassle-rs
let spirv_bytes: Vec<u8> = hassle_rs::compile_hlsl(
    "custom_effect.hlsl",
    hlsl_source_code,
    "ps_main",
    "ps_6_0",
    &["-spirv", "-fspv-target-env=vulkan1.2"],
    &[],
)?;
```

### 3.2 Stitching 2D Textures into a Unified Image
Avoid CPU-side image buffer concatenation (`image` crate) for large tile maps or real-time updates. Perform GPU-side stitching:
* **Lossless Grid Compositing:** Allocate a destination `wgpu::Texture` with `TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING`. Issue `CommandEncoder::copy_texture_to_texture` calls to blit each source tile into its target `(x, y)` `Origin3d` offset in a single GPU submission.
* **Shader-Driven Compositing / Blending:** Bind sub-textures as a `texture_2d_array` (or `TEXTURE_BINDING_ARRAY`) and render a full-screen quad into an offscreen `wgpu::Texture` `RenderTarget`, then display that single texture handle in the UI pane.

### 3.3 Visualizing 3D glTF Files
* **Bevy (`bevy_gltf`):** Built-in, production-ready support for `.gltf` and `.glb` assets—including PBR metallic-roughness materials, tangent-space normal maps, skeletal animations, morph targets, and embedded cameras/lights (`asset_server.load("model.glb#Scene0")`).
* **Iced (`wgpu` / `three-d`):** Requires either pairing `iced::widget::Shader` with the **`three-d`** crate (which provides high-level glTF loading, PBR shading, and orbit camera controls) or parsing buffers manually with the **`gltf`** crate and writing a custom `wgpu` render pipeline.

### 3.4 Custom Clickable Event-Driven Buttons
* **Iced:** Implement the `iced::advanced::Widget` trait. Inside `Widget::update`, inspect `Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))` against `layout.bounds()`, call `shell.publish(Message::CustomButtonClicked)`, and capture the event.
* **Bevy / egui:** Allocate an interactive bounding box (`ui.allocate_rect(rect, egui::Sense::click())`) for custom vector/shader-drawn buttons and emit typed events into a Bevy `EventWriter<AppEvent>` when `.clicked()` triggers.

---

## 4. File Explorer UI Architecture Blueprints

To implement a split-pane file explorer (**Left Pane:** resizable hierarchical file tree; **Right Pane:** dynamic switcher between selectable text, 2D stitched images, and 3D glTF viewports), choose between two architectures:

### Architecture A: Engine-First Hybrid (`Bevy` + `bevy_egui`)
* **Best when:** 3D glTF fidelity (PBR lighting, animations, raycast mesh picking) and HLSL material experimentation are primary requirements.
* **How it works:**
  1. `egui::SidePanel::left` renders the resizable file tree (`egui_ltreeview` or nested `CollapsingHeader` nodes).
  2. `egui::CentralPanel` hosts the right content area. When viewing text, it renders `egui::TextEdit::multiline(...).code_editor()`.
  3. When viewing 2D stitched textures or 3D glTF models, `CentralPanel` uses a transparent frame (`egui::Frame::none()`) and updates Bevy's `Camera::viewport` to match the exact physical pixel `Rect` of the right pane.
  4. Configure `WinitSettings::desktop_app()` so Bevy sleeps when no input events or 3D animations are active.

```rust
// Synchronizing Bevy's 3D/2D Camera Viewport to egui's Right Content Pane
let rect = central_panel_response.rect;
let scale = window.scale_factor();
camera.viewport = Some(bevy::render::camera::Viewport {
    physical_position: UVec2::new((rect.min.x * scale) as u32, (rect.min.y * scale) as u32),
    physical_size: UVec2::new(
        (rect.width() * scale).max(1.0) as u32,
        (rect.height() * scale).max(1.0) as u32,
    ),
    ..default()
});
```

### Architecture B: App-First Reactive (`Iced` + `wgpu` / `three-d`)
* **Best when:** Desktop UI responsiveness, multi-window support, crisp high-DPI text rendering, fast incremental compile times (~10s vs. Bevy's ~45s), and strict state isolation are top priorities.
* **How it works:**
  1. `iced::widget::pane_grid` manages the draggable vertical splitter between the left file tree and right content pane.
  2. The left pane renders a virtualized `scrollable` list of flattened visible directory nodes.
  3. The right pane matches on an application state enum:
     * `PaneContent::Text(text_editor::Content)` $\rightarrow$ Native rope-backed text viewer/editor.
     * `PaneContent::Texture2D(StitchedShaderProgram)` $\rightarrow$ Custom `iced::widget::Shader` displaying the stitched `wgpu::Texture`.
     * `PaneContent::Model3D(GltfShaderProgram)` $\rightarrow$ Custom `iced::widget::Shader` driving `three-d` or a custom `wgpu` glTF pipeline.

---

## 5. Final Recommendation Summary

| Priority | Recommended Stack | Rationale |
| :--- | :--- | :--- |
| **Complex 3D glTF + HLSL Materials + Rapid Graphics Prototyping** | **`Bevy` + `bevy_egui` + `hassle-rs`** | Eliminates thousands of lines of custom PBR/glTF/animation boilerplate while providing a functional file tree and text viewer via `egui`. |
| **Desktop App Polish + Custom Event-Driven UI + Moderate 2D/3D** | **`Iced` + `three-d` + `hassle-rs`** | Superior retained layout engine (`pane_grid`), native event-driven `Widget` architecture, zero idle resource usage, and direct `wgpu` shader access. |