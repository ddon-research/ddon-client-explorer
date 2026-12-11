Slots: none.

# Brief: plan-STAGE-1: rZone, rLayout and rStageAdjoinList in binrw with the derive, versions as variants; the old rTbl2 interpreter goes (037 B29, B27)

Role: implementer, plan-STAGE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/stage-1 -b stage-1 main` (take the current main). Work only there, with absolute paths; never push. **Disk:** D is nearly full (the user, 2026-12-01): build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-1` in every cargo and xtask call, never a target/ on D; scratch and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-1/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

**Order:** steps 1 and 2 need nothing from XFS-1 and may start at once; step 3 (rZone) starts once XFS-1 has merged into main (merge main into your branch first), since rZone embeds XFS-1's graph. If XFS-1 has not merged by the time steps 1 and 2 are done, commit, and end with a handoff that says so.

How the earlier categories did it: `crates/ddon-schema/src/effect_provider.rs` (records over `tbl2::types`), `motion_list.rs` (a version enum after a magic), `gui_message.rs` (`parse_with` over a table, counts the writer computes), and `crates/ddon-schema/tests/effect.rs` for the tests' shape.

Shared files (`catalog.rs`, `lib.rs`, `core/*`, `ddon-client-derive`, `tbl2.rs`, `tests/conformance.rs`, the allowlists): keep your changes there small and additive; whichever branch merges second merges main first.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (STAGE-1: zone, stage_layout), and VERSIONS-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`).

1. **rLayout (`.lot`)** as a binrw declaration with `#[resource]` and `#[derive(FieldTable)]`: `lot\0` and u32 0x75 (117) in all 13,648 files (`cmp eax, 75h` at 0x693ed0), `#[brw(magic = 117u32)]` plus `Unknown { version, bytes }`; `Ps4Route::Same`. Each of the 27 `cSetInfo` classes becomes a typed record over `tbl2::types`, built from its segments (`COORD`, `OM`, `ENEMY`, `NPC`, … as nested records with `#[field(record)]`, in each class's `load` order: its own members then its base's, `cSetInfoGeneralPoint` base first); `SetInfo` is `mID` then an enum keyed by the kind (`s32`, a variant magic per class index). A kind past the table's 27 has no layout and stays refused, named (`UNKNOWN_KIND`). Then the old interpreter goes: `tbl2::{Field, Kind, Value, read_record, write_record}` and `tbl2/value.rs` (rLayout is its last user).
2. **rStageAdjoinList (`.sal`), a new class:** `SAL\0`, then the version: `V4` (u32 4, 289 files, the season 2 load at 0x6f1550, `cmp eax, 4` at 0x6f15aa) and `V3` (u32 3, 8 files, `Other(3)`), plus `Unknown`. The layouts are VERSIONS-1's "rStageAdjoinList, in full" table: V4 is `u16 stage`, a `u32` count of adjoins each `u32 n, n × u16 indices, u16 dest, u16 next, u8 priority`, then a `u32` count of positions (`3 × f32, u32 quest, u32 flag`); V3 is `s32 stage`, a `u32` count of adjoins each `s32 dest, s32 next, u32 n, n × 20-byte positions, u32, u32, u8 priority`. V3's layout comes from build 02000004's load (0x6A7C80), a lead: cite it as such in the module's text. Keep V3's two adjoin words as fields, whatever their value. Both read through an `MtDataReader` stream with no pointer, so `Ps4Route::Same`. Register it in `catalog.rs` (extension `sal`).
3. **rZone (`.zon`)** the same way: `zon\0` and u32 2,016,020,100 in all 3,141 files (`cmp eax, 782A0684h` at 0x1220099), `#[brw(magic = 2016020100u32)]` plus `Unknown`; the PS4 route stays `Refused` (B22). The contents pool and each layout element's extension are XFS-1's V15 graph read through binrw `args`, and `Xfs::read_from`/`write_to` go once rZone no longer calls them. The memory header stays computed from the parts and checked on read.
4. **Derived fields (MOD-WRITE-RESEARCH-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`):** rLayout's record count and rStageAdjoinList's counts are computed; rZone's memory header stays computed. Keep copied, as plain fields whose comment says the file's value is kept: rZone's `mContentsListNum` and rLayout's `mSetInfoNeedNums[22]` (30 files hold a record kind with 0 in its slot, so they are not plain counts); MOD-REFS-1 owns them.
5. **Conformance:** every `.lot` (13,648), `.zon` (3,141) and `.sal` (297: 289 season 2, 8 `other`) file reads and writes back, counts identical or higher (`.sal` new); add `rLayout`, `rZone` and `rStageAdjoinList` to `VERSIONED`; `.lot` and `.sal` cross PC to PS4 to PC as the same bytes.
6. `stage_layout/tests.rs` and `zone/tests.rs` move to `tests/stage_layout.rs` and `tests/zone.rs` against the public API; `stage_layout.rs` and `zone.rs` leave the `no-test-module-in-src` allowlist; rZone's and rLayout's use of `crate::stream` goes. The documents of the classes change shape (the version variant, typed set-info records): declare it.

## Files

`crates/ddon-schema/src/stage_layout.rs`, `crates/ddon-schema/src/stage_layout/*`, `crates/ddon-schema/src/zone.rs`, `crates/ddon-schema/src/zone/*`, new `crates/ddon-schema/src/stage_adjoin.rs`, `crates/ddon-schema/src/tbl2.rs` and `crates/ddon-schema/src/tbl2/value.rs` (the interpreter's removal only), `crates/ddon-schema/src/xfs.rs` (`read_from`/`write_to`'s removal only, after XFS-1), `crates/ddon-schema/src/lib.rs` (the module list), `crates/ddon-schema/src/catalog.rs` (three lines), new `crates/ddon-schema/tests/{stage_layout,zone,stage_adjoin}.rs`, `crates/ddon-schema/tests/catalog.rs` (`PS4_REFUSED`), `crates/ddon-cli/tests/conformance.rs` (`VERSIONED`), `.ast-grep/allow/no-test-module-in-src.txt`.

## Gates

`cargo xtask check`; conformance before and after (release); `docs-check --docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` before and after, no new disagreement for rLayout or rZone, and rStageAdjoinList's rows against its page.

## Done

Conformance before and after (files read, round-tripped, crossed, by version status; `.sal`'s 289 and 8), docs-check's counts before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
