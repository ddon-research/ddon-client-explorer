Slots: none.

# Brief: plan-GUI-PREP-1: the GUI's first four briefs, drafted against the architecture cut (037 B2181)

Role: planner, plan-GUI-PREP-1. Backlog B2181. Read-only. Time box: 45 minutes.

IDA: none.

## Why

**The user (2026-12-04):**
- "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI."
- "streaming support, lazy loading and can render files directly from .arc in-memory without needing to fully unpack it - this is important for the GUI aspect".

The GUI starts the moment the cut lands. This package drafts its briefs now, so no time is lost then.

**The count:** moves none.

## Read

- **The GUI ruling:** GUI-PATHWAY-1's `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/report.md`: eframe/egui 0.38 on wgpu 30, egui_dock, egui_kittest, and the two modes (the resource tree with text, 2D and 3D panes; the game-objects view later).
- **The cut:** LIB-API-0's `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/cut.tsv` and `packages.tsv`: the crates the GUI depends on, and the order SCHEMA-SPLIT-1, CLIENT-PORTS-1, LIB-SPLIT-1, TEST-KIT-1, CLI-HIDE-1.
- **The versions:** VERSIONS-0's `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-0/report.md`, "API": `ClientBuild` and `ReadContext`.
- **The groundwork, and what each left:**
  - TOC-1: `research/toc-1/handoff.md` (the index cache, the tree's extension filter);
  - RENDER-0: `research/render-0/handoff.md` (ddon-render, the thumbnail's time).
- **The backlog items:** B2155 to B2158 and B2165 in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md`. Print each with `rg -n '^- \[ \] B2155 '`, and so on; never read the file whole.
- **The explorer on main** (`D:/ddon-client-explorer`, read-only), including its AGENTS.md: the architecture tests and how a new crate is added.

## Do

Draft four briefs in this repository's brief format; `research/briefs/lib-api-1.md` is a recent example. Write them as `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-prep-1/brief-draft-<id>.md`:

1. **GUI-0 (B2155):** the shell, the virtualised resource tree from the index cache, the filters, docking, the command palette, and the Text, Fields, Hex and Dependencies tabs.
   - Every read goes through the library's ports (ByteSource and ResourceIndex), from `.arc` entries in memory, never an unpacked folder.
   - The tree opens from the cache and rescans in the background.
   - The build is shown.
   - Tests are egui_kittest rows.
   - Name the crate's row in `crates.tsv` and its architecture rule (the GUI depends on the library's api and impl crates, never on ddon-cli).
2. **GUI-2D-1 (B2156).**
3. **GUI-3D-1 (B2157):** RENDER-0 through `egui_wgpu::CallbackTrait`. The model's dependencies load lazily, through ResourceIndex.
4. **GUI-SOUND-1 (B2158).**

Each draft names:
- the crates it may depend on, after the cut;
- what it waits on (which cut package);
- its gate as a command with its seconds;
- its count, if any;
- its size.

**Also:** a one-page note, `gui-prep-1/report.md`, on what the cut must give the GUI that its packages do not yet promise. Give each gap a line naming the package that should take it.

## Rules

- Read-only: write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-prep-1/`, and make no git change.
- Never write into `D:/ddon-client-explorer`, `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- Four brief drafts and the report.
- Your final message is a summary of at most 300 words.
