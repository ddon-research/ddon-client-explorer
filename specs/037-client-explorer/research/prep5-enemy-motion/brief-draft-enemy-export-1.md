Slots: none.

# Brief: plan-ENEMY-EXPORT-1: `enemy export <id>`: an enemy's model, montage, materials and textures as one glTF, with its dependency tree and what it did not apply (037 B75)

Role: implementer, plan-ENEMY-EXPORT-1. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none for you. Two rules wait for evidence (PREP5-ENEMY-MOTION gaps): G2 (ENEMY-MONTAGE-EVIDENCE-1: which montage a spawned enemy shows) and G3 (ENEMY-MODEL-EVIDENCE-1: which data names an enemy's model). Without G3 this package does not start; without G2 the default montage is written as an inference (below).

Usage: the user wants enemies exported as the game draws them, every export resolving its own dependency tree and warning when incomplete (2026-12-02). ENEMY-RENDER-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-render-research-1/report.md` §1, §2, §5 row 3) traced two enemies by hand.

## Where you work

The enemy lane's worktree, by reuse, after ENEMY-MONTAGE-1, RESOLVE-1 and MODEL-EFFECT-PATH-1 have merged: from `D:/ddon-client-explorer-wt/enemy-1`, `git switch -c enemy-export-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/enemy-1`. Scratch and samples only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/enemy-export-1/` and `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/enemy-rust/`. Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding (the CLI composes; the domain reads no file; comments as the code is now; tests in `tests/`, rstest tables, a fake folder of synthetic archives; no Python; no `unwrap`). Gate: `cargo xtask check`, then conformance (release, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`).

## What exists (by the time you start)

- `model export` with MODEL-IBM-1 (main 79c2df6): IBMs without the position scale, biased S8N normals, metallic 0, alpha MASK/BLEND from the material, shadow and lower-LOD primitives hidden; MODEL-EFFECT-PATH-1: the effect file from either client-folder form, the alpha rule (blend wins; GREATER cutoff `(ref + 1) / 255`), PC SCMP3N normals.
- RESOLVE-1 (`ddon_client::deps`, `ddon_client_fs::resolve`): `ResourceKey`, `Edge`, `DependencyTree`, `Status` (`Resolved`, `Missing(RunTimeOnly | Absent | Unreadable)`, `NotApplied`), the `missing` / `not-applied` / `completeness` lines and `--strict`, `--strict-applied`.
- ENEMY-MONTAGE-1: `MontageEm::{parts, montages, montage, visible(MontageBits)}`, `montage_bits(&BitTable)`.
- PARTS-DISPLAY-1's `PartBits`; the rTbl2 readers for `.btb`, `.eroSmall_info`, `.eroSuper_info`.

## The facts

- **Ids and archives:** an enemy id is `EM%06X`'s archive `rom/EM/EM<id>.arc` with its loose folder beside it (372 ids; measured: ENEMY-RENDER-RESEARCH-1 §5, row 3). "Infected" is its own id (the Infected Hobgoblin 0x010160, `EM_EROSION_HOB_GOBLIN`, not a mode of 0x010110): no `--state` and no name rule (§3).
- **A variant may carry another id's model:** `EM010161` holds `obj/em/em010160/model/em010160.mod` and its own `obj/em/em010161/model/em010161.dme` and `params/montageBit.btb` (bit data 1024 = 1 << 10; measured: §1). Which file names the model is G3's answer; the export follows it and never picks a `.mod` by its path's digits.
- **What the game draws:** all parts off, then each montage in the bit data turned on (`cpStatusChange::applyMontagePartsDisp`, see ENEMY-MONTAGE-1); the montage a spawn adds by `applyMontageFirstSet` is G2's. **Until G2:** montage 0 plus `montageBit.btb`'s montages, written in the sidecar as `{"montage": 0, "source": "inferred-default", "until": "cpEmMontageCtrl::setEmMontage and the caller of cpStatusChange::applyMontageFirstSet are read"}` and as a `warning` line on stderr, never silently. `--montage N` (repeatable) replaces the set, `source: "argument"`.
- **The two enemies** (measured: §1, §2): 0x010160: 25 joints, 101 primitives, parts 0–19 body and equipment, 21–35 growths, 100–102 weapons, 14 materials, 20 own textures plus `obj/textures/obj_b_BM` and the run-time `scr/sky/DDCube0_CM`; montage 0 + part 100 is the game-like look (§2, `goblin-montage.png`); 1.69 m tall in a T-pose, bone heads up to 1.53 m. 0x021003 (the Phantasmic Great Dragon): 196 joints, 55 primitives, one part and one montage, 6 materials, 19 textures; mesh ±29.79 m wide against bones at ±29.37 m (a 59.6 m wingspan); centimetre units.
- **Erosion:** `mScaleActiveRate` 1.14 is B76's (`--erosion active`), not this package's: list `.eroSmall_info` as `NotApplied`.

## Do

1. **Measure first:** the resolver alone over the 372 ids (no merge): ids whose model, materials, textures, montage and bit tables all resolve; each missing class and reason; the ids whose archive's model belongs to another id (G3's rule).
2. **`enemy export <id> [--montage N]… [--client <rom>] --out <.gltf|.glb> [--strict] [--strict-applied]`** in a new `crates/ddon-cli/src/enemy.rs` (and `enemy/`): id → archive → model (G3) → its `.mrl`, textures, `.dme`, `montageBit.btb`, through RESOLVE-1's walk; the model exported through `model export`'s domain with only `visible`'s parts drawn (the rest deleted, never hidden in the scene); LOD0.
3. **The report:** RESOLVE-1's lines and a sidecar `<name>.ddon-enemy.json`: the id, archive, model and how it was chosen, the montages with their source, each warning; `NotApplied` for the motion lists (until MOTION-GLTF-1 merges; then `--motions` adds them as animations through its domain, the dragon's `em021003_co` first), the collisions (`.col`, `_atk.col`, `.atk`), the effects (`.efl`, `.epv`), the erosion table and the material animations (B76); `RunTimeOnly` for `DDCube0_CM`.
4. **Conformance** (`crates/ddon-cli/tests/conformance/enemy.rs`, ENEMY-MONTAGE-1's family): 0x010160 and 0x021003 exported to a temp dir; each document validates as `model_gltf.rs`'s check does; the drawn parts per montage; each bounding box against the research's (the goblin's height 1.69 m within 1 cm in the bind pose; the dragon's half-width 29.79 m within 1 cm); the warnings counted.
5. **Tests** (`crates/ddon-cli/tests/enemy.rs`, a fake folder of synthetic archives): rstest rows: an id with its own model; a variant whose model is another id's; no `.dme` (all parts drawn, a warning); `--montage` given; montage bits 0 and several; a missing texture (`--strict` exit); an unknown id (refused by name).
6. **The Blender sample (not the acceptance):** both exports under `target/explorer-samples/enemy-rust/`, opened in Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b --factory-startup`) with the research's `research/scripts/enemy-render-research-1/blender_views.py`: front, side and three-quarter renders beside the research's `goblin-montage.png` and `dragon.png`; the bounds lines in the log. The user sees the sample only after this check.

## Files

New `crates/ddon-cli/src/enemy.rs` (and `enemy/`), `crates/ddon-cli/src/lib.rs` (the `Enemy` subcommand line), new `crates/ddon-cli/tests/enemy.rs`, `crates/ddon-cli/tests/conformance/enemy.rs` (its lines after ENEMY-MONTAGE-1's), the README's `enemy` row. Not `crates/ddon-cli/src/model*` and not `crates/ddon-client-fs/src/resolve.rs`: a missing entry point there is named in the handoff for its owner.

## Never

- A model, montage or state chosen by a name or a path's digits.
- A default without its warning.

## Done

- Step 1's counts.
- **0x010160 and 0x021003** export with exit 0 under `--strict` (run-time-only nodes allowed), validate, and pass step 4's box checks; the sidecar names every inferred choice.
- The Blender sample's command, renders and log.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.

## The ELF's rules: ENEMY-EVIDENCE-1 (037 B118, done 2026-12-02; added by the coordinator, replaces the inferred rules above)

Report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-evidence-1/report.md` Part 2 and §8-§9. The model is never taken from the id's digits:

1. **Model and resources** (`uEnemy::registResource` 0x8f6940): `tag = jamcrc("EM%06X" % id)` (uppercase hex); the file `ala/%02x` of `tag & 0x7f`; the Tag by `mTagId`; for each wanted name (`RES_ID_MODEL`, `RES_ID_MATERIAL_CHANGE`, `RES_ID_MONTAGE`, `RES_ID_BIT_MONTAGE`, `RES_ID_STATUS_CHANGE`, ...) the node by `jamcrc(name)`, then the entry of the Tag's `ArcPath` archive whose `ResourceId == node.ResId` (`DTI id << 32 | jamcrc(path)`, 84,624 of 84,624 entries). A node absent → the resource absent (a warning); a ResId not in the archive → fail that resource. `RES_ID_MATERIAL_CHANGE`'s `.mrl` replaces the model's materials. Census (PC 02030004): 374 of 374 tags, 318 models resolve, 191 of them another id's path; 0 missing.
2. **Human enemies** (no `RES_ID_MODEL`: 0x011000-0x011076, 56 ids): refuse the model with a diagnostic naming the equipment-preset route.
3. **Default montage bits:** `bits = 1 << (N % 5)`, N = `--montage N` (default 0; the real one is run-time: the server's `m_ucMontageFixNo`, or `mMontageRandom + cpLayout::mSetNo`, then `% 5`; a warning naming N). Then each `.est` entry (through `RES_ID_STATUS_CHANGE`) with `mChangeStatus == 10` in group 0/0 with Type 11 (TYPE_FRAME) and wait 0, or Type 13 (TYPE_SETUP), applies `montageBit[mSelectNo]`: the command is the entry's `mBitContrlCommand` unless it is 4 or -1, then the record's `mCommandType`; 0 SET, 1 OR, 2 CUT (`&= ~`), 3 AND, 4 nothing. 0x010161 with N = 0 → bits {0, 10} of `em010161.dme` on `em010160.mod`.
4. **Colour** with N: montage `N % firstset_max` (`applyMontageFirstSet` 0x65f680: max is 1 + the consecutive non-null `mindex[1..4]` when N < 5), falling back to 0.
5. **Warnings the export prints** (Part 3, unread run-time state): the spawn montage; the `.est` group machinery beyond group 0/0; `mMontageBitProg`/`Mask` (assumed 0); eyelids montage 70; `seqPartsOff` and the per-part hides; the colour skip test; the area flags; the `.ala` facts measured on PC 02030004 only.
6. This lifts the G2/G3 dependencies: the package now waits only for ENEMY-MONTAGE-1, RESOLVE-1 (B107) and MODEL-EFFECT-PATH-1.
