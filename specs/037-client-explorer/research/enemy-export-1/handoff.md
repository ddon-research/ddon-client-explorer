# plan-ENEMY-EXPORT-1 (037 B75): handoff

Implementer, 2026-12-04, 13:10 to about 14:45 (WEST, by `date`). Lane `D:/ddon-client-explorer-wt/model-vertex-1`, branch `enemy-export-1`: `ba64dca` (the feature) and `bb44ce7` (main ee70e6b merged in, one conflict in `ddon-client/src/lib.rs`'s module list). Both commits are signed. Nothing was pushed.

## Result

- **`enemy export <id> [--montage <n>] [--client <dir>] [--strict | --strict-applied] --out <dir>`** works from the client alone. `enemy export 0x010100` on `D:/DDON_02030004/nativePC/rom`: exit 0 in 20 s (38 s on the first, cold run). Output (`enemy-export-010100.txt`):
  - montages `[0, 10]`;
  - the model `em010100` draws parts `{0, 1, 4, 5, 6, 7, 100}`;
  - 4 motion lists as 140 animations (`_co` 57, `_dm` 43, `_np` 29, `_at` 11);
  - `completeness 24 resolved, 1 missing (1 run-time only), 38 not applied`.
- **Blender 5.3 headless** (`blender_enemy.py`, which is LEO-LOOK-1's `blender_npc.py` plus an action count, a rest pose and a square frame): exit 0, import `FINISHED` (`blender-import.txt`):
  - 11 meshes of `em010100`, plus the one `Icosphere` the importer adds as a bone shape;
  - one armature of 25 joints, with 11 meshes skinned;
  - 140 actions;
  - bounds z from −1.0 to 167.2 cm. The research measured the goblin at 1.69 m.
- **Renders (EEVEE, rest pose):** `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-afa96f33b0e718a2a/target/scratch/enemy-export-1/em010100-front.png`, `-left.png` and `-back.png`. The goblin is recognisable: skin, collar, belt armour, loincloth, the bracer on its right forearm and the spiked club (part 100) in its right hand. The head is tilted back in the bind pose.
- **`npc export 5` is unchanged.** Explorer main c032f5d and this branch, both release builds on the same client, give 356 of 356 identical stdout lines and every written file identical (`diff -rq`). The branch run took 102 s and main's 11 s; the branch ran beside the base build's linker and Blender.
- **Refusals on the real client:**
  - `0x011000`: `EM011000: tag 0xd3241236 names no RES_ID_MODEL in EM\EM011000: an enemy drawn through an equipment preset, which enemy export does not follow`;
  - `0x7fffff`: `EM7FFFFF: no enemy of this id: ala.arc: ala\6f.ala holds no tag 0xe34498ef`.

## The edges (each cites what names it)

| Edge | Named by |
|---|---|
| id → archive name `EM%06X` → tag (jamcrc) → list `ala\%02x` of `tag & 127` | `uEnemy::registResource`, `nEnemy::makeAltPath`, `rArchiveListArray::convTagId`, `convTargetTagtNo` (ENEMY-EVIDENCE-1 §8) |
| tag → archive (`mpArcPath`) and nodes | rArchiveListArray (`rArchiveListTag.h`) |
| node → resource type, by `mSearchId` = jamcrc of the type's name | `uEnemy::registResource`'s name table: `ddon_client::enemy::RESOURCE_NAMES`, 121 names, index 0 `RES_ID_MODEL` to 120 `RES_ID_EROSION_SUPER_INFO`. Read from the ELF's string run starting `RES_ID_MODEL RES_ID_MATERIAL_CHANGE RES_ID_MOTION_CO …`. Its indexes match the report's (0, 1, 34, 78, 79), and no node of em010100's tag is left without a name. |
| node → resource: the entry of the tag's archive whose resource id is `mResId` | `sResource::create_2` (§8). A node whose id is not in the tag's archive is a `missing` node. |
| model, material change, montage `.dme`, bit table `.btb`, status changes `.est`, motion lists `RES_ID_MOTION_*` (indexes 2 to 15) | the same table |
| parts drawn: bit `spawn % 5`, then each `.est` entry with `mChangeStatus` 10, group 0/0, frame check with no wait or setup check, applying `montageBit[mSelectNo]` | `cpStatusChange::applyMontageFirstSet`, `setChangeStatusBit`, `cBitCtrl::doBitCommand`, `applyMontagePartsDisp` (§4-§6, Part 2). It runs through ENEMY-MONTAGE-1's `MontageEm::visible`. |

**Run-time values, printed as `inferred` lines:**
- the spawn montage (`m_ucMontageFixNo`, or `mMontageRandom` + the layout's set number);
- the `.est` group machinery past group 0/0;
- `mMontageBitProg` taken as 0;
- the eyelids montage 70, not applied.

## What was built

- **`ddon-client`, new `enemy.rs`:**
  - `RESOURCE_NAMES` and the index constants;
  - `archive_name`, `tag`, `list_path`;
  - `resources(list, tag)`, giving each node with its type;
  - `spawn_bits(spawn, est, btb) -> SpawnBits { bits, applied, later }`;
  - `first_set(montage, spawn)`, as `applyMontageFirstSet` picks it.
- **`ddon-client`, `deps::Edge`:** gains `ArchiveList` (`archive list`) and `ListNode { name }` (the type's name).
- **`ddon-cli`, new `enemy.rs`:** the command. The model is exported through `model::client::export` into `<out>/<stem>/`, so it imports alone. The scene goes through `scene::assemble` (one `Skeleton` part with its drawn parts) and then through `motion::export` on the scene, giving `<out>/em<id>.gltf`, `.bin` and `.gltf.ddon-motion.json`.
- **Shared rather than copied:**
  - `Found`, `fetch` and the client opening (`client::open`, `Opened::{reader, files}`) moved from `npc.rs` to `model/client.rs`;
  - `StrictArgs` (the `--strict` / `--strict-applied` flags) lives in `model/lookup.rs`;
  - `npc export` uses all of them, and its output is identical (above).
- **README:** the command's row.

## Rows (gates/001, under a second)

- `ddon-cli/tests/enemy.rs`, 6 rows over a fake client (an archive list, an enemy archive of a model, a `.dme`, a `.btb`, an `.est`):
  - the default montage draws its part;
  - a montage chosen draws its part;
  - a status change adds a montage;
  - an unknown id is refused by name;
  - a montage past the table is refused by name;
  - a tag with no model is refused.
- `ddon-client/tests/enemy.rs`, 18 rows: `spawn_bits` (7 and 1), `first_set` (7) and the archive and list names (3).
- `npc` 14 rows: unchanged and passing.
- Mutation check, run once and restored: the montage refusal's `>=` changed to `>` fails `a_montage_past_the_table_is_refused`.

## The mod route

Before: 12 of 24 (explorer main c032f5d).

- **Enemy, step 1 (export by the object's name, client alone): works.** It is one command by the enemy id, with the montage edge, the motions and the completeness line. 13 of 24.
- **Enemy, step 2 (opens in Blender): works, with one wall named.** The goblin imports with no error, with its montage's parts and its motions, and is recognisable. One look line is not applied and is not permanent: `not-applied RES_ID_MONTAGE the colour set 2 of montage 0 (applyCore's setColor)`.
  - **The wall:** `applyCore` writes the set's `specular` and `albedo` to cbuffer `0x7B2C216E` floats [40..42] and [1..3] (ENEMY-EVIDENCE-1 §1). Which effect-file constants those are is unread: the handle is not the jamcrc of `$Globals`, `CBMaterial` or `CBMaterialEx`.
  - Against the bar BODY-EDIT-1 used (only permanent look lines left), step 2 is a limit until that line goes. **So I count 13 of 24, and 14 once the colour set applies.**
  - The other look lines: 11 `tAlbedoBlendMap` lines read at the view-space normal (permanent) and the `DDCube0_CM` render target (permanent). There are also 36 `enemy export does not follow it` lines for the tag's other resources: collisions, AI, sound, effects, motion parameters.

## Gates (seconds)

| Gate | Result | Seconds |
|---|---|---|
| Rows `-p ddon-client -p ddon-cli --test enemy --test npc` | 6, 18 and 14 pass (`gates/001`) | under 1 (run) |
| clippy `-p ddon-cli -p ddon-client --all-targets -D warnings` | clean | |
| Explorer `xtask check` on bb44ce7 | exit 0; coverage ddon-cli 84.1%, ddon-client 91.0%, workspace 87.9% (`xtask-check.txt`) | 807 (lint 181, coverage 367) |
| `enemy export 0x010100` | exit 0 | 20 warm, 38 cold |
| `npc export 5`, main against branch | identical stdout (356 lines) and files | 11 (main), 102 (branch, beside other work) |
| Blender import and 3 renders | exit 0 | 7 to 21 |
| `conformance` | not run: no conformance row was added or changed | |

`git merge-tree --write-tree main HEAD` in the lane gives `44d49d80eb206f3b1972765944ac43d8a7d11315`, with no conflict (main ee70e6b).

## For the coordinator

- **Proposal (moves enemy step 2, 13 to 14 of 24): the `.dme` colour set.**
  - Read which constants cbuffer handle `0x7B2C216E` floats 1-3 and 40-42 are (`applyCore` 0x65f4ce-0x65f642, `getVector3F` handles 0x5B828801 and 0x5B801801).
  - Then apply `first_set`'s `modelColor` set through the model export's colours, as `.dmt`'s sets are.
  - A small package with an IDA step.
- B2076 (the `D_MOTION` half) is untouched. The goblin's lists carry 18 `D_MOTION` motions (7, 2, 6, 3), and they export as animations.
- The dragon 0x021003 was not run (not in this brief).
- **Leftovers:**
  - `target/scratch/enemy-export-1/` holds the exports, the renders, both `npc export 5` outputs, an extracted `ala.arc` and `main-src` (main's tree, for the base build);
  - the base binary `main-explorer.exe`;
  - the build target `target/explorer-target` in this worktree.
