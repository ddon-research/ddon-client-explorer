Slots: none.

# Brief: plan-E3G-REDO: the unread classes on the new design, the framed tables first, then the module batches (037 B21, B27)

Role: implementer, plan-E3G-REDO. Time box: 3 hours per package below; at 2.75 hours, commit and end with a handoff that names the package reached.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

A new explorer worktree after STAGE-1 has merged: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/e3g-redo -b e3g-redo main` (take the current main). The paused branch `e3g-classes` (3dc55a2, worktree `D:/ddon-client-explorer-wt/e3g-classes`, based on 621bce9, before the redesign) is read only: its code is the source of facts, never merged. Work only in your worktree, with absolute paths; never push. **Disk:** D is nearly full (the user, 2026-12-01): build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/e3g-redo` in every cargo and xtask call, never a target/ on D; scratch and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/e3g-redo/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). CRATES-1 renames the crates after you: none of this runs beside it.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

How the earlier categories did it: `cargo xtask tbl2` and `xtask/src/tbl2/emit.rs` (TABLE-1's typed emitter: a binrw record per class, a version enum per class over `Tbl2Body`, one registry line each), the category modules (`#[resource]` version enums with `#[derive(FieldTable)]`), and `crates/ddon-schema/tests/tbl2.rs` for the tests' shape.

## The list

E3G's list (`docs/research/e3g/unread.md` on `e3g-classes`): 101 extensions, 13,704 files. Its counts and the census versions joined: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/explorer-next-2/b21_batches.txt`. rStageAdjoinList (`sal`) is STAGE-1's; leave it out.

## The packages, in order

1. **E3G-REDO-1: the framed tables and rLayoutGroupParamList (7,316 files).**
   - Port the paused branch's framed-table generator (`xtask/src/tbl2/framed.rs`, `interpret/framed.rs`, `tests_framed.rs`) onto TABLE-1's typed emitter: a magic, a version that is a variant (`#[brw(magic = Nu16)]` plus `Unknown`), then the class's typed records, one registry line each.
   - Its 19 classes, each one's season 2 version from VERSIONS-1: rQuestMarkerInfo (`qmi`, 1,086, QMI 1), rCharacterEdit (`edt`, 610, EDT 23), rSoundAreaInfo (`sar`, 596, 15), rNpcEditData (`ned`, 585, NED 3), rSituationMsgCtrl (`smc`, 577, SMC 2), rWeatherEffectParam (`wep`, 412, 3), rAISensor (`sn2`, 373, SNR2 1), rWeatherStageInfo (`wsi`, 299, WSI_ 7), rStageInfo (`sti`, 293, 81), rFieldAreaMarkerInfo (`fmi`, 191, FMI 1), rTutorialDialogMessage (`tdm`, 174, TDM 2), rPawnQuestTalk (`pqt`, 58, PQT 1), rDungeonMarker (`dmi`, 2, 1), rAreaInfo, rAreaInfoJointArea, rAreaInfoStage, rCycleQuestInfo, rLandInfo (1 file each, version 2) and rTutorialList (`tlt`, 1, 5): 5,262 files.
   - rLayoutGroupParamList (`gpl`, 2,054 files, version 64, `cmp eax, 40h` at 0x69bd58) as a `#[resource]` module, from the paused branch's `layout_group` facts.
2. **E3G-MODULES-1 (1,681 files):** rDeformWeightMap (`dwm`, 759, DWM 53), rGUI (`gui`, 484, u32 0x21f13), rNavigationMesh (`nav`, 438, NAV 33).
3. **E3G-MODULES-2 (1,581 files):** rGrass (`grs`, 429, 4048), rSoundReverb (`revr`, 354, 1), rDDOModelMontageEm (`dme`, 336, DME 2; its PS4 layout likely needs a pc32 crossing as rDDOModelMontage's does), rArchiveListArray (`ala`, 256, u32@0 11), rSwingModel (`swm`, 206, 3805).
4. **E3G-MODULES-3 (1,018 files, 12 classes):** rGrassWind (179), rVibration (165), rEmEffectTable (141), rEffect2D (92), rRigidBody (83), rEffectStrip (72), rSky (64; its version word is unmeasured: measure it first), rStarCatalog (64; weak citation), rCnsTinyChain (47), rOccluder (46), rCameraList (37), rSoundSubMixer (28).
5. **E3G-MODULES-4 (28 files, 17 classes):** rShopGoods (7), rActorLight, rBrowserFont, rFreeF32Tbl, rOmParam, rPlPartsInfo (2 each), rAbilityList, rEquipPartsInfo, rSoundEQ, rJobTutorialQuestList, rLanguageResIDConverter, rMagicCommandList, rAIPawnAutoMotionTbl, rSoundBossBgm, rSoundCurveSet, rSoundDirectionalSet, rTutorialQuestGroup (1 each). rEmEffectTable, rShopGoods, rActorLight and rOmParam carry `TBL` and a `getDataVersion`: try the rTbl2 generator on them before a module. rMagicCommandList and rAIPawnAutoMotionTbl check no version: a struct `#[resource]` without `season2`.

For each class: facts from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`), DWARF's member declarations and the client docs' class pages (`D:/ddon-data-s2/docs/reference/resource-classes/`), read only; never a guessed width: a part with no source stays bytes and is named. Each class's version is its census word as a variant plus `Unknown`.

Left for later, not here: the 34 extensions where the generator stops on a construct (1,621 files), and the six extensions with no class in the DTI table (159 files; VERSIONS-1 names `5362a636` rPartsCtrlTable and `2ea55f30` rPlayerExpTable).

## Files

New modules under `crates/ddon-schema/src/` (one per class or family), `crates/ddon-schema/src/tbl2/classes.rs` (regenerated), `xtask/src/tbl2/**` (the framed port), `crates/ddon-schema/src/lib.rs` and `catalog.rs` (module and registry lines), new `crates/ddon-schema/tests/*.rs`, `crates/ddon-cli/tests/conformance.rs` (`CLASSES`, `VERSIONED`), `crates/ddon-explorer/src/dti_table.rs` only through `cargo xtask dti`.

## Gates

Per package: `cargo xtask check`; `cargo xtask tbl2 --source D:/ddon-data-s2 --check`; conformance before and after (release), counts identical or higher and each new class's files all read and written back; `docs-check --docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` before and after, its new classes' disagreements listed.

## Done

Per package: the classes now read with their file counts and version statuses, what stays bytes or refused with its reason, conformance and docs-check before and after, `cargo xtask check` passing, signed commits, and a final message with what is left of the list.
