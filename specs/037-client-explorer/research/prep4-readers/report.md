
# PREP4-READERS: the explorer's unread classes cut into reader packages, plus TEXTURE-IMPORT-1's handoff (037 B21, B86, B87, B45)

This was a read-only planner run of about 55 minutes. No git state or code changed in either repository.
- **Scripts** (in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/prep4-readers/`): `census.py`, `shapes.py`, `cut.py`, `drafts.py`.
- **Data** (beside this report): `census.txt`, `shapes.txt`, and `census.md` (the full 95-row table with a package column and per-package totals), plus the 14 brief drafts.

## Summary

1. **Both numbers.** The schema reads 202 classes (measured: `ddon-client-explorer fields --format json`, main-release binary). The client index `D:/ddon-data-s2/client/02030004.csv` has 290 resource classes with files.
   - 195 of the 290 have a reader. **95 have none: 13,251 files, 346,992,842 bytes.**
   - Left out of the 290: nested `.arc` entries (rArchive, 1,995, which `verify` reads as archives) and one nameless index row, `param\PlayerExpTable.` (rPlayerExpTable, which is read).
   - The other 7 classes the schema reads have no files in the index (rCollGeom, rCollIndex, rPlayerExpTable, rRegionBreakInfo, rShader2, rShaderPackage, rSoundSourceOggVorbis).
   - So the right phrasing is "195 of 290 classes read, 95 unread", never "every client file round-trips".
2. **The counts are archive entries in the index.** They equal the loose-file counts wherever a loose count is known (gfd 88, gui 484, sti 293, ned 585, edt 610). The main-release binary was built at 00:43, before f121e24 (01:54). CRATES-1 is a rename with identical conformance, so the class set is unchanged.
3. **The cut:**
   - 13 packages here (plan-P1..P13) plus 3 drafted elsewhere cover all 95 classes.
   - FONT-READ-1 (B86) is plan-P2 and GUI-READ-1 (B87) is plan-P3, each quoting the research's layouts.
   - Drafted elsewhere: `.ned`/`.edt` go to EDIT-DATA-1 (B62, prep4-npc-export); rStageInfo, rOmParam, rStageList and rNavigationMesh go to STAGE-READERS-1 (B79); rItemList goes to ITEMLIST-1.
4. **TEXTURE-IMPORT-1:**
   - The branch holds two commits on 5112e79, and 7 of its files overlap CRATES-1. Six new `use ddon_schema::` lines need renaming.
   - The commit message claims 81,927 of 81,927 for the DDS route, but no recorded run backs it, so it must be re-run.
   - Still missing: the unchanged-page hash rule, and luma coverage for YCCA font pages.

## 1. Census (top rows; all 95 rows are in `census.md`)

The "full layout" column says whether the bundle's `layout.json` has the class's full layout. "no" means `output_2026-12-01_024_merge900` only forward-declares the class; its definition is in the recompilation headers.

| Files | Bytes | Ext | Class | Full layout (merge900) | load/save in sources | Package |
|---:|---:|---|---|---|---|---|
| 2,054 | 6,217,528 | gpl | rLayoutGroupParamList | yes | load/save | P5 |
| 1,086 | 114,116 | qmi | rQuestMarkerInfo | yes | load/save | P4 |
| 759 | 70,176,488 | dwm | rDeformWeightMap | yes | load/save | P10 |
| 610 | 599,630 | edt | rCharacterEdit | yes | load/save | EDIT-DATA-1 |
| 596 | 321,967 | sar | rSoundAreaInfo | yes | load/save | P4 |
| 585 | 46,800 | ned | rNpcEditData | no | load/save | EDIT-DATA-1 |
| 577 | 62,742 | smc | rSituationMsgCtrl | yes | load/save | P4 |
| 484 | 14,809,712 | gui | rGUI | yes | load/save | P3 |
| 438 | 91,616,023 | nav | rNavigationMesh | yes | load/save | STAGE-READERS-1 |
| 429 | 57,568,654 | grs | rGrass | yes | load/save | P13 |
| 412 | 487,392 | wep | rWeatherEffectParam | yes | load/save | P4 |
| 381 | 70,943,032 | pen | rkThinkData | yes | load/save | P7 |
| 373 | 66,804 | sn2 | rAISensor | yes | load/save | P4 |
| 354 | 1,703,448 | revr | rSoundReverb | yes | load/save | P11 |
| 336 | 534,912 | dme | rDDOModelMontageEm | yes | load/save | P6 |
| 318 | 94,662 | cpe | rCharParamEnemy | yes | load/save | P12 |
| 299 | 33,506 | wsi | rWeatherStageInfo | yes | load/save | P4 |
| 293 | 167,866 | sti | rStageInfo | yes | load/save | STAGE-READERS-1 |
| 256 | 2,740,884 | ala | rArchiveListArray | yes | load/save | P6 |
| 232 | 94,604 | gmp | rGUIMapSetting | yes | load/save | P9 |
| 88 | 4,145,984 | gfd | rGUIFont | yes | load/save | P2 |
| 2 | 4,194,320 | bft | rBrowserFont | no | load | P2 |
| 2 | 1,364,010 | omp | rOmParam | yes | load/save | STAGE-READERS-1 |
| 1 | 6,319 | slt | rStageList | yes | load/save | STAGE-READERS-1 |

**Classes with no `load` body in the recompilation sources:** rAcquirement::rCustomSkillData, rNormalSkillData, rAbilityAddData, rAbilityData, rPawnAIAction, rPriorityThink, rWeatherInfoTbl and rLinkageEnemy.
- The four rAcquirement classes have `rAcquirement::rX::loadData` (`rAcquirement.cpp` 98-184): they are rTbl2 classes the generator misses by their nested name.
- rLinkageEnemy has no load located at all (VERSIONS-1 found none either).

**Totals per package** (from `census.md`):

| Package | Classes | Files | Bytes |
|---|---:|---:|---:|
| P2 | 2 | 90 | 8,340,304 |
| P3 | 1 | 484 | 14,809,712 |
| P4 | 21 | 3,779 | 1,158,097 |
| P5 | 1 | 2,054 | 6,217,528 |
| P6 | 8 | 717 | 4,239,007 |
| P7 | 8 | 421 | 71,872,990 |
| P8 | 13 | 183 | 218,841 |
| P9 | 13 | 735 | 2,000,848 |
| P10 | 4 | 934 | 79,559,964 |
| P11 | 9 | 731 | 2,825,400 |
| P12 | 4 | 333 | 130,693 |
| P13 | 4 | 860 | 60,561,500 |
| EDIT-DATA-1 | 2 | 1,195 | 646,430 |
| STAGE-READERS-1 | 4 | 734 | 93,154,218 |
| ITEMLIST-1 | 1 | 1 | 1,257,310 |
| all | 95 | 13,251 | 346,992,842 |

## 2. The packages, grouped by mechanism and listed in dependency order

Every draft has the same "Where you work" block:
- a new worktree `D:/ddon-client-explorer-wt/<slug>` from main;
- `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/<slug>`;
- scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/<slug>/`;
- the paths after CRATES-1;
- one way to add a class: a `#[resource]` version enum with `#[derive(FieldTable)]`, a line in `catalog.rs`'s `resources!`, a module line in `lib.rs`, a `Ps4Route`, and a conformance family.

Every draft's acceptance is `verify` N of N per class, plus a case table.

- **plan-P1 VERIFY-UNREAD-1** (2 h; this is the cut's own measurement and goes first):
  - `verify` prints each extension whose class has no reader (`ddon_client::dti::type_id_of` → `class_of`), with its files and bytes, then the summary "classes read N; classes with files and no reader M (F files)".
  - It does not change the exit code.
  - Conformance gets a ratchet: the unread count is at most 95, and every reader package lowers it.
  - Files: `crates/ddon-cli/src/verify.rs`, `tests/conformance/main.rs`, the README.
- **plan-P2 FONT-READ-1** (B86, 4 h):
  - rGUIFont `.gfd`, 88 files: `GFD\0`, version 0x10c06, the 7 u32s, f32 maxAscent/maxDescent, descents, the u32-length path, then 16-byte CHAR records `code; textureIndex:8 u:12 v:12; offset:8 tw:12 th:12; w:12 descentIndex:4 isValid:1 requestLayout:1 invisible:1 pad:13` (`rGUIFont.cpp` 35-145).
  - rBrowserFont `.bft`, 2 files: version 0x20140000, `mFontSize`, then an opaque block kept as bytes.
  - Builds on the existing `Bits`/`bit_field`. New `gui_font.rs` and `browser_font.rs`.
- **plan-P3 GUI-READ-1** (B87, 6 h):
  - rGUI, 484 files: header 0xa0 plus 33 slots; sections in the harness's `pc32/gui.rs` `ORDER` (copied as facts), each at the next multiple of 16, with zero gaps, and `HEADER::size` = the file length.
  - Pools and extend data are kept as blocks. `INIT_BOOL`/`INIT_INT` values are inline. `ControlPoint` is H|V<<2 and `Layout` is H|V<<4.
  - The PS4 side is a `pc32/gui.rs` crossing.
  - Also: `export` writes JSON and YAML for title_00 and gauge_exp.
- **plan-P4 FRAMED-1** (E3G-REDO-1's framed part, 6 h, 21 classes, 3,779 files):
  - Port the paused `e3g-classes` framed generator (3dc55a2: `xtask/src/tbl2/framed.rs`, `interpret/framed.rs`, `tests_framed.rs`) onto TABLE-1's emitter.
  - Classes: qmi, sar, smc, wep, sn2, wsi, fmi, tdm, pqt, dmi, ari, arj, ars, cqi, lai, tlt, jtq, tqg, wpt, wp2 and pam.
  - **It skips ned, edt and sti, naming the owner of each.**
- **plan-P5 LAYOUT-GROUP-1** (4 h): rLayoutGroupParamList, 2,054 files, version 64 at 0x69bd58. The paused branch's `layout_group.rs` (551 lines) serves as the fact checklist.
- **plan-P6 PC32-TABLES-1** (5 h, 717 files): whole-file images with leading record tables, using the harness's `tables.rs` facts.
  - Classes: ala 256, rbd 83, lcm 37, epi 1, psi 2, sdsr 1, scsr 1.
  - Also dme 336, added as a second `Format` in the existing `montage.rs` / `pc32/montage.rs`.
- **plan-P7 DECLARED-1** (5 h, 421 files): classes whose files declare their load's memory size, using the harness's `declared.rs` facts (421 of 421 measured there).
  - Classes: pen 381, plt 34, peg, nem, nmm, nms, ppt, abl.
  - The PS4 side is a crossing that rewrites the declared size.
- **plan-P8 TABLES-REST-1** (4 h, 183 files; **after P4**, since both change `xtask/src/tbl2/**`):
  - rTable `TBL` classes: eef 141, spg_tbl 7, ali 2.
  - The nested `rAcquirement::*` names: 24 files.
  - ptk and wta, through `readMtArrayEx`.
  - paa's records stay as bytes because `cPawnAIActInter::load` has no source.
  - mgcc and f2p.
  - lae only if its load is located.
- **plan-P9 STAGE-STREAM-1** (6 h, 735 files): 13 DD_ONLINE stage and map classes read with `MtDataReader` and nested loops: gmp 232, sca 159, scpx 154, fmd 77, scc 46, lcd 33, msd 13, sja 8, faa 5, scp 5, esp, fal, msl.
- **plan-P10 SCENERY-READ-1** (5 h, 934 files): dwm 759, ctc 47, sky 64 (its version word is unmeasured, so measure it first), stc 64.
- **plan-P11 FX-SOUND-1** (6 h, 731 files): revr 354, vib 165, e2d 92, efs 72, smxr 28, shi 17, equr, sbb, lrc.
- **plan-P12 GAME-DATA-1** (4 h, 333 files): cpe 318, sdt 11, gii 3, nll 1.
- **plan-P13 SCENERY-IMAGE-1** (6 h, 860 files): raw stream images grs 429, grw 179, swm 206, occ 46.
  - Each class has a PS4 crossing where DWARF shows pointers.
  - `Refused` is used only with a named reason, where no rule has been measured.

The address and version behind each class's facts are cited in its draft, from the VERSIONS-1 census (`research/versions-1/report.md`), the harness modules or the source lines.

## 3. Coupling, lanes and order

- **Shared registry lines** (`lib.rs`, `catalog.rs` `resources!`, `conformance/main.rs` `families!`, `pc32.rs` module lines): every reader package appends one-liners. They can run side by side, and the coordinator resolves those lines at merge.
- **Real overlaps:**
  - **P4 and P8** both change `xtask/src/tbl2/**` and `tbl2/classes.rs`, so they queue, P4 first.
  - **P2 and P3** share the new `gui` conformance family file: whichever lands second appends its class.
  - **P6 and the existing `montage.rs`:** no other package touches it.
  - **P4 against EDIT-DATA-1 and STAGE-READERS-1:** the old generator emitted ned, edt and sti. P4 must skip them so that two readers never claim one class.
  - **P8 against STAGE-READERS-1:** rOmParam is rTable-shaped. If STAGE-READERS-1 has not landed, P8 takes it and tells the coordinator.
- **Downstream consumers:**
  - P2 and P3 feed FONT-EXPORT (B68), GUI-EXPORT (B66), GUI-RESOLVE (B88) and GUI-RENDER (B89).
  - P5, P9, P10 and P13 feed the scene export (B64).
  - TEXTURE-IMPORT-1 feeds FONT-EXPORT's page re-import.
  - None of the reader packages overlaps MODEL-IBM-1 (model export files) or TEXTURE-IMPORT-1 (CLI texture files).
- **Proposed waves** (the cap is 4 implementers):
  1. P1 VERIFY-UNREAD-1, P2 FONT-READ-1, P3 GUI-READ-1, and TEXTURE-IMPORT-1's handoff (kept worktree). EDIT-DATA-1 and STAGE-READERS-1 come from their own planners.
  2. P4 FRAMED-1, P5 LAYOUT-GROUP-1, P6 PC32-TABLES-1, P7 DECLARED-1.
  3. P8 TABLES-REST-1 (after P4), P9, P10, P12.
  4. P11, P13.
- **Disjoint enough to run together:** P1, P2, P3, P5, P6, P7, P9, P10, P11, P12, P13 and the texture handoff, apart from registry lines. Only P8 must queue (behind P4).

## 4. Decisions

- **Coordinator:**
  - **ned/edt ownership.** I recommend EDIT-DATA-1 (hand modules with slot accessors); FRAMED-1 then skips them. The alternative is that the generator emits them and EDIT-DATA-1 only adds accessors.
  - **Whether the `verify` ratchet is a conformance assertion or report-only.** P1's draft makes it an assertion.
- **User, only if wanted:**
  - Whether `verify` should exit 1 while unread classes remain. P1 keeps exit 0, because the explorer's Coverage rule calls unread files "a gap to close", not a failure.
  - Whether `Ps4Route::Refused` is acceptable for a P13 class with no measured PS4 rule. Today's practice names it, and I'd keep that.
- **No inference outside approved kinds:**
  - Every layout comes from a `load`/`save` source or the harness's measured facts.
  - Parts with no source stay as named bytes: rBrowserFont's block, paa's records, gii's code buffer.
  - rLinkageEnemy stays unread until its load is located.

## 5. Measurement this cut rests on

- **It exists:** the index census (`census.py` over `fields --format json` and `02030004.csv`; outputs `census.txt` and `census.md`) and the load shapes (`shapes.py`, `shapes.txt`).
- **Missing:** a loose-file count of unread classes from the explorer itself. P1 produces it. If P1's numbers differ from the index's 95 classes and 13,251 files, the cut is redone.
- **Each package also measures its own baseline first:** its files per class, read 0 today.
- **Labels on numbers from reports:**
  - 484 of 484 and 88 of 88 (measured: `research/gui-export-research-1/report.md` §3/§3a).
  - The 421 of 421 declared-size rule (measured: the harness's `pc32/declared.rs` doc).
  - The 81,927 DDS route: the TEXTURE-IMPORT-1 commit claims it; no recorded run.

## 6. TEXTURE-IMPORT-1 handoff (`brief-draft-texture-import-1-handoff.md`)

- **fa1972c:** texpresso 2.0 (MIT) and libm 0.2.
- **4c6119b:** the routes, 876 lines in 7 files:
  - The DDS route keeps blocks and takes the header from `--like`.
  - The PNG route uses `untransform`, then triangle-filter mips, then `Encoder::of`: BC1-BC3 through texpresso and the uncompressed DXGI layouts; BC5_SNORM and BC7 are refused.
  - A `PNG_TOLERANCE` table, for example BCX_YCCA_SRGB 1.6 mean and BC3_SRGB 0.03.
- **Overlap with CRATES-1:** 7 files (both `Cargo.toml`s, `lib.rs`, `texture.rs`, `format.rs`, `conformance/texture.rs`, `textures.rs`).
- **Renames:** six `use ddon_schema::` lines become `ddon_client::`.
- **What is left:**
  - Re-measure the DDS count.
  - The unchanged-page rule: record a decode hash at `--to png`, and write the original `.tex` bytes when it matches. Check N of N on the 271 font pages and the GUI atlases (hud00_ID, window_ID, the title pages).
  - An explicit `--coverage alpha` that maps the BMFont alpha into YCCA luma, with its error measured on the 271 font pages.
  - BC3_SRGB and B8G8R8A8 are already covered.
- **Where it runs:** the kept worktree `D:/ddon-client-explorer-wt/model-vertex-1` and its target.

## Files

- **Drafts** (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep4-readers/`):
  - `brief-draft-verify-unread-1.md`
  - `brief-draft-font-read-1.md`
  - `brief-draft-gui-read-1.md`
  - `brief-draft-framed-1.md`
  - `brief-draft-layout-group-1.md`
  - `brief-draft-pc32-tables-1.md`
  - `brief-draft-declared-1.md`
  - `brief-draft-tables-rest-1.md`
  - `brief-draft-stage-stream-1.md`
  - `brief-draft-scenery-read-1.md`
  - `brief-draft-scenery-image-1.md`
  - `brief-draft-fx-sound-1.md`
  - `brief-draft-game-data-1.md`
  - `brief-draft-texture-import-1-handoff.md`
- **Data:** `census.md`, `census.txt`, `shapes.txt`, in the same folder.
- **Scripts:** `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/prep4-readers/` (`census.py`, `shapes.py`, `cut.py`, `drafts.py`). `drafts.py` regenerates the 13 reader drafts from one table.
- **Scratch inputs:** `C:/ddon-dwarf-reconstructor-rust/target/scratch/prep4-readers/` (`fields.json`, `loadsave_defs.txt`).
