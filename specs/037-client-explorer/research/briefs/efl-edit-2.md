Slots: none.

# Brief: plan-EFL-EDIT-2: rEffectList's particles typed (037)

Role: implementer (IDA variant), plan-EFL-EDIT-2. Backlog B2709. Budget 2 h 30. At 2 h 15, commit what is green, write the receipt (`cut short: …`) and end.

Usage: the user, 2026-12-07: "Focus on 037 as it's relatively close to finishing"; "Continue until we run out of quota."

IDA: the PS4 02020005 database, read-only on a private copy, closed unsaved, for each particle type's reader (`constructParam` and the PARTICLE_TYPE switch)

No model call.

**Lead:** this moves 0 by itself. It is the second of the three packages that take rEffectList, the last class, to editable (P7; P8 EFL-EDIT-3 brings the +1 to 297). P6 (EFL-EDIT-1) is your base: its receipt `specs/037-client-explorer/research/scripts/efl-edit-1/receipt.toml` and its model on explorer main (`Placement`, `index.rs`, `effect_buffer.rs`); rulings R11–R13 in `specs/037-client-explorer/research/lead-037-plan/rulings.md` hold (R13: fields no reader reads stay as read, never a made-up name).

## What to build

In the explorer, branch `efl-edit-2` from explorer main 54a1553 (it carries EFL-EDIT-1 and EDIT-MODEL-1), on its `Placement` model:
- **Particles:** each PARTICLE_TYPE a Kind with its DWARF struct (BILLBOARD 40,963,856 kept bytes, MODEL 11,216,160, POLYGON 6,143,872, POLYLINE 5,287,600, the other 18 kinds 1,474,512). Its refs replace the PARTICLE_COMMON stand-in in `index.rs`; its selected tails (LineType, FilterType, LensFlareNum) become regions after it.
- **The small places** where a reader names them: TEX_SCROLL (270,688), PAT_ANIM (1,920), SHADE_LIGHT (544), after LevelCorrection (1,248). The keyframe blocks (903,200) are P8's; leave them.
- The same rules as P6: offsets stay the integers the file holds; a place is typed only where every reference names the same struct and its bytes write back through it; the writer refuses a misplaced region.

## Done

- All 34,362 files and archive entries round-trip byte for byte (`conformance effect`).
- The census row's kept bytes by place, before and after; each place still kept as bytes named with its reason.
- The explorer's `cargo xtask check` passes (alone in its target dir; build on C:, since D: has been near full). Commit, don't push; the receipt names the branch head.
