Slots: none.

# Brief: plan-TABLES-REST-1: rTable (`TBL`) classes and the nested rAcquirement tables in the rTbl2 generator (7 classes, 174 files) (037 B98, B21; part 1 of 2)

Role: implementer, plan-TABLES-REST-1. Backlog B98. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the rTbl2 generator reads 153 classes (`tests/conformance/tbl2.rs`: `least: Some(("rTbl2", 153))`); these are its neighbours. rTable's `loadData` (`rEmEffectTable::loadData`, `DD_ONLINE/prog/rEmEffectTable.cpp` 66) reads `rTable::mMagic`, a u16 version, a u16, a u32 count, then each record's `loadData(in, pObj)`: the rTbl2 records' shape under another header. The 4-hour draft is split: this package takes rTable and the nested names; TABLES-REST-2 (below) the reads the generator does not recognise.

## Order

After FRAMED-1 and FRAMED-2 (B94): all three change `xtask/src/tbl2/**`. rOmParam is STAGE-READERS-1's (running, branch `stage-readers-1`, a hand module): not here.

## Where you work, how a class is added, the ratchet, registry lines

As `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/common.md` states, with `<package>` = `tables-rest-1`.

## Do

1. **Measure first:** the loose files per class (equal to the census: `research/reader-briefs-refresh/a/scripts/loose_counts.out.txt`), 0 read.
2. **rTable in the generator:** rEmEffectTable (`eef` 141, version 258; `rEmEffectTable::load` 61), rShopGoods (`spg_tbl` 7, 259; `rShopGoods.cpp` 127), rActorLight (`ali` 2, 1; `rActorLight::load` in `sLightExt.cpp` 89, its record's `loadData` inline in `sLightExt.h`).
3. **Nested names:** rAcquirement::rCustomSkillData (`csd` 10), rNormalSkillData (`nsd` 10), rAbilityAddData (`aad` 3), rAbilityData (`abd` 1): rTbl2 classes whose `loadData` is `rAcquirement::rX::loadData` (`DD_ONLINE/prog/rAcquirement.cpp` 98 rAbilityAddData, 125 rAbilityData, 156 rCustomSkillData, 184 rNormalSkillData; checked 2026-12-02); the generator's source lookup takes the nested name. (The census lists them as "no load body": the class has none, the nested `loadData` is the body.)
4. **Tests:** the generator's tests on each new source shape (rTable's header, a nested `loadData`); an rstest row per class shape over synthetic files (no record, one, many; an unknown version).

## Canary

`EM/EM010105/obj/em/em010105/params/em010105.eef`, `sg300000/etc/goods_material.spg_tbl`, `character_edit_select/param/actorlight.ali`, `skill/custom_skill_data_10/ui/00_param/skill_ability/costom_skill_data_10.csd`, `ui/gui_cmn/ui/00_param/skill_ability/ability_data.abd` (under `D:/DDON_02030004/nativePC/rom`, present 2026-12-02).

## Files

`xtask/src/tbl2/**`, `crates/ddon-client/src/tbl2/classes.rs` (regenerated), registry lines, the `tbl2` conformance family's `least` count (153 → 160).

## Never

As `common.md`. Also: no hand edit of `tbl2/classes.rs`.

## Done

- `verify`: each of the seven N of N (174 files); `cargo xtask tbl2 --source D:/ddon-data-s2 --check` clean; `least` 160; the ratchet lowered by 7.
- The rest as `common.md`'s Done.

---

# The second package (split): plan-TABLES-REST-2: the reads the generator does not recognise, and the small own modules (037 B98, B21; part 2 of 2)

Role: implementer. Time box: 2.5 hours, after TABLES-REST-1. `<package>` = `tables-rest-2`.

Do:
1. `nDDOIO::readMtArrayEx` in the generator: rPriorityThink (`ptk` 1, `pawn/pw/priothk.ptk`, version 47; the read at `DD_ONLINE/prog/rPriorityThink.cpp` 3452) and rWeatherInfoTbl (`wta` 1, `weather/scr/sky/weathertbl.wta`, version 16; the reads at `DD_ONLINE/prog/rWeatherScript.cpp` 330-332, not `rWeatherInfo.cpp`): both leave `tbl2::UNREAD` (whose reasons on main name exactly these reads).
2. rPawnAIAction (`paa` 1, `pawn/pw/pwact_tbl.paa`, version 68): no `cPawnAIActInter::load` body in the sources (main's `UNREAD` reason); its records stay bytes, named, in a class that round-trips, until a source exists.
3. rMagicCommandList (`mgcc` 1, `job06/obj/pl/pl000000/param/chantcommand/chantcommand.mgcc`: a u32 count and `importBinary` records, no version; `rMagicCommand.cpp` 256) and rFreeF32Tbl (`f2p` 2, `game_common/pw/pw_info.f2p`, version 2; `rFreeF32Tbl.cpp` 101): small own modules if the generator cannot take them.
4. rLinkageEnemy (`lae` 3, `EM/EM080500/obj/em/em080500/le/em080500.lae`): no load in the sources; it stays unread, listed with that reason (B98), until its load is located (B21's rLinkageEnemy item).
5. Tests: the generator's snippet test for `readMtArrayEx`; per class zero, one, many; `paa`'s kept bytes round-trip.

Done: `ptk`, `wta`, `paa`, `mgcc` 1 of 1, `f2p` 2 of 2 (6 files); `tbl2 --check` clean; the ratchet lowered by 5 (rLinkageEnemy left, named); the rest as `common.md`.
