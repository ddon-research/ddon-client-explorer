# LEAD-037-FINAL: the last four classes, cut into packages (B2563)

The planner's hand-back (2026-12-07), written here by the coordinator: the role's write was refused.

## How it was measured

- **Read-only:** explorer main 267c4cb, the 2.3 client's loose files, and the DWARF headers in `D:/ddon-data-s2/recompilation/src`.
- **IDA:** a private copy of the PS4 database, never saved.
- **The census scripts:** `gui_census*.py`, `e2d_census.py`, `efl_census.py` and `mfx_census.py`, in the coordinator's scratchpad.
- **The lead:** 292 of 297 with EDIT-SPKG-1 (merged as explorer 267c4cb), and 293 once EDIT-MODEL-1 lands.

## The opaque fields left

| Class | Opaque fields | Route |
|---|---|---|
| rGUI | `values8`, `values32`, `values128`, `strings`, `font_filters`, `extend_data`, `vertices` | **One package to +1.** The pools are derived (R9, measured as 477 of 477 rebuilt from their references). `strings` follows D1. The font filters are typed from `rGUI::createFontFilter` 0x12154c0 (GradationOverlay, Border, Shadow). `extend_data` is typed per owner (TextureSet 0x1089e60, ChildAnimationRoot 0x1085340, Hermite curves). The vertices are `nGUI::VERTEX`, 24 bytes each. |
| rEffect2D | `params` | **One package to +1,** not EFFECT-RECORDS-2's estimate of ~5. Over the 92 files, the records are grouped by kind in entry order, none is shared, and the offsets derive from the order. Nine kind and type pairs map to DWARF structs. One IDA read is left: `cParticle2D`'s keyframe callers. |
| rEffectList | `params` | **A reach census first, then about three packages.** 14,717 of the 17,181 files share records, and 10,187 follow neither the reference order nor the kind order, so the offsets stay typed integers checked against record positions. Unreached bytes after the index are found in every file. There are 35 kind and type pairs. |
| rShader2 | `wmask`, the kept bytes (1,063,708), `string_pool` (93,005) | **Two packages.** `rShader2::load` (PS4 0x11dff10) maps functions, structs and techniques; textures, samplers and rasterizers are flat. `wmask` needs a value type (R4). |

## Packages

| Package | Classes | +count | Machine | Budget |
|---|---|---|---|---|
| P1 GUI-EDIT-1 | rGUI | +1 (with D1) | NanoPi or MorphoServer | 2 h 30 |
| P2 E2D-EDIT-1 | rEffect2D (adds `effect_buffer.rs`) | +1 | IDA place | 2 h 30 |
| P3 EFL-REACH-1 | rEffectList: the measurement | 0 | after P2 | 1 h 30 |
| P4 SHADER2-EDIT-1 | rShader2: layout, reach, flat kinds, `wmask`, pool | 0 | any | 2 h 30 |
| P5 SHADER2-EDIT-2 | rShader2: FUNCTION, then relaying everything out | +1 | after P4 | 2 h 30, likely two |
| P6–P8 EFL-EDIT-1..3 | rEffectList | +1 at P8 | after P3, re-cut | 2 h 30 each |

**The order:**
1. Rule D1, then run P1 and P2 together, reaching 295.
2. Then P4 and P3.
3. Then P5, reaching 296.
4. Then P6–P8, reaching 297.

**Coupling:**
- P2 and P6–P8 share `effect_buffer.rs`, so they run as one lane.
- P5 follows P4.
- Any two of them landing on the same day conflict in the public-API snapshot.

## Decisions

- **D1:** may a string pool be typed as a list of NUL-terminated texts in pool order, with each record's offset a typed integer checked against a text's start? Deriving the pool instead needs the writer's order, and 0 of 477 files rebuild in first-reference order.
- **D2:** replace rEffect2D's estimate of about 5 packages with 1.
- **D3:** fields no reader reads stay as read, with a census in the doc.

The coordinator's rulings are R11–R13 in `../lead-037-plan/rulings.md`.
