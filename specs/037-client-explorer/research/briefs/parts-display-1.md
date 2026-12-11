Slots: none.

# Brief: plan-PARTS-DISPLAY-1: which parts of a body and its equipment the game draws: montage parts, hide words, part lists, scars, GUN, underwear (037 B62 P5)

Role: implementer, plan-PARTS-DISPLAY-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none. The evidence step is done: EQUIP-DISPLAY-EVIDENCE-1 read the ELF (`specs/037-client-explorer/research/equip-display-evidence-1/report.md`, "Corrected rules for the resolver" 1-10, each rule with its function and instruction addresses). Those rules replace NPC-SAMPLE-2's where they differ.

Usage: the user, 2026-12-02, on the hand-made NPC n0005 (Leo) sample: an NPC export draws what the game draws and holds only the NPC's own data. The sample's part choice came from inline Python (`research/scripts/npc-sample-2/`); the explorer computes it itself, in Rust, from the files.

## Where you work

A new explorer worktree beside MODEL-IBM-1 (its files are disjoint from this package's): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/montage-1 -b parts-display-1 main` (main f121e24, CRATES-1). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/montage-1`. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/parts-display-1/`. MONTAGE-COLOR-1 follows you in this worktree.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; a layout cites its source by header or function (`rDDOModelMontage.h`, `rDDOModelMontage::applyCoreParts`, `rPlPartsInfo::setParts`, `cpEquip::applyPrimeFieldParts`); comments state what the code is now, with no reference to the reconstructor, a task id, a count of files or how a finding was made; tests live in `tests/`, drive public entries and are rstest tables; no Python. Gate: `cargo xtask check`, then conformance on the client: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## The rules you implement (quoted from EQUIP-DISPLAY-EVIDENCE-1)

1. **Start:** all 512 `mPartsDisp` bits are 1 on every model, and all 512 `equipDisp` bits are 1 (`uBaseModel::uBaseModel`, `cpEquip::cpEquip`).
2. **Montage, per armour slot** (`rDDOModelMontage::applyParts` 0x65e150, `applyCoreParts` 0x65e200): nothing when `montage_num == 0`; `n = ModelParts % montage_max`; `mon = mindex[n]`, or `mindex[0]` when that is null; nothing when both are null. For each PARTS `{u16 no; u16 type; u32 group; u32 flg}` (stride 12) in file order: skip `type == 0` and any `no` this slot's pass already hid with 255; `k = ((u8*)mon.kind)[type]` (the 32 bytes DWARF types `u32 kind[8]` are read one byte per PARTS.type); `k == 255` hides; otherwise draw iff `(group >> (k & 31)) & 1`. The same bit goes to `equipDisp[no]`.
3. **Hide word** (`getHideInfo` 0x65ec80, a recorded body): `hide[ModelParts]` by the raw index (no `mindex`, no bound check), masked by modelType: 0 → 0xff, 1 → 0x3340, 2 → 0xf8000, 3 → 0x4600, 4 → 0x8340, 5 → 0x38000, 6 → 0x1880, 7 and 9 → 0x3877f, any other → 0. The slots that have a montage OR into H.
4. **Lists** i = 0..20 (`cpEquip::setPrimeFieldParts`, `rPlPartsInfo::setParts` 0x6cc310): `flag = !(H >> i & 1)`. Body and armour models: each p in pl_parts list i gets `flag && equipDisp[p]`. **Hair, beard and make-up get `flag` alone**, never `equipDisp`. A part in no list keeps step 2's value (armour) or 1 (body). Bit i of H is list i; list 20 (AA_HAND) has no hide bit.
5. **Scars** (body only, `rPlPartsInfo::setScar` 0x6cc3e0): **body parts 13 and 14 are the Arisen and Pawn scars**: part 13 = `ARISEN_SCAR_SET (mFlag & 1) && flag(list 8) && equipDisp[13]`; part 14 = `PAWN_SCAR_SET (mFlag & 2) && flag(list 10) && equipDisp[14]`. `mFlag` is the edit file's `cEditParam::mFlag`; this package takes it as an input value.
6. **GUN** (after the lists, so it wins; `applyPrimeFieldParts` 0x47d58b-0x47d5b8): when `mWeapon[0]`'s category is `nWeapon::GUN` (8), list 20 is hidden on every armour of modelType 3, list 14 on every armour of modelType 4, and list 10 on the body.
7. **Underwear** (0x47d5ca-0x47d7db): trousers (body part 251, `mUnderwear`) shown iff no armour of modelType 5, 7 or 9 and body parts 8 and 110 are drawn; brassiere (body part 250, `mUnderwear2`) shown iff no armour of modelType 4, 7 or 9 and body parts 5 and 100 are drawn.
8. **The epi table** (`rEquipPartsInfo::setEquipPartsDispFlag` 0x670d60): cpEquip slot s resets `table[s]`'s list to shown, `table` = {4,5,0,1,3,2,6} (0x1BF3070); for a fresh display it is a no-op, so it is read and checked, not applied as a change.

The beard model's existence (rule 9) and the alpha cutoff (rule 10) are not this package's: NPC-EXPORT-1 and MODEL-IBM-1 own them.

## Do

1. **Measure first** (a conformance print over the 2,038 loose `.dmt` files (measured: `research/scripts/prep4-npc-export/counts.sh`, 2026-12-02)): count the montages whose `kind` bytes each name a PARTS row of their type (or 255), the bytes that name none, the bytes ≥ 32 (where `k & 31` matters), and the files whose `hide` table is shorter than `montage_max`. Name the field each count reads.
2. **Montage accessors** in a new `crates/ddon-client/src/montage/parts.rs` (`montage.rs` gains only its `mod` line), over the kept `Montage::data`, with no change to the write (2,038 still byte for byte): `parts()`, `montage(model_parts) -> Option<&[u8; 32]>` by rule 2's fallback, `hide(model_parts) -> Option<u32>` masked as rule 3 masks (`None` past the table, never a panic), and `visible(model_parts) -> PartBits` by rule 2. The record layouts come from `rDDOModelMontage.h` (the reconstruction's bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/shared/rDDOModelMontage.h`; cite the header, not the bundle).
3. **Readers** for rPlPartsInfo (`.psi`, 2 files) and rEquipPartsInfo (`.epi`, 1 file) in a new `crates/ddon-client/src/parts_info.rs`, binrw, from their `load` (0x6cc280, 0x670cd0): the lists of s16 part numbers ended by a negative value; on the PC the table offset is a `u32` at 0xc. The game has no `save`: the write is derived and must reproduce 3 of 3 byte for byte. Registry lines in `catalog.rs`.
4. **The rules** in a new `crates/ddon-client/src/parts_display.rs`: `display(&DisplayInput) -> Display`, pure. `DisplayInput` holds the body's part numbers, each piece's `{slot, model_type, montage, model_parts, part numbers}`, the hair, beard and make-up models' part numbers, the pl_parts lists, the epi table, `mFlag`'s scar bits and whether `mWeapon[0]` is a GUN. `Display` holds one ordered `BTreeSet<u16>` of drawn parts per model and the two underwear booleans.
5. **Data checks reported as warnings** (each a `conformance:` line with its count, never a failure): `hide[]` bounds (a montage whose `montage_max` exceeds its hide count); scars past list 10 (parts 13 or 14 in any pl_parts list after 10, which would overwrite rule 5's bits); kind bytes that name no row; the two `.psi` files equal or not (`character_edit_common` and `game_common`).
6. **Tests:** rstest tables over synthetic montages and lists, one row per class: no montage; a fallback to `mindex[0]`; a 255 kind; a group bit past 31; each modelType mask and an unknown type; a list hidden by H; hair under a hidden list with `equipDisp` 0 (drawn by `flag` alone); each scar SET bit with its list shown and hidden; GUN on modelType 3, 4 and the body; each underwear condition.

## Files

New `crates/ddon-client/src/montage/parts.rs`, `crates/ddon-client/src/montage.rs` (the `mod` line only), new `crates/ddon-client/src/{parts_info,parts_display}.rs`, `crates/ddon-client/src/lib.rs` (module lines), `crates/ddon-client/src/catalog.rs` (registry lines), new `crates/ddon-client/tests/{montage_parts,parts_info,parts_display}.rs`, a new `crates/ddon-cli/tests/conformance/parts.rs` and its line in `conformance/main.rs`'s `families!`. Not `crates/ddon-cli/src/model*`: MODEL-IBM-1 holds them.

## Never

- A rule from a mesh or material name (`OBJ_Crack`, `OBJ_Shadow`): only the files' numbers.
- B38 MOD-BYTES-1's decoding of the same montage bytes: if it lands first, keep its API and build on it.

## Done

- Step 1's counts.
- `.psi` and `.epi` 3 of 3 byte for byte; `.dmt` 2,038 of 2,038 still byte for byte.
- **Leo's look 00 in a conformance test on named files**: `npc/n0005/...` pieces' montages `armor/ab210000_00/obj/ab/ab210000/model/ab210000_00.dmt` (ModelParts 2), `aa200000_00` (2), `al230000_00` (1), `wb240000_00` (0), `wl250000_00` (0), `ac260000_00` (0), with the sample's ModelParts as fixed inputs (ITEMLIST-1 will derive them), give NPC-SAMPLE-2's parts table (`research/npc-sample-2/report.md`, "The parts table (look 00)"): ab210000 130-135, 137, 140 drawn and 136 hidden; aa200000 150-153; al230000 160-162; wb240000 100, 101; wl250000 110 drawn and 117 hidden; the body's 6-10 hidden and 1-5 drawn; parts 13 and 14 hidden, since n0005's `mFlag` is 0 (measured: PREP4-NPC-EXPORT, `od -t u4 -j 8 -N 12` on `npc/n0005/obj/np/np400000/edit/n0005_00.edt`: mVersion 0, mUnitType 3, mFlag 0); the hide words 0x1000, 0x4400, 0xa0000, 0x200, 0x38000 (measured: `research/npc-export-prep-1/report.md` §0 fact 3).
- Step 5's warnings with their counts.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
