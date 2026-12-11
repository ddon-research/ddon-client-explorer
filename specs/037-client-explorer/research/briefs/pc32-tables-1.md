Slots: none.

# Brief: plan-PC32-TABLES-1: the whole-file images with leading record tables: rArchiveListArray first, then rRigidBody, rSoundDirectionalSet, rSoundCurveSet (4 classes, 341 files) (037 B96, B21)

Role: implementer, plan-PC32-TABLES-1. Backlog B96. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: these loads read the file whole and move the offsets of its leading record tables in place; the PS4 layout widens the offsets and pointers. The reconstructor harness measured each (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/tables.rs` lines 1-20, the table of records and sizes; facts to copy), and the explorer already crosses rDDOModelMontage this way (`crates/ddon-client/src/montage.rs`, `pc32/montage.rs`). STAGE-RESOLVE-1 (B80) needs the `.ala` reader (SCENE-EVIDENCE-1 rule 8), so rArchiveListArray comes first.

**Moved out since the draft (the coordinator, 2026-12-02):** rCameraList (`.lcm`) is CAMERA-LIST-1's (B1982, which decodes and lays out what this package would have kept as bytes); rDDOModelMontageEm (`.dme`) is ENEMY-MONTAGE-1's (B74); rPlPartsInfo and rEquipPartsInfo (`.psi`, `.epi`) are read on main by PARTS-DISPLAY-1 (`parts_info.rs`). Leave all four out.

## Where you work, how a class is added, the ratchet, registry lines

As `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/common.md` states, with `<package>` = `pc32-tables-1`. Overlap: CAMERA-LIST-1 (B1982) may add its own `pc32/` crossing for `.lcm`; if both need a helper for "a leading record table, then a rest at the next multiple of 16", it lives once in `pc32/tables.rs` (yours) and the second to land uses it; `pc32.rs` takes one line each.

## Do

1. **Measure first:** the loose files per class (equal to the census: `research/reader-briefs-refresh/a/scripts/loose_counts.out.txt`): `ala` 256, `rbd` 83, `sdsr` 1, `scsr` 1; 0 read.
2. **The table images** (one module per class, or `crates/ddon-client/src/table_image.rs` with one type per class; crossings in a new `pc32/tables.rs`), each record cited to its header, the sizes PC/PS4 from the harness table:
   - rArchiveListArray (`ala`, `cArchiveListTag` 0x18 PC / 0x20 PS4; `rArchiveListArray::load`, `DD_ONLINE/prog/rArchiveListArray.cpp` 33; load only): first, with an accessor over the tags (each archive path and its fields) for STAGE-RESOLVE-1;
   - rRigidBody (`rbd`, `RIGID_BODY` 0xb0/0xb8, `GEOMETRY` 0x10/0x18; `XFramework/rRigidBody.cpp` 42);
   - rSoundDirectionalSet (`sdsr`, `List` 12/16, `DirectionalCurve` 20/24; `XFramework/rSoundDirectionalSet.cpp` 31);
   - rSoundCurveSet (`scsr`, the `Curve*` references 4/8; `XFramework/rSoundCurveSet.cpp` 24).
   What follows the records is carried as bytes, named.
3. **Crossing:** each a `Crossing` that fails closed (a dropped byte must be zero, every offset lands on a record or in the rest), as `pc32/montage.rs` does.
4. **Tests:** rstest tables per shape over synthetic images: zero records, one, many; an offset outside the image; an empty offset (0 or -1, per the harness's `Empty`); a PS4 image with a non-zero high half (refused by name); a rest of zero bytes and a non-empty rest.

## Canary

`launcher/ala/ala_launcher/7f.ala` (and the harness's fixture `16.ala` names a second), `om/om522750/obj/om/om522750/etc/om522750.rbd`, `sound/sound_common/sound/set/cv/snd_int_di_set.sdsr`, `sound/sound_common/sound/set/cv/snd_int_cv_set.scsr` (under `D:/DDON_02030004/nativePC/rom`, present 2026-12-02); the `.ala` accessor's archive list for one stage printed in conformance.

## Files

New modules under `crates/ddon-client/src/` for the four classes, new `crates/ddon-client/src/pc32/tables.rs`, `pc32.rs` (module line), new tests under `crates/ddon-client/tests/`; registry lines; conformance family lines (a `tables` family, or the `stage` family for `.ala` and `sound` for the two sound sets).

## Never

As `common.md`. Also: no `.lcm`, `.dme`, `.psi` or `.epi` here.

## Done

- `verify`: each class N of N (341 files) on the PC, crossed to the PS4 and back; the ratchet lowered by 4.
- The rest as `common.md`'s Done.
