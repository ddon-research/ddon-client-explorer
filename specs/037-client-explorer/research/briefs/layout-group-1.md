Slots: none.

# Brief: plan-LAYOUT-GROUP-1: rLayoutGroupParamList (`.gpl`, 2,054 files) read and written back, stage 200's groups on named files (037 B95, B21)

Role: implementer, plan-LAYOUT-GROUP-1. Backlog B95. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the unread class with the most files, and a stage class the scene export needs: a placement's group offset comes from `.gpl` (B81 STAGE-EXPORT-1, SCENE-EVIDENCE-1). The paused branch `e3g-classes` (3dc55a2, never merged) read it in `crates/ddon-schema/src/layout_group.rs` (551 lines) and `layout_group/tests.rs` (223): its facts and type names as a checklist, re-derived from the load, never its code (it names the pre-CRATES-1 crate).

## Where you work, how a class is added, the ratchet, registry lines

As `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/common.md` states, with `<package>` = `layout-group-1`. Overlap: STAGE-READERS-1 (merged) and NAV-READ-1 (merged, explorer main b0574ff) added to `crates/ddon-cli/tests/conformance/stage.rs`; your edit there is one line in its `versioned` list plus the stage-200 check, and whichever lands second rebases.

## Do

1. **Measure first:** 2,054 loose `.gpl` under the PC rom (equal to the census; `research/reader-briefs-refresh/a/scripts/loose_counts.out.txt`), 0 read.
2. **The reader** (`crates/ddon-client/src/layout_group.rs` and `layout_group/`), from `rLayoutGroupParamList::load` and `save` (`DD_ONLINE/prog/rLayoutGroupParam.cpp` 1232, checked 2026-12-02): magic `gpl\0` (0x6c7067), version 64 (a `Version32` variant plus `Unknown`), a u32 count and that many u32 words, then `groupNum` groups, each group's parameters from the load's reads and `rLayoutGroupParam.h` (DWARF: `output_2026-12-02_024_merge974/shared/rLayoutGroupParam.h`, beside `cPartsGroupList.h`). Each parameter kind typed; a part with no source stays bytes and is named.
3. **PS4:** the members' widths in the DWARF header: `Same` when no field changes width, else name the crossing (a `pc32/layout_group.rs`).
4. **Tests:** an rstest table over synthetic files: no group (`groupNum` 0, the load's early branch), one, many; each parameter kind; the u32 word list empty and non-empty; an unknown version; a wrong magic; a truncated group refused by name.

## Canary

Stage 200 (the White Dragon Temple, the scene export's canary): `stage/st0200/st0200/scr/st0200/etc/st0200_s.gpl`, `st0200_p.gpl` and `st0200_n.gpl` (present, checked 2026-12-02) read in the `stage` conformance family with their group counts printed and each group's parameters exported to JSON; `stage/st0960/st0960/scr/st0960/etc/st0960_t.gpl` as a second stage.

## Files

New `crates/ddon-client/src/layout_group.rs`, `layout_group/`, `crates/ddon-client/tests/layout_group.rs`; registry lines; `tests/conformance/stage.rs` (its `versioned` line and the stage-200 check).

## Never

As `common.md`.

## Done

- `verify`: rLayoutGroupParamList 2,054 of 2,054; stage 200's three `.gpl` read in conformance; the ratchet lowered by 1.
- The rest as `common.md`'s Done.
