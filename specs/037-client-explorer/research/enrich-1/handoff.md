# Handoff: plan-ENRICH-1 (037 B2127)

State: done for the switch, the section, the cache, stage names and quest names. The whole-client measurement used a subset, as the coordinator directed when C reached its build line (below).

## The count

Fields enriched, of the 4,970 field rows in ENRICH-RESEARCH-1's count:

| Where | Fields enriched | Of the report's rows |
|---|---:|---|
| main c796c54, before | 0 | |
| this branch | **57** | 31 of row 2's 32 stage fields and 26 of row 3's 27 quest fields |

- The two rows not named are `cSetInfoOmWarp`'s `mStageNo` and `mQuestNo` (rLayout). The reader holds them as `cBitSet` words of destinations, not numbers, so a lookup would name the wrong thing.
- The lead number (classes read and written back) moves by 0.

## Where the code is

- Lane `D:/ddon-client-explorer-wt/montage-1`, branch `enrich-1`, every commit signed, nothing pushed:
  - fbcc824: the feature;
  - 696f10c: merge of main 91f202c, clean;
  - 5bc48af and f2abda5: clippy, and `#[model]` on the two name types (ast-grep);
  - ac0b8fe and 4b5a210: merges of main c032f5d and dc8b1c2, clean.
- I built with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a4c6816c72bc001d3/target/explorer-target`, at the coordinator's direction.
- The tip holds main (see Gates).

## What changed

**The switch:** `export … --enrich <rom> [--translation <csv>]`. `--translation` requires `--enrich`.
- Without the flag, `Views` holds no enricher and the document has no `enriched` key.
- `import` and `check` parse the section and ignore it, as they ignore rMaterial's `named`.

**The section:** `Document.enriched: Option<BTreeMap<String, Named>>` holds each named value.
- **Its key** is the value's place, spelled as `Located` prints it: `data.tbl2.event_param.V18.records[0].stage`. A row checks that a value refused at that place is named by the same key.
- **`Named`:** `{kind: stage|quest, name, gmd, message, japanese?, english?}`.
- **Empty case:** a document in which no value is named gets no section.
- **Schemas:** each of the 298 class schemas gained the one optional property, and `deny_unknown_fields` stays.

**The domain, `ddon_client::enrich`.** It takes bytes and reads no file.
- **`walk`:** a `serde::Serializer` that walks a model's values. It yields each integer with its place and the struct field holding it (the struct's type name and the field's key). A list's elements are held by the field that holds the list.
- **`RULES`:** 57 rules, each (class, struct, field key, kind). They cover the report's member names, and I checked each one against its reader's `#[field(name = …)]` or `set_info!` line.
- **`Enricher<R>`:** reads through the caller's `R: Fn(&str) -> Option<Vec<u8>> + Sync`.
  - The stage table is read once, through a `OnceLock`.
  - Each GMD is read once per path, through a `Mutex<HashMap<path, Arc<OnceLock<messages>>>>`, shared by the export's rayon workers.
  - **Stage:** rStageList (`base/scr/stage_list.slt`) gives `mStageNo` → `mMessageId` (the first record when two share a number), which indexes `ui/gui_cmn/ui/00_message/common/stage_list.gmd`.
  - **Quest:** `quest/q{id:08}/ui/00_message/quest_info/q{id:08}_00.gmd`, message 0.
  - **No entry:** a value with no entry (negative, not listed, no file, no such message) goes to `Enrichment.unnamed`.
- **`Translation`:** reads the user's CSV with the `csv` crate, 1.3, Unlicense OR MIT, added to the workspace.
  - Each message is keyed by the client path (`ArcPath` without `\` and `.arc`, then `/`, then `GmdPath`, in lower case) and by `ReadIndex`.
  - `ReadIndex` is the message's index: `Index` differs from it in 84,973 of 131,126 rows, for example messages without keys.

**The report:** `export --enrich` prints `enriched\t<count>` and one line per kind and value that no file names: `unnamed\t<kind>\t<value>\t<count>\t<first file>\t<place>`. The lines come before the class summary.

**The README's `export` line** names the flags.

## Rows

- `crates/ddon-client/tests/enrich.rs`, 15 rows:
  - named: a stage and a quest; many records; no record; another class;
  - left unnamed: a quest with no file, or without its message; a negative id and an unlisted stage;
  - the CSV: one row, a quoted multi-line text, path case, another index, a non-numeric index, no row; the columns refused (no `ReadIndex`, empty).
- `crates/ddon-cli/tests/enrich.rs`, 9 rows:
  - without `--enrich`, no section;
  - a known stage, two known stages, a stage with no entry, one of each;
  - the translation's Japanese and English;
  - an enriched document imports to the same bytes as the plain one (JSON and YAML);
  - the section's key is the place the import names.

## Measurements (subset)

- **The base export:** before the coordinator stopped whole-client exports, the base build (main c796c54) had exported the whole client: 317,562 documents, 62 GB, 370 s. The coordinator is clearing it.
- **The subset:** `rom/base`, `rom/game_common`, `rom/quest` and `rom/stage/st0100/lot`, with the release CLI of fbcc824.
  - It exported 9,471 documents. The documents total 229 MiB plain and 230 MiB enriched.
  - Exit 1 in both modes comes from 4 duplicate-output findings: `base` and `game_common` both hold `obj/om/pmparam.omp` and `param/common.shl`.
- **What was named** (with `--translation D:/DDON-translation/gmd.csv`):
  - `enriched 2270` (2,236 stages and 34 quests, every one with the translation's text), in 843 documents.
  - 12 fields hit in the subset: rAreaInfoStage, rCycleQuestInfo, rEventParam, rFieldAreaList (two), rFieldAreaMarkerInfo, rJobMasterCtrl (two), rJobTutorialQuestList, rQuestMarkerInfo, rStageList, rStageToSpot.
  - Unnamed values got one line per distinct value, 9 lines in all. Quest 0 occurs 383 times (in event_list.evp, where 0 means none). Stages 102, 578, 811, 828, 864, 900, 902 and 904 are not in rStageList.
- **Wall time**, plain against `--enrich`, alternated over 8 runs, in ms:

  | Mode | Runs (ms) |
  |---|---|
  | plain | 8,580; 6,447; 15,671; 19,876 |
  | `--enrich` | 6,166; 12,068; 29,019; 4,652 |

  The machine was loaded the whole time (other lanes building, and the 62 GB clean-up), so the spread is the load, not the feature. Enrichment's own work is one parse of the 30 MB CSV, one read of each message file a document names, and a walk per document of a class with rules. No difference shows above that noise.
- **Plain output unchanged:** 8,969 files of the new plain export were byte-identical to the base build's export of the same files, and none differed. 630 more were already gone from `out-base` when compared, because the clean-up was in progress.
- **Whole-client estimate:** the subset averages 25 KB per document, against the whole client's 62 GB / 317,562 = 195 KB (textures' pixels). The section adds about 1 MiB per 9,471 documents. Over the whole client that is a few tens of MB, mostly in rLayout's 13,648 documents.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Rows: `cargo test -p ddon-client --test enrich`, `-p ddon-cli --test enrich` | 15 + 9 passed | under 1 each, once built |
| The xtask's `check` (`cargo run --target-dir …/xtask -p xtask -- check`), on f2abda5 | ok (coverage: workspace 87.2%, ddon-client 89.2%, ddon-cli 84.6%) | 436 |
| Earlier `check` runs | failed in clippy (`unnecessary_wraps`, `type_complexity`, `map_unwrap_or`), then in ast-grep (`document-types-through-model`); each was fixed | 522, 166 |
| On the tip 4b5a210, after the last merge of main | `schemas --check` current; the `enrich`, `material_view` and `documents` rows pass (9 + 17 + 4). The full `check` was not rerun: the merge was clean, in files this branch does not touch | under 60 |
| The tip holds main dc8b1c2 | `git merge-tree --write-tree main HEAD` gives `27cdadab…`, the tip's tree | |
| Subset exports, 4 + 4 | as above | 4.7 to 29 |

## Next package

The next rows of the report's ranked list, by its order:
1. **Row 4:** item, NPC, enemy and job names; 27 rows, about 3 h.
   - item: rItemList `name_id` → `item_name.gmd`;
   - NPC: rNpcLedgerList → `npc_name.gmd`;
   - enemy: rEnemyGroup → `enemy_name.gmd`;
   - job: `job_name.gmd` #id.
2. **Row 5:** area, spot and land names; 24 rows, about 2 h (`area_list.gmd` `AREA_NAME_<id>`, `spot_name.gmd`, `land_name.gmd` #id−1).
3. **Row 7:** skill names; 10 rows, about 1 h.

Each is a new `NameKind`, a table in `Enricher` and rule lines. The walk, the section, the cache, the translation and the report stay as they are.

## Notes

- The release CLI behind the measurements was built from fbcc824's sources just before `cargo fmt` and one function's rename. Neither change touches behaviour.
- The subset exports remain under the agent worktree's `target/scratch/enrich-1/`: `out-plain`, `out-enrich`, `out-plain2` and `out-enrich2`, about 0.9 GB in all, beside the build in `target/explorer-target`. Nothing writes to them now, and they are left for the coordinator's clean-up.
- D was at 18 GB free at the start; the coordinator moved the build to C.
