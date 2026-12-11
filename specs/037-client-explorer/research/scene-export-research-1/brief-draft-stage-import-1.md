Slots: none.

**NOT READY:** this package waits for STAGE-EXPORT-1, whose node extras it reads, and for the `need_nums` check of step 1, which can land on its own first.

# Brief: plan-STAGE-IMPORT-1: an edited stage scene back to layout files and archives (037 B64)

Role: implementer, plan-STAGE-IMPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user's B64 asks for the way back: a moved, added or removed object, and an edited model, packed back with `pack`/`replace`, byte for byte when nothing changed. SCENE-EXPORT-RESEARCH-1 (report §3) measured what works today on stage 200:
- `pack` of the extracted `st0200.arc` (786 entries) and `st0200_00m00n.arc` (39) is byte for byte;
- the 51 layout, scheduler, collision, zone and occluder documents import byte for byte;
- moving a record by +100 on x changes 2 bytes, and `replace` puts the file back in the archive;
- adding a record works when the document's `need_nums` is raised by hand. **`check` also accepts the record without raising the count**, and the game sizes its buffer from that count (`stage-layouts.md`, "How the load builds it").

## Where you work

The core lane, after STAGE-EXPORT-1, on a new branch `stage-import-1` from `main`. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-import-1/`.

## Do

1. **rLayout's `need_nums` is derived:**
   - the writer computes each kind's count from the records, and `check` reports a document whose counts disagree, at the place in the document;
   - measure first that all 13,648 files hold counts equal to their records per kind. Otherwise the field is kept, and the disagreement is only reported.
2. **`stage import <scene.glb> --out <folder>`** reads the nodes STAGE-EXPORT-1 wrote, each with `extras.ddon = {file, id, kind, unit}`:
   - a moved, rotated or scaled node becomes the record's position, angle and scale. Rotation goes back through the same Euler convention the export used. The record's other fields come from the original file;
   - a node without `extras.ddon.id` under a layout file's group becomes a new record copied from the record its `extras.ddon.template` names, with the next free id;
   - a removed node drops its record;
   - each changed layout file is written, and the changed archive goes through `replace` (or `pack` of the archive's folder).
   - With no edit the output equals the input, byte for byte: for all 39 st0200 layout files and both archives.
3. **Edited meshes:** a scenery or object model whose mesh changed goes through `model import` with its sidecar. Collision is not rebuilt, so the command warns when a model moved and its collision did not (MOD-BYTES-1).
4. **Out of scope, reported as NotApplied:** a new scenery model, which needs a scheduler track writer; a new object kind, which needs an rOmParam record and an om archive; NPCs.

## Done

- Byte for byte with no edit.
- A move, an add and a remove each change only their records, checked against `export --to json` of the result.
- Blender headless re-imports the edited scene, and the moved object stands at its new place.
- `cargo xtask check` is green, and the handoff is written.
