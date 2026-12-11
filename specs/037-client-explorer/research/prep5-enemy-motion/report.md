
# PREP5-ENEMY-MOTION: implementer briefs for the motion lane and the enemy lane (037 B46, B74, B75, B77, B78)

I worked read-only. The base is explorer main 79c2df6, where MODEL-IBM-1 is merged, plus two branches:
- `parts-display-1` (e686116, one commit) adds `montage/parts.rs`, `parts_info.rs`, `parts_display.rs` and the conformance module `parts.rs`.
- `arc-manifest-1` has no commit yet. Its worktree `arc-1` changes `container/**`, `extract.rs`, `pack.rs`, `pack/` and `modding.rs`.

Neither branch touches a file that the five packages below own. The five drafts were written; this report is saved from the handback because the Write tool refused a report file.

## 1. The order

| Package | Items | Globs (explorer) | Depends on | Beside MODEL-EFFECT-PATH-1 |
|---|---|---|---|---|
| MOTION-CODEC-1 | B77 | new `crates/ddon-client/src/motion_list/{track,codec}.rs`; `motion_list.rs` (mod lines, one accessor); new `crates/ddon-client/tests/{motion_codec.rs,motion_builder/}`; `crates/ddon-cli/tests/conformance/motion.rs` | main | **yes** |
| MOTION-POSE-1 | B78 | new `crates/ddon-client/src/pose.rs`, `pose/{root,ik}.rs`; `lib.rs` (one line); `Cargo.toml`, `crates/ddon-client/Cargo.toml`, `Cargo.lock` (glam); new `crates/ddon-client/tests/pose.rs`; new `crates/ddon-cli/tests/conformance/pose.rs` + its `families!` line | MOTION-CODEC-1; G1, for the pinned rows only | **yes** (after CODEC-1) |
| MOTION-GLTF-1 | B46 | new `crates/ddon-cli/src/motion.rs`, `motion/{export,import,sidecar}.rs`; `crates/ddon-cli/src/lib.rs` (subcommand line); new `crates/ddon-cli/tests/motion.rs`; `conformance/motion.rs`; README rows | MOTION-CODEC-1, MOTION-POSE-1; reads `model/**` (core lane) but never edits it | **yes** (after POSE-1) |
| ENEMY-MONTAGE-1 | B74, plus the `.dme` item from B96 PC32-TABLES-1's draft | new `crates/ddon-client/src/montage_em.rs`; `pc32/montage.rs` (the DME `Format`); `montage/parts.rs` (only to move the shared per-part test down, after G2); `lib.rs`, `catalog.rs` (lines); new `crates/ddon-client/tests/montage_em.rs`; new `crates/ddon-cli/tests/conformance/enemy.rs` + its `families!` line | PARTS-DISPLAY-1 merged (its `Part`, `PartBits`); G2, for step 4 only | **yes** |
| ENEMY-EXPORT-1 | B75 | new `crates/ddon-cli/src/enemy.rs` (+ `enemy/`); `crates/ddon-cli/src/lib.rs` (subcommand line); new `crates/ddon-cli/tests/enemy.rs`; `conformance/enemy.rs` (after B74's lines); README row | ENEMY-MONTAGE-1; RESOLVE-1 (B107, which comes after TEXTURE-RESOLVE-1 B59, the core lane's); MODEL-EFFECT-PATH-1 (its alpha rule decides the goblin's cutouts); G3 (the model rule); G2 (without it the default montage is an inference with a warning); MOTION-GLTF-1, optional (`--motions`) | **no**: waits for the core lane's RESOLVE-1 |

**Two lanes:**
- **Motion lane** (worktree `motion-1`): MOTION-CODEC-1, then MOTION-POSE-1, then MOTION-GLTF-1, in one worktree reused across the three. It is disjoint from:
  - the core lane;
  - the montage lane (PARTS-DISPLAY-1, MONTAGE-COLOR-1);
  - the readers (STAGE-READERS-1, NAV-READ-1, FONT-READ-1, GUI-READ-1, VERIFY-UNREAD-1, LAYOUT-CHECK-1, MATERIAL-STATES-1);
  - TEXTURE-IMPORT-1.
- **Enemy lane** (worktree `enemy-1`): ENEMY-MONTAGE-1 now, beside the core lane; ENEMY-EXPORT-1 once RESOLVE-1 has merged.

**Shared lines.** These are append-only registry lines that the coordinator resolves at merge:
- `crates/ddon-client/src/{lib,catalog}.rs`: B74 and B78, and also STAGE-READERS-1, NAV-READ-1, FONT-READ-1, GUI-READ-1, EDIT-DATA-1 and ITEMLIST-1.
- `conformance/main.rs`'s `families!`: B74 and B78, and most reader packages.
- `crates/ddon-cli/src/lib.rs`'s `Command` enum: B46 and B75, and also NPC-EXPORT-1, COLLISION-GLTF-1 and STAGE-RESOLVE-1.
- `Cargo.toml` and `Cargo.lock`: B78's glam; TEXTURE-IMPORT-1 and ARC-MANIFEST-1 change them too.

**One real overlap: `.dme`.** Both B74 and PC32-TABLES-1's draft (`research/prep4-readers/brief-draft-pc32-tables-1.md`, item 2) name it. The B74 draft takes it, so that draft's item 2 should be removed before it is briefed. This is a coordinator edit.

## 2. The drafts

All five are under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep5-enemy-motion/`:
- `brief-draft-motion-codec-1.md`
- `brief-draft-motion-pose-1.md`
- `brief-draft-motion-gltf-1.md`
- `brief-draft-enemy-montage-1.md`
- `brief-draft-enemy-export-1.md`

Each follows the shape of `research/briefs/parts-display-1.md`: where you work, the evidence quoted, a measurement first, case tables, files, never, and done as a Rust check on named files with counts. In each, the Blender headless run is only the sample's check.

What the drafts quote:
- the codec table with key sizes, bit layouts, the −8 bias and the scales;
- the sampling rule (`nMotion::calcMotionKey`);
- the encoding rule;
- the IK spec from the IK evidence report §5;
- the root-motion modes with the start-frame seed;
- the `.dme` layout;
- the enemy montage leads from the bundle.

How acceptance is set:
- **B77:** all 1,818 `.lmt` files; 1,414,355 keyed tracks; 100% of raw keys back on re-encode, per codec; `verify` stays at 1,818/1,818.
- **B75:** 0x010160 and 0x021003 export, validate and pass box checks.

Inferred rules are sidecar warnings, never silent defaults: B75's default montage (until `cpEmMontageCtrl::setEmMontage` is read) and its model choice (until G3).

## 3. The first two

1. **MOTION-CODEC-1.** It has no dependency and no missing evidence.
   - Worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/motion-1 -b motion-codec-1 main`
   - Target: `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/motion-1`
2. **ENEMY-MONTAGE-1.**
   - Worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/enemy-1 -b enemy-montage-1 main`, after PARTS-DISPLAY-1 merges. If it has not merged yet, branch from main and rebase before step 4.
   - Target: `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/enemy-1`
   - Its reader steps (1–3, 5) need no evidence. Start G2 (an `-ida` researcher) at the same time so that step 4 has its rule.

MOTION-POSE-1 has to wait for CODEC-1's API, and ENEMY-EXPORT-1 for RESOLVE-1.

## 4. Gaps (research questions)

**G1: IK reference rows.** No IDA; about 30 minutes.
- `compare_ik.out` holds only the maximum per chain. So no Rust check can test B78's "reproduces `game_solve` to 0.001 cm / 0.01°".
- Extend `research/scripts/motion-ik-evidence-1/compare_ik.py` to write `game_solve_rows.json` with:
  - motions 0, 2, 161 and 193;
  - chains 6, 10, 14 and 18;
  - the first, middle and last frame;
  - the mid joint's model-space position and the root's world quaternion.
- MOTION-POSE-1 pins these rows. Until they exist, its invariants are the acceptance.

**G2: ENEMY-MONTAGE-EVIDENCE-1.** IDA, the `-ida` variant; 45 minutes. Read:
- `rDDOModelMontageEm::applyCore` (0x65f210–0x65f671): the per-part test, `PARTS_DISP` and `setColor`;
- `applyMontage` (0x65f1b0): whether it takes `mindex[no % montage_max]` with a fallback;
- `applyMontageFirstSet` (0x65f680): its `max`;
- `cpEmMontageCtrl::setEmMontage` (0x180860);
- the callers of `cpStatusChange::applyMontageFirstSet` (0x53bc70), to learn which montage a spawn passes;
- which `cBitTable` record `cBitCtrl::getBitData` returns for `montageBit.btb`.

Also confirm that `cpStatusChange::applyMontagePartsDisp` (0x53ba50, an approximate body in the bundle) clears all 512 part bits and then applies each montage in the 64-bit bit data with `PARTS_ON`, plus montage 70 when the eyelids flag is set.

**G3: ENEMY-MODEL-EVIDENCE-1.** IDA, the `-ida` variant; 45 minutes.
- Find which data or code names an enemy's rModel path from its id. The Fighter 0x010161's folder holds its own `obj/em/em010161/model/em010161.dme` and `params/montageBit.btb`; its model is `em010160.mod` (ENEMY-RENDER-RESEARCH-1 §1).
- Places to look: the `uEnemy`/`sEnemyManager` load path, a format string in the ELF, or a parameter file such as `.est`.
- Without this, ENEMY-EXPORT-1 would pick a model from the digits in a path, which the drafts forbid.

## 5. Corrections found while planning

- **The frame-sum claim:** B77 and the research's summary say the keyed tracks' key frames sum to `frame_num − 1`. The script that measured it accepted either `frame_num` or `frame_num − 1`: `lmt.py`'s `stats()` prints "key frame sum == frame_num or frame_num-1: 1414355 other: 0" (measured: `research/scripts/motion-codec-research-1/stats_all.out`). The CODEC-1 draft prints the two counts separately and accepts either; the split is that package's measurement.
- **The 1,414,355 count:** it is the sum of the keyed codecs' track counts, and it includes the 7,451 D_MOTION motions a second time (measured: `stats_all.out`).
- **Re-encode at 100%** was measured on Leo's 29 lists only (measured: `reencode_leo.out`), not on all 1,818. The draft makes the 1,818 the package's own measurement.
- **The erosion tables are already read** (rTbl2 `eroSmall_info` V4, `eroSuper_info` V4, `reg_info` V2 and `reg_ersion` V6 in `crates/ddon-client/src/tbl2/classes.rs`), and `rBitTable` reads `montageBit.btb`. So B74's "readers for the erosion tables" is now only a conformance count.
- **Two montage rules:** the research's "group = byte + 1" (inferred on 3 files) and the `.dmt` rule (bit `k & 31` of `group`) give different parts wherever a group has more than one bit. The ENEMY-MONTAGE-1 draft measures both on the data and lets G2 decide.
- **`motion export --model <.mod>`:** B46's text asks for it, but it needs `model export`'s entry, which lives in a core-lane file. The MOTION-GLTF-1 draft takes a glTF model for now. It names the one-line visibility change for the coordinator to place after the core lane merges. It also adds `--model none` (bare joint nodes, no IK bake) so all 1,818 files can be round-tripped byte for byte.
- **Missing joints:** the pose draft lists a track whose joint number the skeleton lacks, rather than refusing it. What the game does with an absent `mJointTable` entry has not been read.

## 6. Decisions for the user

None. Every inferred rule is a sidecar warning. The `.dme` ownership and the visibility change are placements for the coordinator.
