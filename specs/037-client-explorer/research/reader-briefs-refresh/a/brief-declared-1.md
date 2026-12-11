Slots: none.

# Brief: plan-DECLARED-1: the classes whose files declare their load's memory size: rkThinkData and rPlantTree (2 classes, 415 files) (037 B97, B21; part 1 of 2)

Role: implementer, plan-DECLARED-1. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: these loads read field by field, but the file declares the memory the load builds, for 32-bit elements on the PC; the PS4 load allocates what its file declares. The reconstructor harness measured the rule on 421 of 421 PC files (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/declared.rs`, 269 lines, facts to copy; its fixtures `npcthink.pen`, `st0100_ja004.plt`, `NPCEmoMyRoom.nem`, `PartnerPawnTalk.ppt`, `abilityinfo.abl` show the shapes). The 5-hour draft is split: this package builds the declared-size rule and its crossing on the two classes with many files; DECLARED-2 (below) the six single-file classes.

## Where you work, how a class is added, the ratchet, registry lines

As `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/common.md` states, with `<package>` = `declared-1`.

## Do

1. **Measure first:** `pen` 381 and `plt` 34 loose files (equal to the census), 0 read.
2. **rkThinkData** (`pen`, version 20, `rkThinkData::load`/`save`, `DD_ONLINE/prog/rkThinkData.cpp` 121 and 150-; the load reads `mArrayListNum` at line 129 and loops over it): the declared block is align16(0xa8 × n) on the PS4 and 0xa0 × n on the PC (harness). The declared size is a field the writer computes from the records (`derived`), checked on read; a disagreement is refused by name.
3. **rPlantTree** (`plt`, version 2, `DD_ONLINE/prog/rPlantTree.cpp` 39 and its save): 32 trees and 64 points PS4, 16 and 64 PC (harness), the same derived-and-checked rule.
4. **PS4:** a `pc32/declared.rs` crossing that rewrites the declared size by the PS4 save's rule, every other byte the same.
5. **Tests:** rstest tables: zero infos, one, many; a declared size that disagrees with the records (refused by name); an info with no items; each of the two classes at the PS4 and PC sizes.

## Canary

`EM/EM100105/obj/em/emParams/thinkVer2_022000.pen` and `stage/st0952/st0952/scr/st0952/etc/st0952.plt` (under `D:/DDON_02030004/nativePC/rom`, present 2026-12-02), crossed PC → PS4 → PC in conformance.

## Files

New `crates/ddon-client/src/think.rs`, `plant_tree.rs`, new `crates/ddon-client/src/pc32/declared.rs`, `pc32.rs` (module line), new tests; registry lines; conformance family lines.

## Never

As `common.md`.

## Done

- `verify`: rkThinkData 381 of 381 and rPlantTree 34 of 34 on the PC, crossed to the PS4 and back; the ratchet lowered by 2.
- The rest as `common.md`'s Done.

---

# The second package (split): plan-DECLARED-2: the six single-file declared classes (037 B97, B21; part 2 of 2)

Role: implementer. Time box: 2.5 hours, after DECLARED-1 (its `pc32/declared.rs` rule). `<package>` = `declared-2`.

Do: through DECLARED-1's rule, each from its load and save (`DD_ONLINE/prog/`, lines checked 2026-12-02): rEmoteGroup (`peg`, `MyRoom/etc/npc/EmoteGroup.peg`, `rEmoteGroup.cpp` 35), rNPCEmoMyRoom (`nem`, `MyRoom/etc/npc/NPCEmoMyRoom.nem`, 35), rNPCMotMyRoom (`nmm`, `MyRoom/etc/npc/NPCMotMyRoom.nmm`, 35), rNPCMotionSet (`nms`, `game_common/etc/npc/NPCMotSet.nms`, 49), rPartnerPawnTalk (`ppt`, `MyRoom/etc/npc/PartnerPawnTalk.ppt`, 36), rAbilityList (`abl`, `base/obj/pl/pl000000/param/etc/abilityinfo.abl`, `rAbilityList.cpp` 391; its abilities', parameters' and data's sizes, unaligned). The counted loops' declared sizes derived and checked as in DECLARED-1. Files: `npc_motion.rs` for the four NPC and emote classes, `ability_list.rs`, `partner_talk.rs`. Tests: per class zero, one, many and a disagreeing size.

Done: each 1 of 1, crossed PC → PS4 → PC; the ratchet lowered by 6; the rest as `common.md`.
