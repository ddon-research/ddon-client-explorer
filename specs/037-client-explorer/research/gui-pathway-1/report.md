
1. The outside analysis: of its 35 claims, 20 checked, 6 wrong and 9 unverifiable. The two architectures it proposes fail on current versions: three-d draws through OpenGL, and its egui code does not build on egui 0.38. Its HLSL route cannot apply, because the client's shaders are Direct3D 9 programs.
2. The toolkit stays eframe/egui, moved to 0.38 on wgpu 30, with a UI-free `ddon-render`. Nothing since 20e7ab2 changes that ruling.
3. Every view maps to an existing domain or CLI entry. The gaps are a shared library (document, texture, font, glTF and the scene assembler writing in memory), items and events.
4. Seven packages, in order: three can start under B39's hold (LIB-SPLIT-1, TOC-1, RENDER-0) and four need it lifted. None moves a 037 count.
5. Every condition the hold names is closed in tasks.md (B21, B62, B63, B81, B107). Lifting the hold is the user's decision.

## The analysis's verdict (claims.tsv, 35 claims C1–C35, plus 6 omissions O1–O6)

**Wrong (6 of 35), the ones that matter:**
- **C33:** "iced's Shader widget driving three-d" cannot work. three-d 0.19.0 renders through OpenGL (glow ^0.17), while iced's widget hands out a wgpu device.
- **C20:** Architecture A's code uses `SidePanel::left` and `Frame::none()`. egui deprecated `SidePanel` in 0.34.0 (2026-03-26) and removed it in 0.35.0, and 0.38 has no `Frame::none()`. `bevy::render::camera::Viewport` is now `bevy::camera::Viewport`. bevy_egui 0.43.1 is still on egui ^0.36.
- **C21, Slint:** it is not "GPLv3/commercial". Its Royalty-free 2.0 licence allows desktop apps, closed-source ones included, with an About-dialog widget or a web badge. It forbids exposing Slint's APIs.
- **C24, GPUI:** the claim that its Windows support lags is dated. Zed shipped on Windows on 2025-10-15 with a DirectX 11 renderer.
- **C26:** Makepad's licence is MIT OR Apache-2.0, not MIT alone.
- **C35:** the requirements frame is not the user's. The analysis assumes HLSL injection, texture stitching and closed-source licensing; the explorer is MIT.

**Checked but not applicable (C29, C30):** hassle-rs uses DXC, which only compiles shader model 6 and up. wgpu 30's passthrough accepts DXIL, HLSL, SPIR-V and a few others, but no D3D9 bytecode. The client's programs are `vs_3_0`, `ps_3_0` and `ps_2_0` token streams (`shader_package/program.rs`).

**Unverifiable (9 of 35):** compile times, idle draw cost, mobile support, and COSMIC.

**What it leaves out:**
- **Accessibility:** egui always depends on AccessKit 0.25.2. iced has no AccessKit code, and its issue has been open since 2020.
- **IME and Japanese glyphs for GMD text:** egui 0.37 added a system-font provider.
- **The licences of egui's default fonts:** OFL-1.1 and Ubuntu-font-1.0, which `deny.toml` does not list.
- **A virtualised tree:** about 336k entries.
- **Docking:** egui_dock 0.23 and egui_tiles 0.19, both on egui 0.38.
- **Headless UI tests:** egui_kittest 0.38.

## The toolkit ruling

**eframe/egui 0.38** (wgpu 30), with egui_dock and egui_kittest.

Weighed against the user's design:
- **Docking, theming and DPI:** egui and egui_dock cover them.
- **Keyboard and accessibility:** the AccessKit tree comes built in, and kittest fails a test when an input widget has no accessible name.
- **One 3D route:** `egui_wgpu::CallbackTrait`.
- **The other three toolkits:**
  - iced has no accessibility and no release since 0.14 (2025-12-07, 362 days).
  - Slint needs a licence exception and gives wgpu only behind unstable features.
  - Bevy brings an ECS for a data browser, and bevy_egui lags two egui releases.
- **The command palette** is hand-built in every toolkit.

**Before using egui_ltreeview:** it is still on egui ^0.37 and does not claim to lay out only the visible rows. Use a flattened list through `ScrollArea::show_rows`.

**What would overturn the ruling:**
1. The user means a native Fluent look by "modern UX". Then the candidate is Slint under the royalty-free licence.
2. iced releases with AccessKit and a virtual list.
3. The 3D view must become an engine with animated PBR scenes. Then Bevy, once bevy_egui catches up.

## The two modes, mapped to entry points (explorer 819641f)

**Resource mode**

The tree and filters:
- The tree comes from `ddon_client_fs::ArchiveIndex` (319,556 records).
- Class filter: `catalog::by_extension` and `by_class`.
- Path filter: globset, already a dependency.
- Text filter: a substring match over the path.
- The index build time is unmeasured, so the tree is built on a background thread.

The content pane has these tabs:

| Tab | Entry point |
|---|---|
| Text, the JSON document | `ddon_cli::document::export_viewed` with `enrich::Enricher` (gap: it is in the CLI crate) |
| Text, shaders | `shader_package::hlsl::decompile` and `program::read_token_stream().listed()`, both in the domain; `fxc` disassembly stays optional |
| Text, GMD | `gui_message` with `enrich::Translation::text` |
| 2D, textures | `ddon_client::texture`, decoded by `ddon_cli::texture` (gap: in the CLI) |
| 2D, font pages | `ddon_cli::font` (gap: in the CLI) |
| 2D, `.gui` screens | after B89 |
| 3D, one model | `ddon_cli::model`'s glTF, drawn from memory |
| 3D, collision | `ddon_cli::collision` |
| Fields | `ClassInfo::field_table` |
| Hex | the entry's bytes |
| Dependencies | `Resolver::tree` and its completeness |

**Game-object mode (B84)**

Assemblers exist for these, but they write folders, and a sink that writes in memory is the gap:
- NPC: `npc export`, B62.
- Enemy: `enemy export`.
- Stage: `stage export`, B81.

These have none yet:
- **GUIs:** B88, B89 and B1997 are queued.
- **Items:** the weapon table's edges exist (B2058) but no assembler.
- **Events:** only `event list` exists; event scenes need research first.

## Architecture and testing

- **Dependency direction:** `ddon-client` → `ddon-client-fs` → **`ddon-export`** (new; the decoders, the document, the glTF builder and the scene assembler behind a folder-or-memory sink; it carries image, gltf and symphonia, which the domain must not) → `ddon-cli` and **`ddon-gui`**.
- **`ddon-render`** depends only on wgpu, glam and gltf. It draws an in-memory glTF, so the viewer shows exactly what the exports write.
- **The platform layer** sits in `ddon-gui`'s composition root. It holds eframe/winit, rfd, the font provider and the choice of wgpu backend (DX12 on Windows), with any `cfg(windows)` code only there. Another OS later is an addition in that one place.
- **Tests:**
  - The app's state (tree model, filters, selection to view, mode switch) is plain Rust over a fake client source of schema-written files, in rstest rows.
  - The UI is driven through an egui_kittest `Harness` and queried by accessible label, with no GPU.
  - `ddon-render` keeps its logic on the CPU. One GPU test reports `unavailable` when there is no adapter.
  - Conformance rows read one named file each.

## Packages, in order

| # | Package | Size | Shows when done | Count | Under the hold |
|---|---|---|---|---|---|
| 1 | LIB-SPLIT-1, which is MEDIA-1 broadened: `ddon-export` with the in-memory sink | L | the exports byte-identical on named samples | none | **yes** (CLI work) |
| 2 | TOC-1 remainder: archive tables from a prefix and single-entry reads, with the index build timed | M | the tree's load time | none | **yes** |
| 3 | RENDER-0: `ddon-render` plus a CLI `render` writing a PNG thumbnail | M–L | a model PNG from the export's glTF | none | **yes** (no UI) |
| 4 | GUI-0: shell, resource tree, filters, docking, palette, the Text, Fields, Hex and Dependencies tabs, kittest | L | browse and search the client | none | needs the lift |
| 5 | GUI-2D-1: textures, fonts, and `.gui` screens after B89 | M | images | none | needs the lift |
| 6 | GUI-3D-1: model and collision through the callback | M | one model | none | needs the lift |
| 7 | GUI-OBJECTS-1 (B84): NPC, enemy and stage | L | assembled objects | none | needs the lift |

Later: an item assembler, event-scene research, and sound if the user wants it.

## Questions for the user

1. Every condition the hold named is now closed in tasks.md (B21, B62, B63, B81, B107). Do you lift B39's hold?
2. Is egui's look acceptable as "modern UX", or do you mean the native Windows 11 look?
3. Should the resource mode also play sound? Your list does not name it.

**Files:** all under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/`.
- **The claim table:** `claims.tsv`. It is a `.tsv`, not the `claims.md` the brief asked for, because subagents may not write `.md` reports.
- **Scripts and their outputs**, in `scripts/`:
  - `crates_versions.py` → `.out.tsv` (34 crates, crates.io, 2026-12-04);
  - `crates_deps.py` → `.out.tsv` (15 crate versions);
  - `licences_extra.out.txt`;
  - `egui_CHANGELOG_0.38.0.md`, `egui038_frame.html`, `wgpu30_device.html`, `wgpu30_passthrough.html`;
  - `explorer-AGENTS-819641f.md`, a snapshot of the explorer's AGENTS.md.

**Sources:**
- crates.io API;
- docs.rs: egui 0.38.0, bevy 0.20.1, iced 0.14.0, wgpu and wgpu-types 30.0.2, naga 30.0.2;
- [three-d](https://github.com/asny/three-d);
- [Slint Royalty-free 2.0](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md);
- [Zed for Windows](https://zed.dev/blog/zed-for-windows-is-here);
- [FXC shader models](https://learn.microsoft.com/en-us/windows/win32/direct3dtools/dx-graphics-tools-fxc-using);
- [egui_ltreeview](https://github.com/LennysLounge/egui_ltreeview);
- GitHub API for iced, egui and AccessKit activity.
