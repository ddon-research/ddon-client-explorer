
Summary:
1. All six drafts in half a are refreshed against explorer main 1b85930. On disk, every class still has exactly the census's file count (`loose_counts.out.txt`). Every load line the census cites still opens that class's `load` in the reconstruction sources (`load_lines.out.txt`).
2. Every draft was stale in the same places. They named main f121e24 and the DWARF bundle merge900 (now merge974), and gave an incomplete list of the core helpers. None of them mentioned the unread ratchet from VERIFY-UNREAD-1 (B93). These shared sections now live once, in `a/common.md`, and every brief points there.
3. PC32-TABLES-1 shrinks to 4 classes and 341 files (ala first, then rbd, sdsr, scsr). `.lcm` went to CAMERA-LIST-1 (B1982), `.dme` to ENEMY-MONTAGE-1 (B74), and `.psi`/`.epi` are already read on main.
4. Splits to stay within 3.5 hours: FRAMED-1 and FRAMED-2 (10 classes, 3,768 files / 11 single-file classes), DECLARED-1 and DECLARED-2 (pen and plt, 415 files / 6 single files), TABLES-REST-1 and TABLES-REST-2 (rTable plus the nested rAcquirement tables, 174 files / ptk, wta, paa, mgcc, f2p). GAME-DATA-1 gets a conditional -2. LAYOUT-GROUP-1 stays whole at 3.5 hours.
5. Three source details in the drafts were wrong or loose:
   - rWeatherInfoTbl's `readMtArrayEx` calls are in `rWeatherScript.cpp` 330-332, not `rWeatherInfo.cpp`.
   - rWaypoint's fixed-count array is `mPointIdx`, written whole as `sizeof` bytes (s32 × 8). It is not `readDataArray`.
   - The four rAcquirement tables have nested `loadData` bodies in `rAcquirement.cpp` (lines 98, 125, 156, 184), although the census says "no load body".

---

# READER-BRIEFS-REFRESH, half a (037 B21)

Researcher, read-only, 2026-12-02, about 40 minutes of a 45-minute box. No git state was changed and nothing was built. Everything was written under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/`.

One slip: I first wrote one file, `target/scratch-rbr-catalog.txt`, outside that folder, and deleted it at once. The same dump is now at `a/scripts/catalog-main-1b85930.rs`.

## Files

In `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/a/`:

**Briefs:**
- `common.md`: the shared sections (where you work, how a class is added on 1b85930, the ratchet, registry lines, Never, Done).
- `brief-framed-1.md` (with FRAMED-2)
- `brief-layout-group-1.md`
- `brief-pc32-tables-1.md`
- `brief-declared-1.md` (with DECLARED-2)
- `brief-tables-rest-1.md` (with TABLES-REST-2)
- `brief-game-data-1.md` (with a conditional GAME-DATA-2)

**Scripts and outputs, in `scripts/`:**
- `loose_counts.sh` uses `fd` and `rg` over `D:/DDON_02030004/nativePC/rom` and takes 66 s. Its outputs are `loose_counts.out.txt` and `loose_files.txt`.
- `load_lines.py` (`python -X utf8 -I`) reads the census's load line from the sources and checks for a DWARF `shared/<class>.h`. Its output is `load_lines.out.txt`.
- `catalog-main-1b85930.rs` is `git show main:crates/ddon-client/src/catalog.rs`.

## What I checked on main 1b85930 (`D:/ddon-client-explorer`, source only)

- **Core helpers.** `crates/ddon-client/src/core.rs` re-exports `Align`, `Bits`, `Computed`, `Ctx`, `Magic`, `Place`, `Placed`, `Ps4Zeros`, `RelBounds`, `RelOffset`, `Rest`, `SignedWord`, `Version16`, `Version32`, `Word`, `Zeros`, `bit_field`, `count` and `pack_bits`. Inside the crate it also has `derived`, `write_checked`, `write_ranged` and `index_in`. Also re-exported: `Crossing` (from `pc32`), `FieldTable`, `resource`, `Ps4Route` and `VersionStatus`.
- **The registry.** It is `catalog.rs`'s `crate::tbl2::with_tables! { … }` list, which the `resources!` macro expands. `ParamsInfo` and `PlPartsInfo`/`EquipPartsInfo` are already in it (`parts_info.rs`).
- **The tbl2 generator.** It is in `xtask/src/tbl2.rs` and `tbl2/{emit,interpret,source,tests,tests_embedded}.rs`, plus `interpret/{embedded,inlined,members}.rs`. There is no framed module on main.
  - `tbl2/classes.rs` `UNREAD` lists rCollNode, rOmLoadList, rPawnAIAction, rPriorityThink and rWeatherInfoTbl, each with its reason.
  - The conformance file `tbl2.rs` has `least: Some(("rTbl2", 153))`.
- **Conformance families.** These exist: archive, effect, material, modding, model, model_gltf, montage_color, motion, parts, pose, shader, sound, stage (with its `versioned` list), tbl2, text, texture, vertex and xfs.
- **`pc32/`.** It holds material, montage, motion and scheduler.
- **The paused branch `e3g-classes` (3dc55a2).** It has the framed port (`xtask/src/tbl2/framed.rs` 170 lines, `interpret/framed.rs` 258, `tests_framed.rs` 316, `ddon-schema/src/framed*`) and `layout_group.rs` (551) with its tests (223). All of it uses `ddon-schema`, the crate's name before CRATES-1.
- **Branch `stage-readers-1`.** It sits at 1b85930 with no commits yet; STAGE-READERS-1 is running and owns rOmParam.
- **The reconstructor's harness facts.** `crates/reconstructor-harness/src/pc32/tables.rs` (365 lines; its table at lines 6-11 lists rArchiveListArray, rRigidBody, rCameraList, rSoundDirectionalSet and rSoundCurveSet) and `declared.rs` (269) both exist. The DWARF bundle `output_2026-12-02_024_merge974/shared/` also exists.

## Per package: what changed from the draft

### FRAMED-1 (B94)

- **Stale:** main f121e24, merge900, and the 6-hour box.
- **Checked:** all 21 classes are present at the census counts, and each load line holds.
  - The version words of the five I opened match the draft: rWaypoint is `0x545057` then 2, and rLayoutGroupParam is 64. Each brief still says to re-derive the words from the loads.
  - rWaypoint does not use `readDataArray`. Its route's `mPointIdx` is written whole as `sizeof` bytes (`rWaypoint::save`; `MtProperty` gives s32 × 8). The brief now says that.
- **Split:**
  - FRAMED-1 (3.5 h): the generator port plus qmi, sar, smc, wep, sn2, wsi, fmi, tdm, pqt and dmi, 3,768 files.
  - FRAMED-2 (2 h): ari, arj, ars, cqi, lai, tlt, jtq, tqg, wpt, wp2 and pam, one file each, with the fixed-count array and pam's two uncompared words.
- **Added:** a `framed::UNREAD` list, the ratchet lowered by 10 and then 11, and canary files.
- **Order and overlap:** TABLES-REST-1 comes after both parts (they share `xtask/src/tbl2/**`). It still skips ned and edt (EDIT-DATA-1) and sti (STAGE-READERS-1).

### LAYOUT-GROUP-1 (B95)

- **Stale:** main, merge900, the 4-hour box (now 3.5 hours), and a Done that left out stage 200.
- **Checked:**
  - The load at `rLayoutGroupParam.cpp` 1232: magic 0x6c7067 (`gpl\0`), version 64, a u32 count with that many u32 words, then `groupNum`.
  - The DWARF headers are `shared/rLayoutGroupParam.h` and `cPartsGroupList.h`.
  - Stage 200's `st0200_{s,p,n}.gpl` are present under `stage/st0200/st0200/scr/st0200/etc/`.
- **Overlap:** STAGE-READERS-1 also edits `tests/conformance/stage.rs`. Whichever lands second rebases (one `versioned` line plus a check).

### PC32-TABLES-1 (B96)

- **Removed:** lcm (CAMERA-LIST-1, B1982), dme (B74), and psi/epi (read on main by `parts_info.rs`).
- **Now:** ala 256, rbd 83, sdsr 1 and scsr 1, 341 files, 3.5 hours; ala first, with a tag accessor for STAGE-RESOLVE-1.
- **Overlap:** CAMERA-LIST-1 may need the same "leading table, then the rest at the next multiple of 16" helper. It lives once, in `pc32/tables.rs`.

### DECLARED-1 (B97)

- **Stale:** main, merge900, the 5-hour box.
- **Checked:** the load lines (`rkThinkData.cpp` 121, with `mArrayListNum` at line 129) and the harness's fixtures for pen, plt, nem, ppt and abl.
- **Split:**
  - DECLARED-1 (3.5 h): the declared-size rule and the `pc32/declared.rs` crossing on pen and plt, 415 files.
  - DECLARED-2 (2.5 h): peg, nem, nmm, nms, ppt and abl.

### TABLES-REST-1 (B98)

- **Stale:** the 4-hour box, and the rOmParam fallback (STAGE-READERS-1 is running and owns it, so it is removed here).
- **Corrected:**
  - The wta reads are in `rWeatherScript.cpp` 330-332.
  - The ptk read is at `rPriorityThink.cpp` 3452.
  - The four rAcquirement `loadData` bodies are at `rAcquirement.cpp` 98, 125, 156 and 184.
- **Split:**
  - TABLES-REST-1 (3 h): eef, spg_tbl and ali plus csd, nsd, aad and abd, 174 files; `least` goes from 153 to 160.
  - TABLES-REST-2 (2.5 h): ptk, wta, paa (bytes), mgcc and f2p. lae stays unread, named.
- **Order:** after FRAMED-1 and FRAMED-2.

### GAME-DATA-1 (B102)

- **Stale:** main, merge900, the 4-hour box (now 3.5 hours).
- **Checked:** cpe 318, sdt 11, gii 3 and nll 1 are present, and their load lines hold.
- **Added:** a stop rule. If cpe runs past 2.5 hours, gii and nll go to GAME-DATA-2 (1.5 hours).

## Order across half a

- FRAMED-1, then FRAMED-2, then TABLES-REST-1, then TABLES-REST-2. All four share `xtask/src/tbl2/**`.
- LAYOUT-GROUP-1, PC32-TABLES-1, DECLARED-1 (then -2) and GAME-DATA-1 are independent of each other and of that chain.
- What they share with other packages:
  - the registry lines (append-only);
  - `tests/conformance/stage.rs` (LAYOUT-GROUP-1 with STAGE-READERS-1);
  - `pc32.rs` (PC32-TABLES-1, DECLARED-1 and CAMERA-LIST-1, one line each).

## Ratchet arithmetic

Half a reads 52 classes once every part lands:

| Package | Classes |
|---|---:|
| FRAMED-1 and -2 | 21 |
| LAYOUT-GROUP-1 | 1 |
| PC32-TABLES-1 | 4 |
| DECLARED-1 and -2 | 8 |
| TABLES-REST-1 and -2 | 12 |
| GAME-DATA-1 | 4 |

rLinkageEnemy stays unread.

## Claims not verified

- That the rTable classes (eef, spg_tbl, ali) and the nested rAcquirement tables count in the `rTbl2` family's `least`. If rTable gets a family of its own, the 153 → 160 line becomes its own `least`.
- The magic and version words of the framed classes beyond rWaypoint and rLayoutGroupParam; they were taken from the draft and the paused branch, and the briefs say to re-check them from each load.
- The harness's PC and PS4 sizes for rkThinkData, rPlantTree and the table images. They were copied from the drafts and the header of `tables.rs`, not re-measured.
- Whether each class's DWARF layout changes a width on the PS4. Each brief makes that check its own step.
- The time estimates for the split parts.
