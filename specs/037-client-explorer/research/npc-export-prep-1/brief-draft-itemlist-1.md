Slots: none.

# Brief: plan-ITEMLIST-1: rItemList (`.ipa`) read, written back and asked for an item's model (037 B62)

Role: implementer, plan-ITEMLIST-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: `npc export` (B62) turns an NPC's equipment ids into models: item id → `mModelTagId`, `mColorNo`, `mModelParts`, sex → the weapon resource table's row. The explorer has no rItemList reader. NPC-SAMPLE-1 used ddon-extractor's JSON, which a built-in export must not need.

## Where you work

**After CRATES-1 has merged**, in a new explorer worktree the coordinator names (the readers lane), on a branch `itemlist-1` from main. Use CRATES-1's target rule. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/itemlist-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). A layout cites its source by function (`rItemList::load`, `rItemList::save`, `rWeaponParam::load`). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. Tests drive public entries, with synthetic files. Never push; never write into the client folders.

## Do

1. **Measure first:** read `base/etc/itemlist.ipa` (1 file, 1,257,310 bytes, version 58) and print the six counts the load reads.
2. **The reader** (`ddon_client::item_list`), in binrw from `rItemList::load` (0x68ca10, a recorded body in the reconstruction; `save` 0x68ce50), with field tables:
   - magic `ipa\0` and version 58 (any other version is kept as `Unknown` bytes);
   - six counts;
   - the pools `rItemParam`, `rParam`, `rVsEnemyParam`, `rWeaponParam`, `rProtectorParam` and `rEquipParamS8`, in the load's order.

   Find the record layouts in the reconstruction's headers (`output_2026-12-01_024_merge900`; search by name) and the client docs' rItemList page. `rWeaponParam::load` takes its `rEquipParamS8` entries with a use count, so the write must reproduce that sharing.
3. **The accessor:** `ItemList::equipment(item_id) -> Option<Equipment { model_tag, color_no, model_parts, sex, category }>` for weapons and armour, the way `mpIndexTbl`/`mMaxId` map an id to its record. Cite the accessor functions (`rItemList::getItemListByArcTagNo` and kin).
4. **Conformance:** 1 of 1 read and written back byte for byte, crossed PC to PS4 to PC, season 2. For every weapon and armour item with a model tag, the weapon resource table has a row with that `Mtag`; count the items without one by class.
5. **Tests:** synthetic files in an rstest table, one row each for:
   - empty pools;
   - one record in each pool;
   - a shared `rEquipParamS8` run;
   - an unknown version;
   - a truncated pool, refused by name.

## Files

New `crates/ddon-client/src/item_list.rs` (and `item_list/`), `crates/ddon-client/src/lib.rs` (the module line), the class registry line, new `crates/ddon-client/tests/item_list.rs`, a new `crates/ddon-cli/tests/conformance/item_list.rs`.

## Done

- 1 of 1 byte for byte, and crossed.
- The accessor's count of armour and weapon items whose tag has a table row.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
