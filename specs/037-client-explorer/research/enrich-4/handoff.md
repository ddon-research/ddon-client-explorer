# Handoff: plan-ENRICH-4 (037 B2127)

State: done for row 9; row 8 partly done (2 rows with a reader's proof, the rest left out with
the reason below). The lead number moves by 0.

## The count

Fields enriched, of the 4,970 field rows:

| Where | Fields enriched |
|---|---:|
| main 819641f (ENRICH-3), before | 125 |
| this branch | **170** (+45) |

- **Row 9, `cResPath`: +43.** These are the 39 rows of kind `cResPath`, plus 4 array rows that hold `cResPath`s:
  - rOmParam `mrCollision` (`cResPath[2][2]`);
  - `mZoneUnitCtrl` (`cResPathEx[3]`) of rStageCustomParts, rStageCustomPartsEx and rStageJoint.

  Classes and fields:
  - rOmParam: the 16 `mr*` members and `mrCollision`;
  - rStageCustomParts and rStageCustomPartsEx `Info`: the 7 zone members and `mSoundAreaInfo` each;
  - rEditStageParam `Info`: `mpSkyWep`, `mpRoomWep`, `mpEpv`;
  - rStageJoint `JointInfo`: the 7 zone members.
- **Row 8: +2**, each with the reader's code that proves the link:
  - **rChildRegionStatusParam `mCorePointType` → `nRegionStatus::CORE_POINT_TYPE`.**
    - The reader: `cChildRegionStatus::setParamFromRes` (PS4 0x50b40; its body is equivalent under the body oracle).
    - It converts the value to the enum of `cChildRegionStatus::mCorePointType`, whose DWARF member type is `nRegionStatus::CORE_POINT_TYPE` (`cChildRegionStatus.h`, offset 0x11c).
  - **rAttackParam `mElementType2` → `nDDOGame::ELEMENT_TYPE`.**
    - The reader: `uDDOModel::makeOcdAttackInfo` (PS4 0x8de920, equivalent).
    - It converts the value to `nDDOGame::ELEMENT_TYPE` and passes it to `cOcdDamageInfo::getOcdDataEnchantTarget(nDDOGame::ELEMENT_TYPE)`.

## The rules (explorer)

- **`NameKind::Resource`.** A `cResPath` value is named:
  - with its class name (`dti::class_of`, the id's high word);
  - with its path as the archives name it (`name`);
  - with its document (`document`): `<archive folder>/<entry file>.<ext>.<json|yaml>`, relative to the client folder.

  The id is looked up in the client folder's archive index (`ddon_client_fs::ArchiveIndex`, `holders_of_key`). It takes the first holder in sorted archive order, which is the resolver's order when no archive is its own.

  These ids go to `unnamed resource`:
  - an id no entry has;
  - an id of a class the DTI table lacks;
  - every id, when the enricher has no resources.

  An id of 0 names no resource and is left out entirely.
- **`Named`** gains `class` and `document`, both optional. All 298 schemas were regenerated.
- **`Enricher::with_resources(Resources)`.** `Resources` is a boxed `Fn(ResPathId) -> Option<ResourceFile>`, so the domain reads no file.
- **`export --enrich`.** The CLI builds the index lazily, on the first `cResPath` a document names. A plain export, or an enriched one with no `cResPath`, never walks the archives.
- **Enum names.** Where several enumerators share a value, every one is named, in declaration order, joined by ` / `. `CORE_POINT_TYPE` and `ELEMENT_TYPE` both have aliases, for example `CORE_POINT_TYPE_EROSION_TENTACLE_INIT / CORE_POINT_TYPE_EROSION_TENTACLE_1`. The 5 earlier enums have no shared values, so their output is unchanged.
- **`cargo xtask enums`.** `ENUMS` gains `nDDOGame::ELEMENT_TYPE` and `nRegionStatus::CORE_POINT_TYPE`; the table is regenerated from ddon-data-s2 `e269c5f79`.
- **RULES' doc comment** now states the rule: an integer field is named by an enum only where its type is that enum, or where the code that reads it converts the value to it.

## Row 8: what is left out, and why

ENRICH-RESEARCH-1 matched 44 extractor enum fields to DWARF enums by their constants. ENRICH-3 named 5 of them. This package named none of the other 39, because none has the proof the brief asks for. Two scans of the reconstruction's bodies (`recompilation/src/**/*.cpp`) found no use of these fields as their enum:
- `scripts/enum_uses.py`: members compared with, assigned from, or switched over an enumerator, or cast to an enum (`out/enum_uses.tsv`);
- `scripts/enum_args.py`: members passed to a parameter the headers declare as an enum.

The scans did find 2 fields with a proof, the 2 rows named above; neither is among the 44.

The 39 fields left out (extractor type → DWARF enum):
- **Enemy:** EnemyBloodStain → `ENEMY_BLOOD_STAIN_TYPE`, Rage → `MIND_STATUS`, EmDamageDirInfo → `DM_DIR_JUDGE_TYPE`, EmDmgTimerTbl → `DMG_TIMER_TYPE`, EnemyCategoryType ×2 → `ENEMY_CATEGORY`, NamedParam → `NAMED_TYPE`, ShrinkBlowValue → `SHRINK_BLOW_TYPE`, Catch/CaughtInfoParam ×2 → `CATCH_TYPE` (a set of bits);
- **Shops:** ShopGoods ×3 → `CATEGORY_TYPE`, `SALE_TYPE`, `REPLENISH_TYPE`;
- **Sound and events:** SoundOptData → `SOUND_REQUEST_CATEGORY`; EventParam → `EVENT_TYPE`, `EVENT_FLAG` (a set), `LIGHT_CTRL_TYPE`; OmList → `OM_CTRL_TYPE`;
- **Quests and scenarios:** QuestTextData → `QUEST_TEXT_TYPE`; PawnQuestTalk ×2 → `MSGTYPE`, `RESTYPE`; Scenario ×2 → `SCENARIO_TASK_ENUM`, `SCENARIO_BOOT_ENUM`;
- **Scheduler and properties:** Scheduler ×2 → `MODE`, `TYPE`; PropertyType ×2 → `TYPE`;
- **Items, layouts and UI:**
  - ItemList → `SEX_TYPE` ×2 and `ELEMENT_TYPE`;
  - GameElementType → `ELEMENT_TYPE`;
  - TexDetailEdit → `DETAIL_TYPE`;
  - ShotReqInfo2 → `SHOT_REQ_TYPE` (a set);
  - PartnerPawnTalk → `CAMERA_TYPE`;
  - ParamCallAnnounce → `LOCKON_TARGET_TYPE`;
  - Layout ×2 → `U_KIND`;
  - BitData → `BIT_COMMAND_TYPE`;
  - GUIMessage → `LANGUAGE`.

**What would prove them.** Each needs its reader's machine code read. The reconstruction has no body for most of these readers: `cQuestResourceManager::getGmdIdx(nQuest::QUEST_TEXT_TYPE)`, for example, is only declared. The next step per field:
- find the function that compares or converts the field (IDA or the decode oracle at the function's address);
- cite its address;
- add one `ENUMS` name and one `enumerated` rule.

## Measurements

The subset is ENRICH-1's: `rom/base`, `rom/game_common`, `rom/quest` and `rom/stage/st0100/lot`, with `--translation`.

- **Plain output unchanged.** main 819641f's release CLI and the branch's (091aebd) wrote the subset's 9,599 files into the same folder in turn, and their SHA-256 lists are identical (`out/plain-compare.txt`). Both exited 1 with the same 4 duplicate-output findings.
- **Enriched subset:** `enriched 58,079`, the same as ENRICH-3 (`out/names-subset.txt`).
  - The subset holds no document of the new rules: its 2 `pmparam.omp` are among the 4 refused duplicate outputs, and it has no `.atk`, `.crs`, `.scp`, `.scpx`, `.esp` or `.sja`.
  - The values named per kind are as in ENRICH-3.
- **The verification set** (`scripts/verify_files.txt`, 7 files: one each of `.sja`, `.scp`, `.scpx`, `.esp`, `.atk`, `.crs`, and `base/obj/om/pmparam.omp`): **5,277 values named** (`out/names-verify.txt`).
  - **resource: 5,265.** By field: rOmParam `mrCollision` 1,708, `mrModel` 1,650, `mrEffectProvider` 430, `mrSoundRequest` 320, `mrObjCollision` 309, …; rStageCustomPartsEx `mZoneUnitCtrl` 117; rEditStageParam `mpEpv` 5 and `mpSkyWep` 3.
  - **enum: 12**: rChildRegionStatusParam `core_point_type` 8, rAttackParam `element_type2` 4.
  - **Every one of the 5,265 documents links to a loose file the client folder holds** (`<document>` without `.json`): the link points at the document an export of the folder writes.
  - **Unnamed:** 303 resource ids, 375 occurrences, all in `pmparam.omp`, ids no archive entry has (`out/report-verify.txt`).
  - The `.sja` exported (st0124) has only zero ids, so rStageJoint's rules are shown by their row only.
- **Wall time:**

  | Export | ms |
  |---|---:|
  | plain, main | 28,763 (cold cache) |
  | plain, branch | 3,507 |
  | enriched, branch | 5,144 |
  | verification set, enriched, with the index built | 22,874 |

  The archive index is built once, on the first `cResPath`: walking `rom` and reading every archive's table.

## Rows

- `crates/ddon-client/tests/enrich_resources.rs`, `each_resource_id_is_named`, 8 rows:
  - a model, a stage joint's zone, and one element of a list;
  - an id no entry has, a class the table lacks, and no resources given (each unnamed);
  - an id of 0 (left out), and a field no rule names.
- `crates/ddon-client/tests/enrich_messages.rs`, 2 new rows:
  - an attack's element;
  - a value two enumerators share.
- `crates/ddon-cli/tests/enrich_resources.rs`, 2 rows through `run`, with a synthetic archive and object table:
  - a model the archives hold, named with its class, path and document;
  - a model no archive holds, reported `unnamed resource`.
- Changed: the `Named` literals in `tests/enrich.rs` and `tests/enrich_messages.rs` gain the two new fields. The plain export's row (`without_enrichment`) is unchanged.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Rows, enum generator rows, clippy on ddon-client, ddon-cli and xtask, `fmt --check` (`scripts/rows.sh`) | ok | see the ledger (`explorer-rows`) |
| The xtask's `check` and `enums --check` on the merged tip 0c585bf (`scripts/check.sh`) | ok (coverage 476.6; workspace 88.2%, ddon-client 90.9%, ddon-cli 84.9%, ddon-client-fs 93.2%); the table current | 527 |
| (the first run of the same) | coverage's instrumented build of `ddon-cli`'s lib test exited 1 with no diagnostic; clippy on the tip was clean, and the rerun passed unchanged | 379 |
| Subset exports, plain and enriched | as above | 3.5 to 5.1 |
| Release builds, a warm deps build each | built | 531 (branch), 594 (main) |

## Where the code is

Lane `D:/ddon-client-explorer-wt/montage-1`, branch `enrich-4`. Every commit is signed and nothing is pushed.
- 091aebd: the feature;
- 0c585bf: the merge of main 79494df (enemy-look-1 and stage-import-1), clean.
- **The tip holds main:** `git merge-tree --write-tree main HEAD` gives `5b9183e9…`, the tip's own
  tree.

Built in the lane's own `target/` on D. Main's release CLI was built from a detached checkout inside that target, which has since been removed.

## Next

- **Row 8's 39 fields:** one machine-code read per reader (above). About 10 minutes each with IDA's MCP route, so 6 to 7 h.
- **Row 10:** the extractor's 65 types outside the bundle's closure. They need a generator over the full DWARF dump, or headers for them in `recompilation/src`.

## Notes for the coordinator to clear

Under the agent worktree's `target/scratch/enrich-4/`:
- `out-enrich` (the enriched subset, about 230 MiB);
- `verify` (7 documents);
- `bin/main.exe` and `bin/branch.exe` (the release CLIs);
- the hash lists `plain-main.sha256` and `plain-branch.sha256`.
