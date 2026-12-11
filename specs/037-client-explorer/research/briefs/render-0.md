Slots: none.

# Brief: plan-RENDER-0: a UI-free `ddon-render` crate draws an exported glTF, with a CLI `render` thumbnail (037 B2154)

Role: implementer, plan-RENDER-0. Backlog B2154 (037). Size M to L, first turn. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The user's direction (2026-12-04):** a GUI with a file-tree mode, whose content pane shows text, 2D and 3D, and a game-objects mode.
- Windows only for now, open to other platforms later.
- egui's look.
- The user lifted the GUI hold (B39) the same day.

GUI-PATHWAY-1's plan is in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/report.md`; read its architecture section. Its package 3 is RENDER-0: a UI-free renderer that GUI-3D-1 later puts into egui through `egui_wgpu::CallbackTrait`.

**The count:** moves none of 037's counts. It is the GUI line's 3D base.

## Do

1. **The crate:** a new workspace crate `ddon-render`, depending only on wgpu 30, glam and gltf (check the newest stable versions, and their licences against `deny.toml`).
   - It draws an in-memory glTF document (what the explorer's model export writes) into an offscreen texture:
     - base colour textures;
     - vertex colours;
     - a fixed key light;
     - a camera fitted to the bounds.
   - It has no UI and no file access; the caller hands it the document and its buffers.
2. **The CLI:** `render <model or glTF> --out <png> [--size N]`. For a client model it runs the export in memory, then draws it.
3. **Tests:**
   - the CPU side (camera fit, the scene built from a glTF, material mapping) in rstest rows;
   - one GPU test that draws a small glTF and checks pixels, reported `unavailable` (skipped with its reason) when no adapter exists, never passed.
4. **The real run:** render the goblin's model (`em010100`) and one NPC part, and say the seconds and what the PNGs show. Look at them yourself (Read the PNG).

## Where you work

- **The lane:** the explorer is its own repository. Use the idle lane `D:/ddon-client-explorer-wt/nav-read-1`: `git -C D:/ddon-client-explorer-wt/nav-read-1 switch -c render-0 main` (main is 819641f or later).
- **Build:** use the lane's own `target/` on D, with no `CARGO_TARGET_DIR`. Stop and say so if D falls under 60 GB free.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/render-0/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/render-0/` on your agent worktree's branch. No render and no game file is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** STAGE-IMPORT-1, ENEMY-LOOK-1 and ENRICH-4 work in `ddon-cli`'s stage, enemy, material and enrichment files. Add your CLI command in its own module, and touch only `ddon-cli`'s command list besides it. Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The real renders | measure them |
| The xtask's `check` | about 530 to 1,010 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the crate, the command and their rows;
- the renders' seconds and what they show;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/render-0/handoff.md`, with each gate's seconds.
