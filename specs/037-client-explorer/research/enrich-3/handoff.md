# Handoff: plan-ENRICH-3 (037 B2127)

State: done. Row 6 of ENRICH-RESEARCH-1's ranked list (message text for index fields) and row 8's
first part (the 5 fields DWARF types as enums) were each named or left out with a reason. The
lead number moves by 0.

## The count

Fields enriched, of the 4,970 field rows:

| Where | Fields enriched |
|---|---:|
| main 7214594 (ENRICH-2), before | 101 |
| this branch | **125** (+24) |

The brief allowed up to 36 (31 message rows and 5 enum rows). 24 were named: 19 of the 31
message rows and 5 of the 5 enum rows. 12 message rows were left out (below).

| Kind | Rows | Lookup (class, field, then the message file, GMD key or enum) |
|---|---:|---|
| message, fixed file | 12 | rItemList `mNameId` → `item_name.gmd`; rStageList `mMessageId` → `stage_list.gmd`; rFieldAreaList `mGmdIdx` → `field_area_name.gmd`; rNpcLedgerList `mNameId` → `npc_name.gmd` and `mClassNameId` → `npc/npc_common/ui/00_message/npc/npc_class_name.gmd`; rEnemyGroup `mMsgIndex` → `enemy_name.gmd`; rAchievement `mMessageIndex` → `ui/gui_cmn/ui/00_message/achievement/achievement_name.gmd`; rAcquirement-rAbilityData `mMsgNameIndex` → `ui/gui_cmn/ui/00_message/skill/ability_name.gmd` and `mMsgExpIndex` → `ui/uGUIJobMaster/ui/00_message/skill/ability_info.gmd` (the client's 7 copies of it have one SHA-256); rFurnitureGroup and rFurnitureLayout `mGmdIdx` → `MyRoom/ui/00_message/common/furniture_{group,layout}_name.gmd`; rTutorialList `mTitleGmdIdx` → `tutorial_guide/ui/00_message/tutorial_guide/tutorial_guide.gmd` |
| message, fixed file by key | 1 | rTutorialDialogMessage `mTitleGmdIdx` → `tutorial_guide.gmd`, key `TUTORIAL_<value>` |
| message, the file the document's own path names | 6 | rAcquirement-rNormalSkillData `mMsgIndex`: `normal_skill_data_<job>.nsd` → `ui/gui_cmn/ui/00_message/skill/normal_skill_name_<job>.gmd`; rAcquirement-rCustomSkillData `mMsgNameIndex`: `costom_skill_data_<job>.csd` → `custom_skill_name_<job>.gmd`; rMsgSet `cMsgData::mGmdIndex`: `<x>.mss` → `<x>.gmd`; rQuestTextData `mMsgGmdIdx`: `<q>/ui/00_param/quest_text/<n>.qtd` → `<q>/ui/00_message/quest_info/<n>.gmd`; rTutorialDialogMessage `cDialogPage::mTextGmdIdx`: `<g>/ui/00_param/tutorial_guide/tutorial_guide_<n>.tdm` → `<g>/ui/00_message/tutorial_guide/steps/tutorial_guide_step<n>.gmd`; rAreaMasterSpotData `mMessageId`: `<ui>/00_param/master/am_spot_<NN>.ams` → `<ui>/00_message/master/area<N>_spot_info.gmd` (no leading zero) |
| enum | 5 | rLayoutGroupParamList `mKillAreaType` → `cGroupParam::KILL_AREA_TYPE`; rGUIFont `mDynamicTextureFormat` → `nDraw::FORMAT_TYPE`; rStaminaDecTbl `mValueType`, `mCType`, `mExecuteType` → `nStamina::VALUE_TYPE`, `CONTINUATION_TYPE`, `UPDATE_TYPE` |

**Where each file comes from:** the fixed files are the ones the classes' records index (the
lead was ddon-extractor's deserializers: `GUIMessageLookupTable`, `AbilityDataDeserializer`,
`AchievementDeserializer`, `FurnitureGroupDeserializer`, `FurnitureLayoutDeserializer`,
`TutorialListDeserializer`, `TutorialDialogMessageDeserializer`); the per-file ones follow the
client's file naming, the same transforms as `NormalSkillDataDeserializer`,
`CustomSkillDataDeserializer`, `MsgSetDeserializer`, `QuestTextDataDeserializer`,
`TutorialDialogMessageDeserializer` and `ResourceMetadataLookupUtil.getSpotInfoMessage`. Each was
checked on the client: the names read as their records (skill 1's normal skills "Onslaught",
"Gouge"; custom skills "Blink Strike"; furniture "Table Type"; q00000015's texts "Return to
Yore", …), and the tutorial page and the spot text equal ddon-data-s2's extracted JSON for
`tutorial_guide_97.tdm` and `am_spot_17.ams`.

**The skill rows ENRICH-2 left out: 0 of the 10 are named.** Those members still hold a job's
skill indices and levels, not keys. A skill's name now comes from its own data record instead:
`cNormalSkillData::mMsgIndex` and `cCustomSkillData::mMsgNameIndex` (2 of the 19 rows above).

**Left out (12 message rows):**
- No reader and no file naming gives their message file: `cAIPawnAutoWordNode::mPersonalityMsgNos`,
  `rAcquirement::cSkillLevelData::mMsgExpIndex`, `nKeyConfigTextTable::cKeyText`'s
  `mDetailMsgId` and `mGroupMsgId`, `cKeyCustomParam::mGmdId`, `cTbl2ChatMacro::mHelpMsgId`,
  `rLocationData::Data::mMessageNo`, `rCycleQuestInfo`'s `mContentNameIdx` and
  `mSituationNameIdx`, and `rTutorialDialogMessage::mCategoryGmdIdx` (10).
- Not the key their names suggest:
  - `cMsgData::mMsgSerial` numbers a message within its set, not a message index;
  - `cAreaMasterRankData::mMsgGroupSerial` is a message group of an area master NPC's own `.mss`,
    and which NPC belongs to which area is a table no client file holds.
- All 12 are listed in `RULES`' doc comment.

## The enum table

- **The table:** `crates/ddon-client/src/enrich/enums.rs`, 95 lines, holding the 5 enums with
  their enumerators. Do not edit it by hand.
- **Its generator:** `cargo xtask enums --source <ddon-data-s2> [--check]`. It reads the C++
  headers of `recompilation/src` and finds each enum of its list (`xtask/src/enums.rs`'s `ENUMS`)
  by its qualified name. The scope comes from the namespaces, classes and structs around the
  enum.
- **What fails the generator:**
  - an enum that is missing;
  - an enumerator without its value;
  - an enum declared twice with different enumerators.
- **Its source:** ddon-data-s2 `e269c5f79`. Its `recompilation/src` is the reconstruction this
  repository writes from the DWARF of the season 2 PS4 ELF:
  - path `D:\research\DDON-binaries\IDA9.3\PS4_DDON_02020005_2016_12_21\DDOORBIS.elf`, 800,622,848 bytes;
  - SHA-256 `4236f598acc8f15893181455ed195e39dfa4dbfda4eeda8b56fcbd82312c63c0`.
- **Cross-check:** the enumerators of `nStamina::*` and `cGroupParam::KILL_AREA_TYPE` are the
  same in this repository's bundle `output_2026-11-30_024_merge840` (`shared/nStamina.h`,
  `shared/rLayoutGroupParam.h`).
- **Adding an enum** (the rest of row 8) is one name in `ENUMS` plus one `enumerated(...)` rule.

## What changed (explorer)

- `NameKind` gains `message` and `enum`.
- `Named`:
  - gains `enumeration`, the enum's qualified name;
  - `gmd` and `message` become optional, absent for an enum;
  - the 298 schemas were regenerated.
- **Enricher:**
  - The rules moved to `enrich/rules.rs`, and each rule now carries a `Lookup`: a kind, a
    message file (`At`, `Keyed` or `Beside`), or an enum.
  - `Enricher::enrich_file(class, file, data, root)` takes the document's path in the client
    folder; `enrich` is `enrich_file` with no path.
- **The CLI:**
  - `Views` gains `file`;
  - `export --enrich <folder>` passes each input's place in that folder, by `strip_prefix` or
    else after canonicalizing both paths;
  - a document outside the folder leaves its per-file messages unnamed.
- **Docs:** the `export` doc comments and the README's `export` line.

## Rows

- **`crates/ddon-client/tests/enrich_messages.rs`, `each_message_and_enum_value_is_named`, 20
  rows:**
  - a fixed file's message, and the same by key;
  - a key the file lacks, an index past the messages, and an empty message;
  - each per-file rule (normal and custom skills, a message set, a quest text, a tutorial's
    pages, an area's spots without leading zeros);
  - a document from no path, one named otherwise, and a file the folder lacks;
  - each of the 5 enums;
  - a value with no enumerator (`-1`, unnamed `enum`).
- **`crates/ddon-cli/tests/enrich_files.rs`, 2 rows through `run`:** a quest text in the
  `--enrich` folder is named from its own `.gmd`, and the same file outside it is unnamed.
- **`xtask/tests/enums.rs`, 11 rows:**
  - found by qualified name: in a namespace; in a class after forward declarations and a
    friend; with a base type and signed and hexadecimal values; at file scope;
  - not found: an enum not wanted, and a name in another scope;
  - refused: an enumerator without its value, a value that is not a number, an enum in no
    header, and one declared twice differently;
  - the table's order.
- **Changed:**
  - `crates/ddon-cli/tests/enrich.rs`'s stage-list rows now compare the `stage_no` places only,
    because the list's own `mMessageId` is named beside them;
  - the `without_enrichment` row still shows no section;
  - the client rows (`tests/enrich.rs`, 40) pass with the optional fields.

## Measurements (ENRICH-1's subset)

The subset: `rom/base`, `rom/game_common`, `rom/quest` and `rom/stage/st0100/lot`, with
`--translation D:/DDON-translation/gmd.csv`. Exit 1 comes from the same 4 duplicate-output
findings as before.

- **Values named:** `enriched` went from 23,415 (ENRICH-2's measurement) to **58,079**. The new
  ones are all `message` (34,664):

  | Field | Values named |
  |---|---:|
  | rMsgSet `gmd_index` | 13,857 |
  | rItemList `name_id` | 13,459 |
  | rQuestTextData `msg_gmd_idx` | 6,680 |
  | rStageList `message_id` | 371 |
  | rEnemyGroup `msg_index` | 292 |
  | rFieldAreaList `gmd_idx` | 5 |

  The other kinds are unchanged from ENRICH-2 (`out/names-subset.txt`).
- **Unnamed** (values / occurrences):
  - the earlier kinds are unchanged;
  - **message: 10 / 137.** These are quest text indices 1–9 (136 occurrences, the first in q50103000's text) and
    one `.mss` index (`out/report-subset.txt`). The messages are absent or empty in their
    files, and they are never guessed.
- **The verification set** (`scripts/verify_files.txt`, 14 files):
  - the classes the subset lacks: 3,898 message names and 575 enum names
    (`out/names-verify.txt`);
  - every new rule named values, but rGUIFont `mDynamicTextureFormat`;
  - no font of `ui/gui_cmn` or `browser_font_win` has the dynamic part, so that rule is shown
    by its row only.
- **Plain output unchanged:**
  - main 069fe2c's release CLI and the branch's (f3dc8b7) wrote the subset's 9,599 files into
    the same folder in turn;
  - the SHA-256 lists of the two runs are identical (`out/plain-compare.txt`);
  - both exited 1 with the same 4 findings.
- **Wall time**, under load:

  | Export | ms |
  |---|---:|
  | plain, main | 6,502 |
  | plain, branch | 3,955 |
  | enriched, branch | 4,939 |

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Rows: `cargo test -p ddon-client --test enrich --test enrich_messages` | 40 + 20 passed | 0.1 once built |
| `cargo test -p ddon-cli --test enrich --test enrich_files` | 9 + 2 passed | 0.1 |
| `cargo test -p xtask --test enums` | 11 passed | 0.0 |
| clippy on ddon-client, ddon-cli and xtask, `--all-targets -D warnings`; `cargo fmt --check` | clean | |
| `cargo xtask enums --source D:/ddon-data-s2 --check` | current | 364 (a cold xtask build) |
| The xtask's `check` on the merged tip 63d9f41 | ok (schemas 0.3, lint 78.9, deny 4.5, coverage 404.4; workspace 88.1%, ddon-client 90.8%, ddon-cli 84.7%) | 643 |
| The xtask's `check` on the tip d11e0d5, after main moved | ok (schemas 0.7, lint 148.5, deny 16.4, coverage 646.0, under load; workspace 88.1%, ddon-client 90.8%, ddon-cli 84.7%) | 1,009 |
| Subset exports, plain and enriched | as above | 4 to 6.5 |
| The release builds (a cold LTO build each) | built | 693 and 697 |

## Where the code is

- Lane `D:/ddon-client-explorer-wt/montage-1`, branch `enrich-3`. Every commit is signed and
  nothing is pushed.
  - f3dc8b7: the feature;
  - 63d9f41: the merge of main 3950fb3 (skinned-bounds-1), clean;
  - d11e0d5: the merge of main 667a841 (stage-export-1), clean.
- **The tip holds main:** `git merge-tree --write-tree main HEAD` gives `1194ff2a…`, the tip's own
  tree.
- Built with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a0ddfab8cee03ba9a/target/explorer-target`.

## Next package

1. **Row 9, `cResPath`** (39 rows, 1–3 h). `dti::class_of` gives the class; the path needs a
   reverse lookup of the jamcrc over a catalogue of paths.
2. **The rest of row 8** (up to 44 rows, 6–10 h):
   - each field whose enum a reader proves;
   - one `ENUMS` name and one `enumerated` rule each, with the reader's address or DIE cited;
   - the 65 enum types outside the bundle's closure are in the full DWARF. The generator reads
     `recompilation/src`, so an enum outside it needs either a header there or a generator over
     the DWARF itself.
3. The 12 message rows left out need their message files found in the client's code (a reader
   or a UI that opens the file). Example: `cKeyCustomParam::mGmdId`, likely a key-config UI's
   `.gmd`.

## Proposed

- The explorer's `AGENTS.md` Commands line lists the generators: add
  `cargo xtask enums --source <data> [--check]` beside `tbl2` and `dti`.

## Notes for the coordinator to clear

Under the agent worktree's `target/scratch/enrich-3/`:
- **the exports:** `out-plain` and `out-enrich` (9,471 documents each, about 230 MiB each), plus
  `verify` and `gfd` (a few MB);
- **two release CLIs** in `bin/` (main and branch, 85 MB each);
- **the hash lists** `plain-main.sha256`, `plain-branch.sha256` and `plain-main.copy.sha256`.

The build is in `target/explorer-target`.
