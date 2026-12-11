Slots: none.

# Brief: plan-EDIT-DATA-1: rNpcEditData (`.ned`) and rCharacterEdit (`.edt`) read and written back, with the scar, body and unit accessors NPC export needs (037 B62 P4)

Role: implementer, plan-EDIT-DATA-1. Time box: 2 hours. At 1.75 hours, commit and end with a handoff. ITEMLIST-1 follows you in this worktree.

IDA: none.

Usage: `npc export` (B62) starts from an NPC's `.ned` (what it wears) and `.edt` (its look). NPC-SAMPLE-1 decoded both with inline Python; the explorer reads them itself.

**Coordination first:** B21's E3G-REDO draft (`research/explorer-next-2/brief-draft-e3g-redo.md`, cut again now by PREP4-READERS, B90) lists rCharacterEdit (610 files, EDT 23) and rNpcEditData (585, NED 3) in its batch. The coordinator gives both classes to this package and removes them from that cut before either starts.

## Where you work

A new explorer worktree beside MODEL-IBM-1 (disjoint files): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/npc-readers-1 -b edit-data-1 main` (main f121e24, CRATES-1). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/npc-readers-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/edit-data-1/`.

The explorer's `AGENTS.md` is binding (domain on bytes; a layout cites its source by function: `rNpcEditData::load`, `cEditParam::load`; comments as the code is now, no provenance; tests in `tests/` as rstest tables; no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## Do

1. **Measure first** (conformance print): the 585 `.ned` and 610 `.edt` loose files (measured: `research/scripts/prep4-npc-export/counts.sh`, 2026-12-02), their versions and sizes, and the histograms of `.edt`'s `mBodyType`, `mUnitType` and `mFlag`'s low four bits. Expected: all 610 `.edt` are 983 bytes (measured: `research/npc-export-prep-1/report.md` §0 fact 1); n0005 has mVersion 0, mUnitType 3, mFlag 0, mBodyType 0 and n1013 mUnitType 3, mFlag 0, mBodyType 1 (measured: PREP4-NPC-EXPORT, `od` on the two files' first 24 bytes).
2. **rNpcEditData** (`ddon_client::npc_edit`), binrw from `rNpcEditData::load` (0x6aa5a0) and `save` (0x6aa680): magic `NED\0`, version 3 (another version kept as `Unknown` bytes), a `u32` count and that many `u32` equipment item ids, then `mItem`. The slots by their names in `rNpcEditData.h` (the reconstruction's bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900`, `rg rNpcEditData`), as an accessor `equipment(slot) -> Option<u32>`. `uDDOActorModelPl::initEquip` (0x8d35c0) reads the array as `mEquipDummy[cat]` by equipment category: name the member as the header does and cite that read.
3. **rCharacterEdit** (`ddon_client::character_edit`), binrw from `rCharacterEdit::load` (0x651fc0) and `cEditParam::load` (0x94f20; rendered and checked by the body oracle at `output_2026-12-01_024_merge900/shared/cEditParam.cpp:421`): magic `EDT\0`, version 23; `mVersion`, `mUnitType`, `mFlag` (`u32`), `mBodyType` (`u8`); 20 `s32` from `mHair` to `mColorMakeup` in the load's order; 63 `cEditValue` (f32 value, min, max; s16 `mDiv`) named by member. 983 bytes. Check `cEditParam::save`'s order against the load and cite both. Accessors: `scars() -> Scars { arisen_set, pawn_set, arisen_disp, pawn_disp }` from `mFlag` bits 1, 2, 4, 8 (`cEditParam`'s `FLAG_*_SCAR_SET`/`_DISP`, used by `rPlPartsInfo::setScar` 0x6cc3e0); `unit_type()` as an enum from DWARF's `UNIT_TYPE_*` (3 = `UNIT_TYPE_ONEOFF_NPC`) with an `Other(u32)` arm; `body_type()`.
4. **Data checks reported as warnings** (`conformance:` lines with counts): the NPC `.edt` files whose `mUnitType` is not 3 (the one-off NPC route is the one the ELF read proves; a field NPC's armour route is unproven, EQUIP-DISPLAY-EVIDENCE-1 "What stays unproven"); the files with `mBeard` set and `mBodyType` not 0 (the beard loads only for body type 0, rule 9).
5. **Conformance:** 585 of 585 and 610 of 610 read and written back byte for byte, and crossed PC → PS4 → PC as the family does.
6. **Tests:** rstest tables, one row each for: a full file; a wrong magic; an unknown version (kept as `Unknown`); a `.ned` count of 0 and of 16; a truncated file, refused by name; each scar bit.

## Files

New `crates/ddon-client/src/{npc_edit,character_edit}.rs`, `crates/ddon-client/src/lib.rs` (module lines), `crates/ddon-client/src/catalog.rs` (registry lines), new `crates/ddon-client/tests/{npc_edit,character_edit}.rs`, a new `crates/ddon-cli/tests/conformance/edit.rs` and its `families!` line.

## Done

- 585 and 610 byte for byte, and crossed.
- Step 1's histograms; step 4's warnings with counts.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
