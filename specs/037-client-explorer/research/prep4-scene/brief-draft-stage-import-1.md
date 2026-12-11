Slots: none.

**NOT READY:** waits for STAGE-EXPORT-1 (whose node extras it reads) and LAYOUT-CHECK-1 (whose reservation finding it must satisfy). New scenery needs a scheduler track writer and a new object kind an rOmParam writer: both out of scope here.

# Brief: plan-STAGE-IMPORT-1: an edited stage scene back to layout files and archives (037 B82's tail, B64)

Role: implementer, plan-STAGE-IMPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user's B64 asks for the way back: a moved, added or removed object and an edited model, packed back byte for byte when nothing changed. What works today on stage 200 (measured: `research/scene-export-research-1/report.md` §3): `pack` of `st0200.arc` (786 entries) and `st0200_00m00n.arc` (39) byte for byte; 51 of 51 layout, scheduler, collision, zone and occluder documents import identical; a move of +100 on x changes 2 bytes; an add with the reservation raised changes the counts.

## Where you work

As the coordinator places it, `git switch -c stage-import-1 main`; target under `C:/ddon-dwarf-reconstructor-rust/target/explorer/<worktree>`; scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-import-1/`. The explorer's `AGENTS.md` is binding. Gate: `cargo xtask check`, then conformance (release).

## Do

1. **`stage import <scene.glb> --out <folder>`** (`crates/ddon-cli/src/stage/import.rs`): reads the nodes STAGE-EXPORT-1 wrote with `extras.ddon = { file, id, kind, unit }`:
   - a moved, rotated or scaled node becomes the record's position, angle (SCENE-EVIDENCE-1's order, inverted) and scale; the record's other fields come from the original file;
   - a node without `extras.ddon.id` under a layout file's group is a new record copied from `extras.ddon.template`, with the next free id; its slot's `mSetInfoNeedNums` is raised when LAYOUT-CHECK-1's reservation finding would fire;
   - a removed node drops its record (the reservation kept as the file held it);
   - each changed layout file is written, and its archive goes through `replace` (or `pack` of the archive's folder).
2. **Edited meshes:** a scenery or object model whose mesh changed goes through `model import` with its sidecar. Collision is not rebuilt; LAYOUT-CHECK-1's stale-box finding refuses a moved collision until B38.
3. **Reported NotApplied:** a new scenery model, a new object kind, NPCs.
4. **Tests:** no edit; a move; a rotation; an add; a remove; an add past the reservation (raised).

## Done

- No edit: all 39 stage-200 layout files and both archives byte for byte.
- A move, an add and a remove each change only their records, checked in Rust against the documents of the result.
- `cargo xtask check` green, and the handoff.
