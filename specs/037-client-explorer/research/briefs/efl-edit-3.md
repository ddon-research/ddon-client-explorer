Slots: none.

# Brief: plan-EFL-EDIT-3: rEffectList editable: keyframe blocks, cloth lines and the last kept places (037)

Role: implementer (IDA variant), plan-EFL-EDIT-3. Backlog B2711. Budget 2 h 30. At 2 h 15, commit what is green, write the receipt (`cut short: …`) and end.

Usage: the user, 2026-12-07: "Focus on 037 as it's relatively close to finishing"; "Continue until we run out of quota."

IDA: the PS4 02020005 database, read-only on a private copy, closed unsaved, for the keyframe evaluators, cParticleGeneratorLine's cloth readers and any reader of the small kept places

No model call.

**Lead:** +1, 294 -> 295 of 297: rEffectList, the last class of the explorer's own lane, becomes editable by field (P8 of LEAD-037-FINAL). P6 (EFL-EDIT-1) and P7 (EFL-EDIT-2) are your base: their receipts `specs/037-client-explorer/research/scripts/efl-edit-1/receipt.toml` and `.../efl-edit-2/receipt.toml`, and the model on explorer main (`Placement`, `Ref::on_particle`, `index.rs`, `effect_buffer.rs`, `effect_list::{params, particles}`). Rulings R11–R13 in `specs/037-client-explorer/research/lead-037-plan/rulings.md` hold. R13: fields no reader reads stay as read, never a made-up name.

## What to build

In the explorer, branch `efl-edit-3` from explorer main (it carries P6 and P7), worktree and target dir on C: (D: has been near full):

1. **The keyframe blocks:** 18,806 regions, 1,069,616 bytes, typed by the evaluators that read them. Their offsets in TEX_SCROLL, LINE_*, LEVEL_CORRECTION and the parameter structs count from the particle (P7 fixed this).
2. **LINE_TYPE_CLOTH:** 27 regions of 192 bytes, 5,184 in total, after EFL_PARTICLE_LINE (mpParticleParam + 0x60). ClothType selects one of four cloth structs; type each.
3. **The small kept places:**
   - after TexScrollBase, 126,192 bytes in 2,629 regions of 48 bytes (regular, so look hard for a reader: an array of TEX_SCROLL_BASE, or a struct the TexScroll reader walks);
   - after LineLength, 15,712 (129);
   - after bytes, 5,712 (119);
   - after LevelCorrection, 1,248 (36);
   - after TexScroll, 384 (12);
   - after LineOfs, 128 (2).
   
   Type each where a reader names it. Otherwise it stays bytes under R13, and the receipt names the readers you searched.
4. **The class counts as editable:** `fields --edits` must count rEffectList once every remaining byte is typed or ruled. Find how that count treats bytes kept under R13 (EDIT-MODEL-1 did the same for rModel's rcn buffers under R10) and make rEffectList pass it honestly.

## Done

- `fields --edits rEffectList` prints `classes editable 1 of 1`; `fields --edits` moves from 273 to 274 classes, which is the lead's 294 -> 295.
- All 34,362 files and archive entries round-trip byte for byte (`conformance effect`).
- The census row's kept bytes by place, before and after.
- The explorer's `cargo xtask check` passes. Commit, don't push; the receipt names the branch head.
