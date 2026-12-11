Slots: none.

# Brief: plan-FRAMED-1: the framed tables (magic, version, record arrays) generated onto TABLE-1's emitter: the generator and the ten classes with many files (037 B94, B21; part 1 of 2)

Role: implementer, plan-FRAMED-1. Backlog B94. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: twenty-one unread classes share one load: `MtDataReader`, a u32 magic, a u32 version compared with the season 2 word, then fields and `nDDOIO::readMtArray` of records (`rQuestMarkerInfo::load`, `DD_ONLINE/prog/rQuestMarkerInfo.cpp` 62, is the pattern). The paused branch `e3g-classes` (3dc55a2, never merged) generated them before the redesign: its `xtask/src/tbl2/framed.rs` (170 lines), `interpret/framed.rs` (258), `tests_framed.rs` (316) and `crates/ddon-schema/src/framed.rs`, `framed/classes.rs`, `framed/tests.rs` are facts, not code to merge (`git -C D:/ddon-client-explorer diff 621bce9 3dc55a2 -- xtask/src/tbl2 crates/ddon-schema/src/framed*`; it names the pre-CRATES-1 crate `ddon-schema`). The 6-hour draft is split: this package ports the generator and reads the ten classes with many files (3,768 files); FRAMED-2 (below) the eleven single-file classes and their two odd shapes.

## Where you work, how a class is added, the ratchet, registry lines

As `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/common.md` states, with `<package>` = `framed-1`. Running beside you: STAGE-READERS-1 (branch `stage-readers-1`, rStageInfo, rOmParam, rStageList; its own modules, not the generator). TABLES-REST-1 waits for this package and FRAMED-2: all three change `xtask/src/tbl2/**`.

## Do

1. **Measure first:** the loose files per class (all present, equal to the census: `research/reader-briefs-refresh/a/scripts/loose_counts.out.txt`), `verify`'s count (0 each).
2. **The generator:** port the framed generator onto main's typed emitter (`xtask/src/tbl2/emit.rs`, the `interpret` modules): a magic, a version that is a variant (`#[brw(magic = ...)]` plus `Unknown`), the class's leading fields, then its typed record arrays; the output in a new `crates/ddon-client/src/framed.rs` and `framed/classes.rs`; one registry line each; `cargo xtask tbl2 --source D:/ddon-data-s2 --check` keeps it current. A class the framed generator refuses goes to a `framed::UNREAD` list with its reason, as `tbl2::UNREAD` does.
3. **The classes** (ext and loose files, magic and season 2 version as the paused branch read them, re-checked from each load; load line in the sources, checked 2026-12-02): rQuestMarkerInfo (`qmi` 1,086, QMI 1, `rQuestMarkerInfo.cpp` 62), rSoundAreaInfo (`sar` 596, 15, `rSoundAreaInfo.cpp` 129), rSituationMsgCtrl (`smc` 577, SMC 2, `rSituationMsgCtrl.cpp` 60), rWeatherEffectParam (`wep` 412, 3, `rWeatherEffectParam.cpp` 106), rAISensor (`sn2` 373, SNR2 1, `rAISensor.cpp` 62; load only), rWeatherStageInfo (`wsi` 299, WSI_ 7, `rWeatherInfo.cpp` 431), rFieldAreaMarkerInfo (`fmi` 191, FMI 1, `rFieldAreaMarkerInfo.cpp` 75), rTutorialDialogMessage (`tdm` 174, TDM 2, `rTutorialDialogMessage.cpp` 85), rPawnQuestTalk (`pqt` 58, PQT 1, `rPawnQuestTalk.cpp` 70), rDungeonMarker (`dmi` 2, DMI 1, `rDungeonMarker.cpp` 138). All under `DD_ONLINE/prog/`.
4. **Skipped by name:** rNpcEditData and rCharacterEdit (EDIT-DATA-1, hand-written) and rStageInfo (STAGE-READERS-1): the generator lists them as skipped with that reason, so two readers never claim one class.
5. **PS4:** each class's records checked in the DWARF layouts for a width that differs (a pointer or `size_t` member): `Same` when none, else the class goes to `framed::UNREAD` with the member named (no crossing in this package).
6. **Tests:** the generator's tests on source snippets (the paused `tests_framed.rs`'s shape, in main's `tests.rs` style) and rstest rows per shape over synthetic files: no array, an empty array, one record, many; an unknown version kept as `Unknown`; a wrong magic refused by name; a truncated record refused by name.

## Canary

`marker/st0960_marker/scr/st0960/etc/st0960_marker_ect.qmi`, `stage/st0960/st0960/sound/etc/st0960/st0960.sar`, `EM/EM100105/obj/em/em022000/params/em022000.sn2`, `title/scr/sky/w_st_def.wsi` (under `D:/DDON_02030004/nativePC/rom`), each exported to JSON with its record counts printed in the conformance family.

## Files

`xtask/src/tbl2/**` (the framed port: new `framed.rs`, `interpret/framed.rs`, `tests_framed.rs`), new `crates/ddon-client/src/framed.rs` and `framed/classes.rs` (generated), registry lines, new `crates/ddon-client/tests/framed.rs`, a new `framed` conformance family (`tests/conformance/framed.rs` and its `families!` line).

## Never

As `common.md`. Also: no hand-edited generated file.

## Done

- `verify`: each of the ten classes N of N (3,768 files); `cargo xtask tbl2 --source D:/ddon-data-s2 --check` clean; the ratchet lowered by 10.
- The rest as `common.md`'s Done.

---

# The second package (split): plan-FRAMED-2: the eleven single-file framed classes (037 B94, B21; part 2 of 2)

Role: implementer. Time box: 2 hours, after FRAMED-1 (the same generator; reuse its worktree if its agent is free). `<package>` = `framed-2`.

Do:
1. Through FRAMED-1's generator, one file each (game data under `game_common/` and the tutorial folders): rAreaInfo (`ari`, `game_common/scr/area_list.ari`, `rAreaInfo.cpp` 82), rAreaInfoJointArea (`arj`, `area_ja_list.arj`, 81), rAreaInfoStage (`ars`, `area_stage_list.ars`, 81), rCycleQuestInfo (`cqi`, `game_common/ui/00_param/cycle_quest/cycle_quest_info.cqi`, 77), rLandInfo (`lai`, `game_common/scr/land_list.lai`, 75), rTutorialList (`tlt`, `tutorial_guide/ui/00_param/tutorial_guide/tutorial_guide_list.tlt`, 84), rJobTutorialQuestList (`jtq`, `game_common/quest/jobTutorialQuestList.jtq`, 87), rTutorialQuestGroup (`tqg`, `game_common/quest/tutorialQuestGroup.tqg`, 88), rWaypoint (`wpt`, `stage/st0405/st0405/scr/st0405/etc/st0405_waypoint.wpt`, 91), rWaypoint2 (`wp2`, `stage/st0211/st0211/scr/st0211/etc/st0211_waypoint2.wp2`, `rWaypoint2.cpp` 61), rAIPawnAutoMotionTbl (`pam`, `game_common/pw/talk_m.pam`, `rAIPawnAutoWordTbl.cpp` 99).
2. **The two shapes the old generator stopped on:** rWaypoint's version (`WPT` 0x545057, version 2) then `readMtArray` of points and routes, a route's `mPointIdx` written whole as `sizeof(mPointIdx)` bytes (`rWaypoint::save`; `MtProperty` gives `s32` × 8): a fixed-count array, its count from the member's declared extent, never from a sample; the same check in rWaypoint2. rAIPawnAutoMotionTbl: two u32 its load does not compare, then `readMtArray`: a `#[resource]` with no season 2 version.
3. Tests: an rstest row per shape (the fixed-count array at 0 and at its extent; the two uncompared words at 0 and at u32::MAX), and the generator's snippet tests.

Done: each of the eleven 1 of 1; `tbl2 --check` clean; ratchet lowered by 11; the rest as `common.md`.
