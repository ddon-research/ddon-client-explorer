Slots: none.

# Brief: plan-PREP4-SCENE: ready implementer briefs for the stage and scene export (037 B64, B79-B83, with B95, B99, B100)

Role: planner, plan-PREP4-SCENE, read-only. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: none.

## Why

The user, 2026-12-02: "What about scene / map exports and reconstructions? … the white dragon temple city should be a suitable example." SCENE-EXPORT-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scene-export-research-1/report.md`; stage 200, 169 models placed) cut B79 STAGE-READERS-1, B80 STAGE-RESOLVE-1, B81 STAGE-EXPORT-1, B82 the layout check's silent edits, B83 the effect path, with brief drafts beside the report written before CRATES-1 (main f121e24: `ddon-schema` is `ddon-client`, `ddon-container` is `ddon_client::container`, `ddon-explorer` split into `ddon_client::dti` and `ddon-client-fs`). PREP4-READERS (`research/prep4-readers/report.md`) then gave STAGE-READERS-1 the classes sti, omp, slt and nav, and cut LAYOUT-GROUP-1 (B95), STAGE-STREAM-1 (B99) and SCENERY-READ-1 (B100), which also feed the scene. The scene lane needs one ordered set of ready briefs. Scope (the user): a scene export places the stage's own models, layouts and collision; an NPC export never merges scenes.

## Inputs

- The scene research report and its drafts (`brief-draft-stage-readers-1.md`, `-stage-resolve-1.md`, `-stage-export-1.md`, `-stage-import-1.md`, `-collision-gltf-1.md`) and scripts (`research/scripts/scene-export-research-1/`).
- PREP4-READERS' drafts for B95, B99, B100 (`research/prep4-readers/brief-draft-{layout-group-1,stage-stream-1,scenery-read-1}.md`) and `census.md`.
- The backlog items: `rg -n '^- \[ \] B(64|79|80|81|82|83|95|99|100|107) ' C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md` (B107 RESOLVE-1 is the shared dependency resolver).
- The explorer `D:/ddon-client-explorer` main, its `AGENTS.md`, `tests/conformance/*.rs`. The running explorer packages and their files: MODEL-IBM-1 (`core-1`, model export), PARTS-DISPLAY-1 (`montage-1`, montage and parts); queued: TEXTURE-IMPORT-1 handoff, VERIFY-UNREAD-1, FONT-READ-1, GUI-READ-1, ARC-MANIFEST-1 (`arc-1`), MATERIAL-STATES-1.
- The samples' baseline: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/scene-st0200/` (the hand-made export the Rust one must match or beat).

## Do

1. **The order:** lay the scene lane out with dependencies and file globs: the stage readers (B79), the scene's other readers (B95, B99, B100), the stage resolver (B80, over B107's resolver), the stage export (B81) with its collision glTF, the layout check's silent edits (B82), the effect path (B83). Mark what can start now beside the running packages and what waits.
2. **Refresh each draft into a ready implementer brief draft** (CRATES-1's paths; the readers' classes as PREP4-READERS assigned them; acceptance a Rust conformance check on stage 200 with counts; Blender a preview only; the sample's numbers as the bar).
3. **The first to start:** name the package(s) that can start soonest, with worktree and branch from main.

## Never

- Never change git state in either repository, nor any code. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep4-scene/` and `research/scripts/prep4-scene/`.
- No model call.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/prep4-scene/report.md`. The report holds the order with dependencies and globs, what starts first, and the brief drafts beside it.
