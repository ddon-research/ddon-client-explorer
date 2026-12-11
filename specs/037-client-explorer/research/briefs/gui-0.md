Slots: none.

# Brief: plan-GUI-0: the explorer's window, the resource tree and the text tabs (037 B2155)

Role: implementer, plan-GUI-0. Backlog B2155 (037). Size L. Time box: 4 hours. At 3 hours 45, commit and end with a handoff.

IDA: none.

**Draft (GUI-PREP-1, 2026-12-04).** Written before the cut landed. Before sending it, the coordinator checks every crate and item name below against the merged cut: SCHEMA-SPLIT-1, CLIENT-PORTS-1, LIB-SPLIT-1 and TEST-KIT-1.

## Why

**The user (2026-12-04):**
- "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI."
- "streaming support, lazy loading and can render files directly from .arc in-memory without needing to fully unpack it - this is important for the GUI aspect where I imagine not everyone wants to always unpack everything."
- The user lifted B39's hold and chose egui's look.

**The plan:**
- GUI-PATHWAY-1 gives the toolkit and the views: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/report.md`. Its sections "The toolkit ruling", "The two modes, mapped to entry points" and "Architecture and testing" apply.
- LIB-API-0's cut gives the crates the window depends on: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/cut.tsv`, row `gui`.
- TOC-1 gives the index cache and the tree's extension filter: `research/toc-1/handoff.md`.
- VERSIONS-0 gives the client build: `research/versions-0/report.md`, section "API".

**The count:** none of 037's counts move. This is the GUI line's package 4 of 7 (GUI-PATHWAY-1 "Packages, in order"), and it closes B39.

## Waits on

- **The cut, through TEST-KIT-1:**
  - CLIENT-PORTS-1 gives the ports, MemorySource, FsSource and the build.
  - LIB-SPLIT-1 gives the enriched document in memory.
  - TEST-KIT-1 gives the synthetic client and the counting source.
- **CLI-HIDE-1:** merged (explorer 0827062, 2026-12-05). PUBLISH-READY-1 and CI-PUBLISH-1 wait on the user's answers (the zlib dependency, the crates.io owners) and touch no GUI file, so GUI-0 starts beside them (the coordinator's ruling).
- **Running lanes:** none. The work goes in a new crate plus one row each in `crates.tsv`, `externals.tsv`, `deny.toml` and the workspace `Cargo.toml`.

## The crate and its rule

- **`crates/ddon-gui`**, the binary `ddon-client-explorer-gui`, `publish = false`. The user ruled that the GUI is not published (`research/lib-api-0/decisions.md`).
- **Its row in `xtask/architecture/crates.tsv`:**

  ```
  ddon-gui	app	ddon-schema-api ddon-schema ddon-client-api ddon-client ddon-client-fs ddon-export	ddon-client-test
  ```

  GUI-3D-1 adds `ddon-render` to this row. GUI-0 does not add it.
- **The rule: the GUI depends on the library's api and impl crates, and never on ddon-cli.**
  - `Layer::may_use` already refuses an app depending on an app (`xtask/src/architecture.rs`, rule `LAYERS`), and the `crates.tsv` row leaves `ddon-cli` out (rule allowed-edges).
  - Add one planted row to each of the two tests' tables: `ddon-gui -> ddon-cli`. Both tests must fail on it, naming the rule and the edge.
- **`externals.tsv`:**
  - New rows: `eframe`, `egui_dock` and `rfd`, each allowing `ddon-gui`.
  - Add `ddon-gui` to `globset`'s row.
  - Each row also gets a `deny.toml` `[bans] deny` entry with its `wrappers`, as the explorer's AGENTS.md "Architecture" asks.
  - Take wgpu through `eframe::egui_wgpu::wgpu`, so `wgpu`'s row stays `ddon-render` alone.
  - `egui_kittest` is a dev-dependency only, so it needs no row.
- **`deny.toml` licences:** egui's default fonts, OFL-1.1 and Ubuntu-font-1.0, each with its reason (GUI-PATHWAY-1, "What it leaves out").
- **Crates, at their newest stable releases** (measured: gui-pathway-1 `scripts/crates_versions.out.tsv`, 2026-12-04): eframe and egui 0.38.0, egui_dock 0.23.0, egui_kittest 0.38.0, rfd 0.18.0. Put each crate's version and licence in the commit.
- **Don't use egui_ltreeview.** It is on egui ^0.37 and does not virtualise. Build the tree as a flattened row list drawn through `ScrollArea::show_rows`.

## Do

1. **The composition root and the platform layer**, in `src/main.rs` and a `platform` module, and nowhere else:
   - eframe with the wgpu renderer, Direct3D 12 on Windows;
   - rfd for picking a folder or an `.arc`;
   - egui's system-font provider, so GMD text shows its Japanese glyphs;
   - the index cache's location under the user's local application data, never inside the client folder;
   - any `cfg(windows)` code;
   - reading the environment.

   Everything below the root is plain Rust over the library's ports, with no file, environment or process access of its own.
2. **Every read goes through the ports.**
   - The tree comes from `ResourceIndex`. Each entry's bytes come from one `ByteSource` read of that entry, made when the user selects it.
   - The window never unpacks an archive and never writes into the client folder.
   - There are two ways to open a client:
     - a client folder, through `ddon-client-fs`'s FsSource;
     - one `.arc`, opened or dropped onto the window, read into a `MemorySource`. It gives the same tree, the same tabs and the same refusals.
3. **The tree opens from the cache and rescans in the background.**
   - The cached path: from the cache, the window lists the archives, stats them and reads only the changed tables (TOC-1's `build_cached` and `stamps`; measured: toc-1 handoff "The index measured", 1.2 to 2.2 s).
   - On a worker thread, it then walks the folder to find archives a patch added (measured: toc-1 handoff, about 12 s of the walk). The tree updates in place when the walk finishes.
   - Without a cache, the tree shows a progress state while the index builds.
   - The UI thread never blocks on a read. Workers send their results over a channel and call `request_repaint`.
4. **The tree and its filters:**
   - The rows are TOC-1's `tree_entries` (measured: toc-1 handoff, 317,558 kept of 319,556 records). The skipped records are shown with a count per extension, so nothing is dropped silently.
   - Folders collapse and expand.
   - There are four filters:
     - class, through `catalog::by_extension` and `by_class`;
     - archive;
     - path glob, through globset;
     - text, as a substring of the path.
   - Filtering 317,558 rows must not stall a frame. If one pass over the rows does not fit in a frame, filter on the worker. Measure the time and report it.
5. **The build is shown.** The status bar shows:
   - the client build from `ResourceIndex`: a recorded number, or absent or malformed, by name, as VERSIONS-0 defines them;
   - the record and archive counts;
   - the cache state: cached, rescanning, or the number of archives changed.

   A build without a versionlist takes the name the user gives, such as `pc-benchmark`.
6. **Docking and the palette:**
   - Lay out the tree, the content tabs and a notes pane with egui_dock.
   - A command palette, hand-built on Ctrl+Shift+P, runs the window's commands and jumps to a path. Ctrl+P is path-only.
   - Rank matches by substring and then by prefix. If you use a matcher crate instead, name it with its version and licence.
7. **The content tabs.** Each reads the selected entry once and shares the bytes:
   - **Text:**
     - the JSON document with enrichment, through ddon-export's in-memory document, its enricher reading the client through `ResourceIndex` and `ByteSource`;
     - shaders, through `shader_package::hlsl::decompile` and `program::read_token_stream().listed()`;
     - GMD, through `gui_message` with `enrich::Translation::text`.

     A file of an unknown version shows the library's refusal, which names the class, the word and the build (VERSIONS-0). Its Hex tab still works.
   - **Fields:** `ClassInfo::field_table`.
   - **Hex:**
     - The entry's decoded bytes, paged by offset.
     - An entry larger than one page is read through `ByteSource`'s stream, one page at a time.
     - The archive's stored size and the decoded size are both shown.
   - **Dependencies:**
     - One level of references at a time. Expanding a node makes one `ResourceIndex` lookup per child, at that moment.
     - Each child is shown as resolved, missing, not applied or run-time only, with the node's `Completeness`.
     - The whole tree is never built up front.
8. **Accessibility:** every input widget has an accessible name. egui_kittest fails a test when one does not.

## Tests

The explorer's AGENTS.md "Tests" rules apply: tests go in `crates/ddon-gui/tests/`, as rstest tables, with no `#[cfg(test)]` in `src/`.

- **The app's state, in plain Rust:** the tree model, the filters, the selection-to-tab mapping and the open, cache and rescan states. They run over TEST-KIT-1's synthetic client: archives written by the library's ARC writer, a versionlist, and a counting `ByteSource`.
  - **Filters**, one row per class: none, a class, an archive, a glob, text, the four combined, a filter that matches nothing, and a skipped extension.
  - **Open**, one row per class: no cache, an unchanged cache, one changed archive, an added archive, a removed archive, a malformed cache, and a malformed versionlist.
  - **Lazy reads:** selecting one entry reads exactly that entry's stored bytes. Opening the tree from the cache reads no entry. Expanding one dependency level reads one entry per child. Each row asserts the counting source's totals.
  - **One `.arc` in memory:** it gives the same rows and tabs as the same archive under FsSource.
- **The UI, driven through egui_kittest's `Harness`** by accessible label, with no GPU:
  - open the synthetic client, then filter, select, and switch through Text, Fields, Hex and Dependencies;
  - the palette jumps to a path;
  - the status bar shows the build in each of its three states.
- **No writes:** every row runs in a temporary directory and checks that the client folder is unchanged and that nothing was written outside the cache file.
- **The real client:** one row over `DDON_CLIENT_DIR`, through TEST-KIT-1's conformance runner, which reports `unavailable` without the folder. It opens the cache, then selects one named `.tex` and one named `.gmd` and reads each one's Text tab.
  - Report the wall time to the first frame with the tree from the cache, and the peak working set.
  - TOC-1's index peak was 240 to 272 MB (measured: toc-1 handoff, "The index measured").

## Where you work

- **The lane:** `D:/ddon-client-explorer-wt/model-vertex-1`: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c gui-0 main`, main at 0827062 (CLI-HIDE-1 merged) or later. CLI-HIDE-1 moved items: its old-to-new table is in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/cli-hide-1/handoff.md`. **Memory:** `CARGO_BUILD_JOBS=12`, one heavy gate at a time. Before you hand back: `cargo clean --profile dev` and `--profile release`, and remove `target/llvm-cov-target` (the lane reached 155 GiB once).
- **Build on D,** in the lane's own `target/`, with no `CARGO_TARGET_DIR`. Stop if D has under 60 GB free.
- **The handoff** and anything it cites are committed under `specs/037-client-explorer/research/gui-0/` on your agent worktree's branch.
- **The explorer's AGENTS.md binds you:** comments state what the code is now, with no reference to the reconstructor or a task id; no `unwrap`; tests in `tests/`.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test --locked -p ddon-gui` (state and kittest rows, built) | under 10 |
| The architecture tests, with the planted `ddon-gui -> ddon-cli` rows | under 60 |
| `cargo xtask conformance <the GUI family TEST-KIT-1 names>` (today `archive`: 6 s with a built debug binary, explorer AGENTS.md "Commands") | measure it |
| `cargo xtask check` | about 350 warm and 520 cold before eframe (explorer AGENTS.md "Commands"); report the new time |

- Commits are signed.
- Push nothing.
- Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`, and never delete files by hand.

## Done

- `ddon-gui` builds and opens a client folder or one `.arc`, with the tree, the filters, docking, the palette, the build in the status bar, and the four tabs.
- The crate's row and the planted rows are in place, and the architecture tests pass.
- The lazy-read rows show their byte counts.
- The tip holds main, shown by `git merge-tree --write-tree main HEAD`.
- The handoff is at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-0/handoff.md`. It gives each gate's seconds, the time to the first frame from the cache, and the peak working set.
