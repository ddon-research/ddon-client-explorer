Slots: none.

# Brief: plan-ITEMLIST-1: rItemList (`.ipa`) read, written back, and asked for an item's model, parts and colour (037 B62 P3)

Role: implementer, plan-ITEMLIST-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: `npc export` (B62) turns an NPC's equipment ids into models: item id → `mModelTagId`, `mModelParts`, `mColorNo`, category → the weapon resource table's row. The explorer has no rItemList reader (`dti_table.rs` names the class, `0x157388d3`, `ipa`, and nothing reads it). NPC-SAMPLE-1 used ddon-extractor's JSON, which a built-in export must not need.

## Where you work

After EDIT-DATA-1, by reuse, in its worktree `D:/ddon-client-explorer-wt/npc-readers-1`, on a new branch from main (`git switch -c itemlist-1 main` from the worktree's root; stacked on `edit-data-1` if it has not merged, said in the handoff). Files disjoint from MODEL-IBM-1's. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/npc-readers-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/itemlist-1/`.

The explorer's `AGENTS.md` is binding (domain on bytes; layouts cited by function: `rItemList::load`, `rItemList::save`, `rWeaponParam::load`; comments as the code is now; tests in `tests/` as rstest tables; no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## The rules the accessor serves (EQUIP-DISPLAY-EVIDENCE-1 §2, §3)

- A one-off NPC (`mUnitType` 3) takes ModelParts = `rProtectorParam::mModelParts` and ColorNo = `rProtectorParam::mColorNo` (−1 and 0 when the item is absent; `uDDOActorModelPl::initEquip` 0x8d35c0).
- The equipment category → cpEquip slot table (0x1BF5938): HELM 3→2, ARMOR_BODY 4→3, WEAR_BODY 5→0, ARM 6→4, LEG 7→5, WEAR_LEG 8→1, ACCESSORY 9→6.
- The GUN rule reads `mWeapon[0]`'s `uWeapon::mWepCategory` against `nWeapon::GUN` (8): the accessor exposes the weapon's category as its record holds it; name the field that feeds `mWepCategory` and cite where it is copied, or report the link as unproven.

## Do

1. **Measure first:** read `base/etc/itemlist.ipa` (1 file, 1,257,310 bytes (measured: PREP4-NPC-EXPORT `counts.sh`), version 58 (measured: `research/npc-export-prep-1/report.md` §3)) and print the six pool counts the load reads.
2. **The reader** (`ddon_client::item_list`), binrw from `rItemList::load` (0x68ca10, a recorded body in the reconstruction) and `save` (0x68ce50): magic `ipa\0`, version 58 (another version kept as `Unknown` bytes), six counts, the pools `rItemParam`, `rParam`, `rVsEnemyParam`, `rWeaponParam`, `rProtectorParam` and `rEquipParamS8` in the load's order. The record layouts from the reconstruction's headers (`C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900`, `rg` by class name) and the client docs' rItemList page, cited by header. `rWeaponParam::load` takes its `rEquipParamS8` entries with a use count: the write reproduces that sharing. Set `Ps4Route` as the load requires (`Same` if no member's width differs).
3. **The accessor:** `ItemList::equipment(item_id) -> Option<Equipment { category, model_tag, model_parts, color_no, weapon_category }>` for armour and weapons, mapping the id the way `mpIndexTbl`/`mMaxId` do (cite the accessor functions, `rItemList::getItemListByArcTagNo` and kin), and `EquipSlot::of(category)` by the table above.
4. **Data checks reported as warnings** (`conformance:` lines with counts): every armour and weapon item with a model tag has a row with that `Mtag` in `wep_res_table/etc/wepResTable.wrt` (rWeaponResTable, already a tbl2 reader); the items each of the 585 `.ned` names that `equipment` does not find, by slot; the weapons of category 8.
5. **Conformance:** 1 of 1 byte for byte, and crossed PC → PS4 → PC.
6. **Tests:** synthetic files in an rstest table: empty pools; one record in each pool; a shared `rEquipParamS8` run; an unknown version; a truncated pool refused by name; an id past `mMaxId` (`None`).

## Files

New `crates/ddon-client/src/item_list.rs` (and `item_list/` if it passes 800 lines), `crates/ddon-client/src/lib.rs` (the module line), `crates/ddon-client/src/catalog.rs` (the registry line), new `crates/ddon-client/tests/item_list.rs`, a new `crates/ddon-cli/tests/conformance/item_list.rs` and its `families!` line.

## Done

- 1 of 1 byte for byte, and crossed.
- n0005's items (`n0005_00.ned`: 10104, 10107, 10119-10124 (measured: `target/explorer-samples/npc-n0005/README.md`)) each give their tag, ModelParts and ColorNo; ab210000's ColorNo is 20 and its ModelParts 2 (the sample's values: a mismatch is reported, not adjusted).
- Step 4's counts.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
