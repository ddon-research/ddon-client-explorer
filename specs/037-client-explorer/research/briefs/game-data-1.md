Slots: none.

# Brief: plan-GAME-DATA-1: rCharParamEnemy, rStaminaDecTbl, rGUIIconInfo and rNpcLedgerList (4 classes, 333 files) (037 B102, B21)

Role: implementer, plan-GAME-DATA-1. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left). If rCharParamEnemy alone takes past 2.5 hours, stop there and hand rGUIIconInfo and rNpcLedgerList to GAME-DATA-2 (below).

IDA: none.

Usage: game data read field by field with nested records; rCharParamEnemy (318 files) is the enemies' parameters, which the enemy export (B74's line) reads beside the montages.

## Where you work, how a class is added, the ratchet, registry lines

As `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/common.md` states, with `<package>` = `game-data-1`. No other reader package names these classes.

## Do

1. **Measure first:** the loose files per class (checked 2026-12-02, equal to the census): `cpe` 318, `sdt` 11, `gii` 3, `nll` 1; 0 read.
2. **rCharParamEnemy** (`cpe`, version 10, `rCharParamEnemy::load`, `DD_ONLINE/prog/rCharParamEnemy.cpp` 40, and its save): the nested records typed (the old generator stopped on `mpCharParamEnemy->mAttackBasePhys`, a member of a nested record), from the load and `rCharParamEnemy.h` (DWARF `output_2026-12-02_024_merge974/shared/`).
3. **rStaminaDecTbl** (`sdt`, version 5, `DD_ONLINE/prog/rStaminaDecTbl.cpp` 152; `pData->importBinary(reader)`).
4. **rGUIIconInfo** (`gii`, `XFramework/rGUIIconInfo.cpp` 44; u32 at offset 4 is 0x10000; a code buffer of `codeBufSize` bytes kept as bytes, named).
5. **rNpcLedgerList** (`nll`, version 6, `DD_ONLINE/prog/rNpcLedgerList.cpp` 84).
6. **PS4:** each class's records checked in the DWARF layouts: `Same` when no width differs, else name the crossing.
7. **Tests:** rstest tables per class over synthetic files: zero records, one, many; an unknown version; a truncated record refused by name; `gii`'s code buffer at 0 bytes and non-empty.

## Canary

`EM/EM010207/obj/em/em010207/params/em010207.cpe`, `job05/obj/pl/pl000000/param/stamina/job05.sdt`, `launcher/ui/l_gui_cmn/ui/00_font/ddobtn.gii`, `npc/npc_common/etc/npc/npc.nll` (under `D:/DDON_02030004/nativePC/rom`, present 2026-12-02); `em010207.cpe` exported to JSON with its nested records named.

## Files

New `crates/ddon-client/src/{char_param_enemy,stamina_dec,gui_icon_info,npc_ledger}.rs`, new tests, registry lines, a conformance family line.

## Never

As `common.md`.

## Done

- `verify`: each class N of N (333 files); the ratchet lowered by 4 (or by what landed, the rest named for GAME-DATA-2).
- The rest as `common.md`'s Done.

---

# The second package (only if the split is taken): plan-GAME-DATA-2

Time box: 1.5 hours, after GAME-DATA-1: what it handed on (rGUIIconInfo, rNpcLedgerList), with its steps 4, 5 and their test rows unchanged.
