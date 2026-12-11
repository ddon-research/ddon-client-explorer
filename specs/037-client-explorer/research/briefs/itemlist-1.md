Slots: none.

# Brief: plan-ITEMLIST-1: rItemList (`.ipa`) read, written back, and asked for an item's model, parts and colour (037 B106, B62 P3)

Role: implementer, plan-ITEMLIST-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: `npc export` (B62) turns an NPC's equipment ids into models: item id → `mModelTagId`, `mModelParts`, `mColorNo`, category → the weapon resource table's row. On explorer main 1b85930 nothing reads rItemList: `dti_table.rs` names it (`0x157388d3`, `ipa`) and it has no line in `catalog.rs`, `tbl2/classes.rs` or `xfs/classes.rs` (measured: `research/reader-briefs-refresh/b/b_unread.out.txt`). NPC-SAMPLE-1 used ddon-extractor's JSON, which a built-in export must not need.

## Where you work

After EDIT-DATA-1 (B105), by reuse, in its worktree `D:/ddon-client-explorer-wt/montage-1` (EDIT-DATA-1 runs there now on branch `edit-data-1`), on a new branch from main: `git switch -c itemlist-1 main` from the worktree's root (stacked on `edit-data-1` if it has not merged, said in the handoff). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/montage-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/itemlist-1/`. The coordinator orders this package and ENEMY-MONTAGE-1 (B74), which EDIT-DATA-1's ruling also places in montage-1; the two share no file but the registry lines.

The explorer's `AGENTS.md` is binding (domain on bytes; layouts cited by function: `rItemList::load`, `rItemList::save`, `rItemList::rWeaponParam::load`; comments as the code is now; tests in `tests/` as rstest tables; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`). Gate: `cargo xtask check` (with `DDON_CLIENT_DIR` unset until CHECK-CLIENT-RELEASE-1, B119, lands), then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

How a class is added (main 1b85930): a `#[resource(class = "rItemList", ext = "ipa", magic = ..., ps4 = Ps4Route::..., season2 = V58)]` version enum over binrw records with `#[derive(FieldTable)]` (as `stage_adjoin.rs` writes it), one `ItemList(crate::item_list::ItemList);` line in `crates/ddon-client/src/catalog.rs`'s `resources!` table, a module line in `lib.rs`, a new conformance family `item` (`crates/ddon-cli/tests/conformance/item.rs` and its `families!` line in `main.rs`). **The unread ratchet:** once VERIFY-UNREAD-1 (B93, running) has merged its constant in `conformance/main.rs`, lower it by 1; if not, say so in the handoff.

## The rules the accessor serves (EQUIP-DISPLAY-EVIDENCE-1 §2, §3: `research/equip-display-evidence-1/report.md`)

- A one-off NPC (`mUnitType` 3) takes ModelParts = `rProtectorParam::mModelParts` and ColorNo = `rProtectorParam::mColorNo` (−1 and 0 when the item is absent; `uDDOActorModelPl::initEquip` 0x8d35c0).
- The equipment category → cpEquip slot table (0x1BF5938): HELM 3→2, ARMOR_BODY 4→3, WEAR_BODY 5→0, ARM 6→4, LEG 7→5, WEAR_LEG 8→1, ACCESSORY 9→6.
- The GUN rule reads `mWeapon[0]`'s `uWeapon::mWepCategory` against `nWeapon::GUN` (8): the accessor exposes the weapon's category as its record holds it; name the field that feeds `mWepCategory` and cite where it is copied, or report the link as unproven.

## Do

1. **Measure first:** `base/etc/itemlist.ipa` under the PC rom: 1 file, 1,257,310 bytes, magic `ipa\0`, version 58 (measured: `research/reader-briefs-refresh/b/b_headers.out.txt`); print the six pool counts the load reads.
2. **The reader** (`ddon_client::item_list`), binrw from `rItemList::load` (0x68ca10, a recorded body: `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/shared/rItemList.cpp:88-89`) and `save` (0x68ce50, `:183`); the sources' `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog/rItemList.cpp` (load 37, save 99; the pools' loads and saves: `rItemParam` 273/337, `rParam` 802/810, `rVsEnemyParam` 841/847, `rWeaponParam` 890/919, `rEquipParamS8` 968/988, `rProtectorParam` 1203/1228): magic, version 58 (another version kept as `Unknown` bytes), six counts, the pools in the load's order. The record layouts from `merge974/shared/rItemList.h` and the class page `D:/ddon-data-s2/docs/reference/resource-classes/game-data-other/rItemList.md`, cited by header. `rWeaponParam::load` and `rProtectorParam::load` take their `rEquipParamS8` entries with a use count (`pUseNum`): the write reproduces that sharing. `Ps4Route` as the load requires (`Same` if no member's width differs in DWARF).
3. **The accessor:** `ItemList::equipment(item_id) -> Option<Equipment { category, model_tag, model_parts, color_no, weapon_category }>` for armour and weapons, mapping the id the way `mpIndexTbl`/`mMaxId` do (cite the accessor functions), and `EquipSlot::of(category)` by the table above.
4. **Data checks reported as warnings** (`conformance:` lines with counts): every armour and weapon item with a model tag has a row with that `Mtag` in `wep_res_table/etc/wepResTable.wrt` (rWeaponResTable, read through tbl2); the weapons of category 8; and, once EDIT-DATA-1 has merged, the items each of the 585 `.ned` names that `equipment` does not find, by slot (before it merges, name this check as left).
5. **Conformance:** 1 of 1 byte for byte, and crossed PC → PS4 → PC.
6. **Tests** (`crates/ddon-client/tests/item_list.rs`): synthetic files in an rstest table: empty pools; one record in each pool; a shared `rEquipParamS8` run; an unknown version; a truncated pool refused by name; an id past `mMaxId` (`None`).

## Files

New `crates/ddon-client/src/item_list.rs` (and `item_list/` if it passes 800 lines), `crates/ddon-client/src/lib.rs` (the module line), `crates/ddon-client/src/catalog.rs` (the registry line), new `crates/ddon-client/tests/item_list.rs`, a new `crates/ddon-cli/tests/conformance/item.rs` and its `families!` line, the ratchet constant in `conformance/main.rs`.

## Never

- No edit to EDIT-DATA-1's `.ned`/`.edt` modules, `montage/*` or `crates/ddon-cli/src/model*`.
- No item model chosen by a name or a file-name rule; no Python; no guessed width.

## Done

- 1 of 1 byte for byte, and crossed.
- n0005's items (`n0005_00.ned`: 10104, 10107, 10119-10124 (measured: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/README.md`)) each give their tag, ModelParts and ColorNo; ab210000's ColorNo is 20 and its ModelParts 2 (the sample's values: a mismatch is reported, not adjusted).
- Step 4's counts; the ratchet lowered by 1.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
