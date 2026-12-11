# GUI-0 handoff (037 B2155, plan-GUI-0)

Explorer branch `gui-0` in `D:/ddon-client-explorer-wt/model-vertex-1`, from main 0827062: c41f208 (the change), f426275 (rustfmt of the planted row), ab231ea (the driven rows that bring ddon-gui to 81.1% of its lines), af6b746 (main 34c3f3d merged in; Cargo.lock re-resolved). Nothing pushed. Moves none of 037's counts. It is package 4 of 7 on the GUI line, and it closes B39.

## What landed in the explorer

**The crate `crates/ddon-gui`** (lib `ddon_gui` and bin `ddon-client-explorer-gui`, `publish = false`):

| Module | What it holds |
|---|---|
| `src/main.rs`, `src/platform.rs` | The composition root: eframe on wgpu with `Backends::DX12` under `cfg(windows)`, `system_font_fallback` (the `system_fonts` feature) for Japanese glyphs, rfd pickers, drag and drop, `DDON_CLIENT_DIR` at start, the cache file at `%LOCALAPPDATA%/ddon-client-explorer/index/<rom path>.idx`, worker threads. Nothing else touches a file, the environment or a process. |
| `client` | `Client` (a byte source, the build, the `VersionList`, an optional `CacheFile` of read and write closures); `Client::archive` holds one `.arc` in a `MemorySource`; `open` (from the cache's list through `build_cached`, or from the source's list without a usable cache) and `rescan`; `CacheState` (in memory, indexed, cached with N changed, rescanned with added, removed and changed); `BuildShown` (recorded, absent with the name the user types, malformed). |
| `tree` | `Tree::of` over `tree_entries` (kept records, the skipped ones counted by extension), sorted by path; `Filter` (class, archive, globset glob over `path/with/slashes.ext`, case-blind text); `rows` flattens folders, open or closed, for `ScrollArea::show_rows`. |
| `content` | `Records::read` (one `open_entry` stream of the stored bytes); `text` (`ddon_export::document::export_viewed` with an `Enricher` whose reader finds a path through the index and the source; for `rShaderPackage`, each program's `read_token_stream` then `hlsl::decompile`); `fields` (`ClassInfo::field_table`); `hex_page` (4 KiB pages); `Dependency` (a `resolve::Node` one level at a time, `Status` and `Completeness` from the library). |
| `palette` | Commands and paths matched by substring, those beginning with the query first. |
| `state` | `State`: every read is a job (`Spawn`), its result comes back over an mpsc channel and asks for a repaint; generations drop stale results. Filtering runs as a job too. |
| `ui` | `Explorer::ui(&mut Ui)`: menu, egui_dock (Tree left; Text, Fields, Hex, Dependencies; Notes below), status bar, palette window on Ctrl+Shift+P (Ctrl+P paths only). |

**Reads.** The tree comes from the index alone. Selecting a record reads its stored bytes once, and every tab shares them. The root's references come from those bytes (`deps::references` over `Named`), each child only located. Expanding a child reads that child's record once (`Resolver::references`). The window never unpacks and never writes into the client folder.

**Tables:** `crates.tsv` row as the brief gives it. `externals.tsv` has new rows `eframe`, `egui_dock` and `rfd` (each `ddon-gui`), and `globset` gains `ddon-gui`. `deny.toml`:
- bans for `eframe`, `egui_dock` and `rfd`, each wrapped by `ddon-gui`;
- `globset`'s wrappers gain `ddon-gui`, `image`'s gain `eframe` (its icon decoding), and `wgpu`'s gain `egui-wgpu`, so wgpu reaches the window only through eframe;
- licences `OFL-1.1` and `Ubuntu-font-1.0`, each with its reason.

**Architecture tests:** `the_window_depends_on_the_library_and_never_on_the_command_line`, 2 rows over the real tables with a planted `ddon-gui -> ddon-cli`: allowed-edges reports `ddon-gui -> ddon-cli (dependency)`, layers reports `ddon-gui (app) -> ddon-cli (app)`. The suite has 70 tests, all passing, in 1.4 s.

**Dependencies** (newest stable on 2026-12-05): eframe and egui 0.38.0 (MIT OR Apache-2.0), egui_dock 0.23.0 (MIT), rfd 0.18.0 (MIT), and egui_kittest 0.38.0 (MIT OR Apache-2.0) as a dev-dependency. wgpu resolves to 30.0.2, the same version ddon-render uses, so the graph has one wgpu.

## Rows

`crates/ddon-gui/tests/window/` holds 40 tests, which run in 0.21 s once built:
- `opening`:
  - `a_client_opens_from_its_cache_and_rescans`, 6 rows: no cache, an unchanged cache, one changed archive, an added archive, a removed archive, a malformed cache. Each checks the opened state, the rescanned state and the archive count. The unchanged-cache row asserts 0 bytes read.
  - The build named from the version list: 3 rows (recorded, absent, malformed), plus `pc-benchmark` as the name the user gives.
  - One `.arc` in memory: `NoCache`, 4 records.
- `filters`:
  - `a_filter_keeps_the_records_it_names`, 9 rows: none, a class, an archive, a glob, text in any case, the four combined, nothing matches, an archive the tree does not hold, a skipped extension (`**/*.arc` keeps nothing).
  - Skipped records counted by extension (`arc` 1).
  - A glob that does not parse is refused.
  - Folders open and closed, 4 rows; every folder opens for a filter.
- `reads` (a `Counted` source):
  - **Selecting one record:** 2 rows, a texture and a material. Each makes exactly 1 read of `datasize` bytes, from its own archive only.
  - **Opening from the cache:** 0 bytes read.
  - **Expanding a dependency:** the material's 2 textures come from its bytes already read, with no further read; the completeness counts 3 resolved. Expanding each texture makes 2 reads in all, together the two textures' `datasize`.
  - **One `.arc` in memory against the same archive under FsSource:** the same rows (paths and classes) and the same Text tab, with the build number left out on both sides. The client folder is byte-identical before and after, and the only file written is the cache file.
  - **A texture of version 0x20ee:** the library keeps it as `Unknown`. The Text tab names `rTexture`, the build `02030004` and `"version": 8430`, and the Hex tab shows its bytes.
- `drawn` (egui_kittest `Harness`, no GPU):
  - filter, select, then Text, Fields, Hex and Dependencies, each by its accessible label;
  - the palette jumps to `stage/st01/sky.tex`;
  - the status bar shows the build in its 3 states and `5 records in 2 archives`;
  - the build name typed;
  - `every_input_widget_has_a_name`.

**Accessibility.** egui_dock 0.23 gives its splitters (`Role::Splitter`) no name, so kittest's stock check fails on its two splitters. The harness turns that check off. `every_input_widget_has_a_name` runs the same `unnamed_widgets()` check with the splitters left out, on each tab and with the palette open. Every input widget of ddon-gui has a name.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test --locked -p ddon-gui` (built) | 0.38 (55 window rows; `driven` adds 15) |
| `cargo test --locked -p xtask --test architecture` | 1.4 (70) |
| `cargo xtask conformance gui` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, cold lane build of the debug test binaries) | 263 in all; the window row 58.8 |
| `cargo xtask check` (on ab231ea) | 707, exit 0 (lint 12, doc 179, deny 5, coverage 509; ddon-gui 81.1%, workspace 87.7%). The first run failed coverage at ddon-gui 74.4% (1,241 s cold); the driven rows fixed it. After the merge: deny ok, fmt ok, ddon-gui and architecture tests pass |
| `git merge-tree --write-tree main HEAD` | clean: 5277f81c, the tip's own tree (af6b746) |

The family is `window` (`crates/ddon-gui/tests/conformance/window.rs`). The conformance run above used its first name, `gui`, which ddon-export's font rows also match. The rename is in the commit.

## The real client (debug build, conformance row)

| Step | Measured |
|---|---|
| Index built and cache written, no cache | 31.2 s |
| **Tree from the cache** (stat the cached archives, 0 tables read, then `Tree::of`) | **9.2 s** in debug; TOC-1's release figure for the same index was 1.2 to 2.2 s |
| From the cache plus its rescan (the folder walk) | 17.0 s; `Rescanned { added: 0, removed: 0, changed: 0 }` |
| Class filter over 317,558 records | 4 ms (rTexture: 81,927 kept), 3 ms (rGUIMessage: 6,840 kept) |
| Glob and text filter | 881 ms in debug, so filtering runs on a worker job, never on the UI thread |
| `effect/mod/cm/m_cm00_00/m_cm00_00_00_AM.tex` | 800 stored bytes, Text 700 bytes |
| `ui/00_message/achievement/achievement_category.gmd` | 208 stored bytes, Text 5,567 bytes |

**Not measured:** the release-build time to the first frame and the peak working set. The time box ran out first. TOC-1 measured the same index from the cache at 1.2 to 2.2 s and 240 to 272 MB in release.

## Not done, or done differently

- **GMD translation:** the Text tab exports GMD through the document with the enricher. No translation CSV is loaded: the window has no picker for one, so `Translation::text` is not wired.
- **Hex:** the entry is read once through the stored-bytes stream (`open_entry`), and every tab shares it; Hex pages it 4 KiB at a time. A compressed entry cannot be paged from its stored stream without decoding what comes before, so no page-by-page stream was added.
- **The clipboard feature of eframe is off.** It brings arboard, whose clipboard-win and error-code are BSL-1.0, a licence `deny.toml` does not list. Copying from the Text tab waits on that ruling.
- **Rescan command:** a manual rescan rereads the cache file and walks the source.
