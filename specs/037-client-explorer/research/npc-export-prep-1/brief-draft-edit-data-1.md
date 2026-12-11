Slots: none.

# Brief: plan-EDIT-DATA-1: rNpcEditData (`.ned`) and rCharacterEdit (`.edt`) read and written back (037 B62)

Role: implementer, plan-EDIT-DATA-1. Time box: 2 hours. At 1.75 hours, commit and end with a handoff.

IDA: none.

Usage: `npc export` (B62) starts from an NPC's `.ned` (what it wears) and `.edt` (its look). NPC-SAMPLE-1 decoded both by structure with inline Python.

## Where you work

**After CRATES-1 has merged**, in the readers-lane explorer worktree the coordinator names, on a branch `edit-data-1` from main. Use CRATES-1's target rule. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/edit-data-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). A layout cites its source by function. Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. Tests drive public entries, with synthetic files. Never push; never write into the client folders.

## Do

1. **Measure first:** count the `.ned` (585) and `.edt` (610) files, their versions and sizes, and the histogram of `.edt`'s `mBodyType` and `mUnitType`. A probe (`specs/037-client-explorer/research/scripts/npc-export-prep-1/edit_probe.py`) gives the expected values: n0005 has `mBodyType` 0 and n1013 has 1; all 610 files are 983 bytes.
2. **rNpcEditData** (`ddon_client::npc_edit`), in binrw from `rNpcEditData::load` (0x6aa5a0) and `save` (0x6aa680):
   - magic `NED\0` and version 3;
   - a `u32` count and that many `u32` into `mEquip`;
   - `mItem`.

   The slot names come from `rNpcEditData.h` (main and sub weapon, helm, body armour and clothing, arms, legs, accessory, five jewellery, lantern) as an accessor by slot.
3. **rCharacterEdit** (`ddon_client::character_edit`), in binrw from `rCharacterEdit::load` (0x651fc0) and `cEditParam::load` (0x94f20):
   - magic `EDT\0` and version 23;
   - `mVersion`, `mUnitType` and `mFlag` (`u32`), and `mBodyType` (`u8`);
   - 20 `s32`, from `mHair` to `mColorMakeup`, in the load's order;
   - 63 `cEditValue` (f32 value, min, max; s16 `mDiv`), named by member.

   The total is 983 bytes. `cEditParam::save` writes the same; check its order against the load in the reconstruction's `cEditParam.cpp`, and cite both.
4. **Conformance:** 585 of 585 and 610 of 610 read and written back byte for byte, crossed PC to PS4 to PC, season 2.
5. **Tests:** rstest tables, one row each for:
   - a full file;
   - each wrong magic or version (kept as `Unknown`);
   - a `.ned` count of 0 and of 16;
   - a truncated file, refused by name.

## Files

New `crates/ddon-client/src/{npc_edit,character_edit}.rs`, `crates/ddon-client/src/lib.rs` (module lines), the class registry lines, new `crates/ddon-client/tests/{npc_edit,character_edit}.rs`, a new `crates/ddon-cli/tests/conformance/edit.rs`.

## Done

- 585 and 610 byte for byte, and crossed.
- Step 1's histograms.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
