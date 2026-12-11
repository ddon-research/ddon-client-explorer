
## Summary

- ddon-extractor's `-m` comes from 308 `@MetaInformation` fields in 173 files under lib-common and lib-season2. Each is a sibling key beside the raw value, which stays as it was. 145 are name or message lookups, 118 are enums or flags, and 45 are other kinds.
- The explorer already reads every class those names come from (rItemList, rNpcLedgerList, rStageList, rEnemyGroup, rGUIMessage with its keys and messages, and so on). It is missing the lookups and a client-wide table cache. This client's GMDs already hold English text, so `gmd.csv` (the user's translation CSV) is only needed for Japanese and English side by side.
- DWARF gives an enum type for only **5 of the 4,970** field rows in the explorer's tables. Members are declared `u32`. Of the 104 enum types the extractor uses, 39 have their constant names in a DWARF enum in the bundle. The link from a field to its enum has to come from the reader's code, the docs or the extractor.
- The recommended design is one optional `enriched` section at the document level, keyed by the same path `check` prints in its errors. `import` ignores it, as it already ignores rMaterial's `named`.
- The name lookups cover 151 of 4,970 field rows across 70 classes. The enums cover at least 43 rows. Spec 037's lead number moves by 0.

## 1. ddon-extractor's catalogue

I ran `scripts/catalog_meta.py` on `D:/ddon-extractor` (lib-common and lib-season2). The full list is in `out/meta_fields.tsv`.

| Kind | Fields | Source | Join |
|---|---|---|---|
| Name or message (`Translation {En, Jp}`) | 145 | A GMD message, its text taken from `D:/DDON-translation/gmd.csv` | The file path (arc path without `.arc` + GMD path) plus `ReadIndex`, or the `Key` found by a linear scan |
| Enum | 98 + 1 list | 104 Java enum types with 1,597 constants, hand-written in Java | `X.of(raw)` |
| Flag set (`Set<enum>`) | 19 | The same Java enums | A test of each bit |
| Derived number | 30 | Another table (`AreaId` by stage no, `ItemIndex`, `PathCRC`) | Varies by field |
| String | 10 | DTI and type names, resource names | A hash |
| Other | 5 | Booleans and object fields | n/a |

These are the counts of `lookupUtil.get*` call sites, with the GMD or class each one uses:

| Lookup | Call sites | Where the name comes from |
|---|---|---|
| Stage by stage no | 37 | rStageList, then `stage_list.gmd` |
| Quest | 37 | `quest/qNNNNNNNN/.../quest_info/qN_00.gmd`, message #0 |
| Direct GMD | 32 | One of 28 fixed paths in `GUIMessageLookupTable` |
| Area | 13 | `area_list.gmd`, key `AREA_NAME_<id>` |
| Spot | 6 | `spot_name.gmd`, key `SPOT_NAME_<id>` |
| NPC | 6 | rNpcLedgerList `name_id`, then `npc_name.gmd` |
| Enemy | 6 | rEnemyGroup, then `msg_index` |
| Item | 5 | rItemList `NameId`, then `item_name.gmd` and `item_info.gmd` |
| Land | 2 | `land_name.gmd`, message #(id−1) |
| Job | 2 | `job_name.gmd`, message #id |
| Area id by stage no | 2 | rAreaInfoStage |
| Spot info, named enemy, message group, message key, enemy group | 1 each | Various |

Skill names come from `normal_skill_name_NN.gmd` or `custom_skill_name_NN.gmd`. `out/lookup_sites.txt` lists the classes behind each lookup.

**The extractor's output:** in the 148,556 JSON files of `D:/ddon-data-s2/client/02030004`, 130 meta key names occur 2,758,434 times. That is an upper bound, because generic keys such as `Name` and `Type` also occur outside the meta fields. Examples: StageName 21,004, NextStageName 67,002, DestinationStageName 66,706, NpcName 15,343, ItemName 14,370, QuestName 2,846.

**The CSV** is `D:/DDON-translation/gmd.csv`. It has 131,126 rows over 6,148 (arc, GMD) pairs, and 98,458 rows have English text.

## 2. The explorer

I used explorer main `80b83c7` and its release CLI. `fields --format json` lists 284 classes and 4,970 field rows, of which 3,305 come from DWARF and 1,665 from a reader.

**Sources.** The explorer reads every source class the lookups need. Exporting `job_name.gmd` shows the client's own English text with each key (`JOB_NAME_1` → "Fighter"). The files are loose under `D:/DDON_02030004/nativePC/rom`, including 1,355 quest-info GMDs (2.2 MB).

**Keys.** These counts come from `scripts/explorer_coverage.py`. The member names were matched by hand, so each one is a lead until its reader confirms it.

| Kind | Rows (of 4,970) | Classes | Key |
|---|---|---|---|
| Stage | 32 | 23 | Stage no |
| Quest | 27 | 14 | Quest id (picks the file) |
| Area | 17 | 16 | GMD key |
| Spot | 5 | 5 | GMD key |
| Item | 10 | 10 | Item id |
| NPC | 5 | 5 | NPC id |
| Enemy | 6 | 4 | Enemy id or group id |
| Job | 6 | 6 | GMD index |
| Land | 2 | 2 | GMD index |
| Skill | 10 | 4 | GMD key |
| Message index or id | 31 | 23 | An index into that class's own GMD; needs a table of GMD paths per class |
| **Total** | **151** | **70** | |

**Already named:**
- 294 bit fields carry their DWARF member names.
- The 71 tbl2 `res_ptr` fields carry the class name as text.

**Can be named:** the 39 `cResPath` (u64) fields. `class_of` in `dti.rs` gives the class from the id's high word. The path needs a reverse lookup of the jamcrc over a catalogue of paths.

## Enum sources

| Source | Count |
|---|---|
| DWARF member typed as an enum (`dwarf_enum_fields.py`) | 5 of 4,970: `cGroupParam::mKillAreaType`, `rGUIFont::mDynamicTextureFormat`, and three `cStaminaDecList` members (`nStamina::*`). The other DWARF-sourced rows are 2,467 integer, float or bool, 329 record, 105 pointer and 75 other (flag classes such as `cPwActSwTypeFlag`). An example of the gap: `rGrass::mGrassType` is a `u32` even though `enum GRASSTYPE` exists. |
| DWARF enum names in the bundle | 1,425 enums, 17,616 enumerators. 39 of the extractor's 104 types match by at least half their constants (44 of 118 fields). The other 65 types (74 fields) are not in the bundle or in `recompilation/src`. I did not search the full DWARF dump. |
| Docs class pages | 6,421 member rows. On my loose regex, 45 explorer rows name an enum and 189 mention a flag or bit. |
| Pairing with the extractor | 43 of 118 enum or flag fields pair with an explorer field under my name matcher (`out/enum_pairs.tsv`). This is a lower bound. |

## 3. Design

Enrichment is off by default and turned on with `export --enrich <client folder> [--translation <csv>]`. `import` never reads it.

- **Sibling keys** read best. But every `#[model]` struct has `deny_unknown_fields`, and the document is parsed in one stream through `serde_path_to_error`. Supporting siblings means either weakening `check` or adding a pass over a `Value` tree, which loses line and column numbers.
- **A sidecar file** is risky because `import` and `check` walk every `.json` and `.yaml` file. The sidecar needs its own extension and walk rules.
- **A section in the document (recommended)** is one optional field, `enriched: {"data.tbl2.event_param.V18.records[0].stage": {"stage": "Lestania"}}`, keyed by the same path `Located` prints in errors. It is the `named` precedent again: `import` and `check` stay unchanged, and the JSON schema gains one optional property.

**Cost:** the tables are under about 5 MB in all and load lazily, once, into a cache shared across the rayon workers. Exporting 8 of them as a test took 1.6 s wall, including writing 20 MB of JSON.

## 4. Ranked list

Each row gives size in agent-hours, then the rows it enriches out of 4,970.

1. **Infrastructure** (the `--enrich` flag, the `enriched` section, a GMD cache by path, index and key, plus tests): 6–8 h; 0 rows on its own.
2. **Stage names:** rStageList and `stage_list.gmd`; 1–2 h; 32 rows (the most frequent kind in the extractor's output).
3. **Quest names:** 1,355 GMDs; 2 h; 27 rows (high value for server work).
4. **Item, NPC, enemy and job names:** 3 h; 27 rows.
5. **Area, spot and land names:** 2 h; 24 rows.
6. **Message text for index fields:** needs a table of GMD paths per class; 4–6 h; 31 rows.
7. **Skill names:** 1 h; 10 rows.
8. **Enums typed in DWARF:** 1 h; 5 rows. Enums whose names DWARF has, with the link proved from reader code: 6–10 h; up to 44.
9. **`cResPath` class and path:** 1–3 h; 39 rows.
10. **Enums from the extractor's tables only:** 74 fields. Their names are unproven, so this is the user's call.

## Not verified

- The member-name lists for each kind; each needs its reader's code to confirm the key.
- The 65 enum types missing from the bundle may still be in the full DWARF dump.
- How often each field occurs in the client.

## Files and things to act on

**Don't commit the bulky outputs.** `scripts/out/export-tables/` (about 20 MB, including a 16.8 MB `itemlist.ipa.json`) and `scripts/out/export-sample/` came from the scratch exports and should not be committed. I left them in place because the brief bars me from deleting files.

The scripts are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-research-1/scripts/`, and their outputs in `scripts/out/`:
- catalog_meta.py
- fields_summary.py
- dwarf_enum_fields.py
- extractor_enums_vs_dwarf.py
- docs_enum_rows.py
- explorer_coverage.py

## Correction (coordinator, 2026-12-04, at the user's challenge)

"The other 65 types (74 fields) exist only in the extractor's hand-written tables" is wrong. ddon-extractor's enums were read from the binary through IDA. The 65 types are DWARF enums outside the bundle's type closure (the bundle holds only the types the 291 resource roots reach), and this report searched only the bundle. Two of them, checked in the season 2 PS4 ELF: `AIPAWN_ACT_GROUP_NONE`, `AIPAWN_ACT_GROUP_ATK_PHYS`, ... at offset 0x2ed378e5, and `AIPAWN_AUTOWORD_SITUATION_NONE`, `..._GREET_00`, ... at 0x2ece5d19, both in `.debug_str`, beside other DWARF names (`PAWN_ORDER_MAX`, `nBattleMode`, `BATTLE_TYPE`). The enum names come from the full DWARF dump; what still needs proof is which field takes which enum, from the reader code as ddon-extractor's author did.
