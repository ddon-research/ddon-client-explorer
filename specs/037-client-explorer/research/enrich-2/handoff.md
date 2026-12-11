# Handoff: plan-ENRICH-2 (037 B2127)

State: done. Rows 4, 5 and 7 of ENRICH-RESEARCH-1's ranked list were each looked up or left out with a reason.

## The count

Fields enriched, of the 4,970 field rows:

| Where | Fields enriched |
|---|---:|
| main ee70e6b (ENRICH-1), before | 57 |
| this branch | **101** (+44) |

The brief allowed up to 61 more. 44 were named, and 17 were left out because their values are not the key their names suggest (below).

| Kind | Rows named | Lookup (class, table or GMD key) |
|---|---:|---|
| item | 8 of 10 | rItemList (`base/etc/itemlist.ipa`) `mItemId` → `mNameId`, a message of `ui/gui_cmn/ui/00_message/common/item_name.gmd`. The same message of `ui/item_info/ui/00_message/common/item_info.gmd` is the `description`. |
| npc | 5 of 5 | rNpcLedgerList (`npc/npc_common/etc/npc/npc.nll`) `mNpcId` → `mNameId`, a message of `npc/npc_common/ui/00_message/npc/npc_name.gmd` |
| enemy | 3 | rEnemyGroup (`game_common/param/enemy_group.emg`): the group whose `mEmList` holds the id, its `mMsgIndex` in `ui/gui_cmn/ui/00_message/enemy/enemy_name.gmd` |
| enemy_group | 2 | The same table by `mEnemyGroupId` |
| named_enemy | 1 | `ui/gui_cmn/ui/00_message/named/named_param.gmd`, key `namedparam_<id>` |
| job | 6 of 6 | `ui/gui_cmn/ui/00_message/common/job_name.gmd`, message `<id>` (keyed `JOB_NAME_<id>`) |
| area | 9 | `ui/gui_cmn/ui/00_message/common/area_list.gmd`, key `AREA_NAME_<id>` |
| stage_area | 1 | rAreaInfoStage (`game_common/scr/area_stage_list.ars`) stage → `mAreaId`, then as area. It covers rLayoutGroupParamList `cGroupParam::cID::mLayoutID.mArea`, which holds the stage number (100 in st0100's `.gpl`). |
| field_area | 3 | rFieldAreaList (`game_common/etc/FieldArea/field_area_list.fal`) `mFieldAreaId` → `mGmdIdx`, a message of `game_common/ui/00_message/common/field_area_name.gmd` |
| spot | 4 of 5 | `ui/gui_cmn/ui/00_message/common/spot_name.gmd`, key `SPOT_NAME_<id>` |
| land | 2 of 2 | `ui/gui_cmn/ui/00_message/common/land_name.gmd`, message `<id> − 1` |
| skill | 0 of 10 | (left out, below) |

The area, stage_area and field_area rows together are 13 of row 5's 17 area rows.

**Left out (17 rows)**, each because its values are not the key its name suggests. The evidence is `out/field-values.txt`: the distinct values in one file per class, 12 stage `.sar` files and 400 `.ned` files.
- `cSetInfoOmWarp::mSpotId` (rLayout): a `cBitSet` of words, like ENRICH-1's `mStageNo` and `mQuestNo`.
- `rStageMap` `cStageMap::cParam::mAreaNo`, `rStageCustomParts` and `rStageCustomPartsEx` `Info::mAreaNo`: 0 to 23, counting a stage's own areas from 0. The area ids run from 1 to 17.
- `rSoundAreaInfo::mAreaNo`: 0 in every st0100 and st0101 file, and -1 in pd000.
- `rSoundOptData::mItem`: 0 to 5. `rNpcEditData::mItem`: 0 to 13 over 400 files. The first item id is 34.
- The skill members:
  - `cAIPawnSkillParamNode::mNormalSkillId` holds 1 or 255.
  - `rAcquirement::cNormalSkillData::mSkillNo` holds 0 to 3, a level; the record's `mMsgIndex` is the name's index.
  - `cHumanEnemyCustomSkill::mCustomSkill0`–`3` and `cNpcCustomSkill::mCustomSkill1`–`4` hold 0 to 12 and 255.
  - The skill GMDs key their names by skill numbers 4 to 164 (normal) and 8 to 150 (custom). No number is shared between jobs (`out/skills.txt`), but the members hold job-local indices, and the custom-skill records name no job.

**A new rule:** an entry whose message is empty names nothing (commit 4ec703f).
- The ledger lists NPC 0, which means no NPC, with `mNameId` 551, an empty message.
- 1,524 rMsgSet speakers in the subset pointed to it. They now go to `unnamed npc 0`.

## Where the code is

- Lane `D:/ddon-client-explorer-wt/montage-1`, branch `enrich-2`, every commit signed, nothing pushed:
  - f576788: the feature (enrich.rs, rows, docs, the 298 schemas);
  - 4ec703f: empty messages name nothing;
  - 30fd856: merge of main 7e043b0, clean.
- **The tip holds main:** `git merge-tree --write-tree main HEAD` gives `102481ef…`, the tip's own tree.
- I built with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a4f4140d4e8f7ed23/target/explorer-target`.

## What changed

- **`NameKind`** gains item, npc, enemy, enemy_group, named_enemy, job, area, stage_area, field_area, spot and land. Each variant's doc names its table and file.
- **`Named`** gains two optional fields: `key`, the GMD key the name was found by, and `description` (an item's `item_info.gmd` message). Both are left out when absent, and the schemas were regenerated.
- **`Enricher`:**
  - **The tables:** one private `Table` enum (stages, items, npcs, enemies, enemy groups, area stages, field areas) gives each table's file and its `(value, number)` pairs. They share a single cache keyed by table, where the first pair wins.
  - **The message files:** their cache now holds each file's keys as well. A name is found `At::Index` or `At::Key`.
  - **ENRICH-1's parts** stay as they were: the walk, the section, the translation and the report.
- **`RULES`:** 57 + 44 rules. The doc comment lists each member left out, with its reason.
- **Docs:** the `export` doc comments and the README's `export` line now name the new kinds.

## Rows

`crates/ddon-client/tests/enrich.rs`, 40 rows (15 before):
- **`each_kind_is_named_by_its_table`, 20 rows:**
  - one known value per kind: item with its description, NPC, enemy by group, enemy group, named enemy by key, job, area by key, a stage's area, field area, spot by key, land at id − 1;
  - one unnamed value per kind: item not listed, an NPC with an empty name, an NPC not listed, an enemy in no group, a named enemy without a key, a job past the messages, an area without a key, a stage in no area, land 0.
- **`a_member_whose_values_are_not_keys_is_left_alone`, 5 rows:** rSoundOptData `item`, rNpcEditData `item`, rStageMap `area_no`, an NPC custom skill, cSetInfoOmWarp `spot_id`.
- **Plain export unchanged:** the existing `ddon-cli` row (`without --enrich, no section`) passes, and the subset comparison below shows it on real files.

## Measurements (ENRICH-1's subset)

The subset is `rom/base`, `rom/game_common`, `rom/quest` and `rom/stage/st0100/lot`, with `--translation D:/DDON-translation/gmd.csv`. It holds 9,471 documents; exit 1 comes from the 4 duplicate-output findings ENRICH-1 recorded.

- **Values named:** `enriched` was 2,270 on main's build and is 23,415 on the branch.

  | Kind | Values named |
  |---|---:|
  | item | 13,489 |
  | npc | 6,047 |
  | stage | 2,236 |
  | enemy | 367 |
  | area | 363 |
  | enemy_group | 292 |
  | job | 257 |
  | field_area | 180 |
  | spot | 142 |
  | quest | 34 |
  | land | 8 |

  The per-field counts are in `out/names-subset.txt` and the report lines in `out/report-subset.txt`.
- **Unnamed** (values / occurrences):
  - npc 0: 1 / 1,524 (the empty message);
  - quest 0: 1 / 383;
  - spot: 49 / 49 (stage_to_spot ids 739–798 that `spot_name.gmd` has no key for);
  - stage: 8 / 13;
  - job 255: 1 / 7;
  - area 0: 1 / 3.
- **The verification set:** the subset holds no file of rNpcLedgerList, rAreaMasterSpot*, rLayoutGroupParamList, rStartPosArea or rWarpLocation. So I enriched one file per class besides it, the 39 files in `scripts/verify_files.txt` (3.5 MB). 43 of the 44 new rules named values there or in the subset (`out/names-verify.txt`, `out/report-verify.txt`).
  - The rule that named nothing is rLayout `cSetInfoOmCtrl::mKeyItemNo`, which has no value in st0100's layouts.
  - The kinds the subset lacks, with their counts there: named_enemy 92, stage_area 488 and NPC by ledger 700.
- **Plain output unchanged:**
  - main ee70e6b's release CLI and the branch's wrote 9,599 files each, and all 9,599 are byte-identical. Their reports are also identical.
  - Checked twice: with the f576788 build (out-plain) and the 4ec703f build (out-plain2).
- **Wall time** under load:

  | Export | ms |
  |---|---|
  | plain, branch | 3,520 and 3,635 |
  | plain, main | 7,361 |
  | enriched, branch | 5,245 and 5,368 |
  | enriched, main | 4,986 |

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Rows: `cargo test -p ddon-client --test enrich` | 40 passed | 0.01 once built |
| `cargo test -p ddon-cli --test enrich` | 9 passed | 0.02 |
| clippy on ddon-client and ddon-cli, `--all-targets -D warnings` | clean | |
| The xtask's `check` (`cargo run --target-dir …/xtask -p xtask -- check`) on the tip 30fd856 | ok | 726 |
| `check`'s steps | schemas 0.8, lint 70.8, deny 2.0, coverage 428.9 | |
| `check`'s coverage | workspace 88.2%, ddon-client 90.9%, ddon-cli 84.7% | |
| Subset exports, plain and enriched | as above | 3.5 to 7.4 |
| The release builds (a cold LTO build each) | built | 610 to 670 each |

The second rule (4ec703f) changed only `name()` and its rows. Its rows and clippy passed before the merge, and `check` ran after it.

## Next package

1. **Row 6, message text for index fields** (31 rows, 4–6 h). It needs a table of GMD paths per class. The `At::Index` lookup and the message-file cache are in place, and a rule needs its file.
   - Example: `rAcquirement::cNormalSkillData::mMsgIndex` into `normal_skill_name_<job>.gmd`, where the job comes from the file's name.
   - This also brings back the skill names that row 7 could not name by number.
2. **Row 8, DWARF-typed enums:** 5 rows, 1 h, then up to 44 rows with the link proved from reader code, 6–10 h.

## Notes for the coordinator to clear

- **Under the agent worktree's `target/scratch/enrich-2/`:**
  - the exports `out-base`, `out-base-enrich`, `out-plain`, `out-plain2` and `out-enrich` (9,471 documents each, about 230 MiB each);
  - `out-verify`, `verify-plain`, `verify-plain2`, `verify-plain3` and `tables` (a few MB);
  - three release CLIs in `bin/` (85 MB each).
- The build is in `target/explorer-target`.
- `verify-plain3`'s export reported 231 duplicate-output findings, because 400 `.ned` files share names. The values script reads what was written, and the finding does not touch the conclusion.
