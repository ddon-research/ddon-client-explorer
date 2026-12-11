
Summary:
- **Verdicts on 33 open 037 items** (B2486, this item, not counted): 0 server-prerequisite, 7 server-useful (B2161, B2203, B2010, B85, B2123, B2398, and B2127 only as an API that already exists), 26 stay deferred, 0 close. Every server prerequisite is a new package (§4); no backlog item is one.
- **The client holds what things are, the server holds who has what.** The client files cover the item master, stages, areas, warps, start positions, enemy kinds and stat tables, named parameters, the job, EXP and craft curves, skills and abilities, the NPC ledger, the quest lists, placements and markers, the events, and the text (6,840 `.gmd`). The 037 readers read all of these classes. The server must supply spawns and levels, drops, gathering contents, shop lineups and prices, recipes, quest flows and rewards, and schedules.
- **No SQL seed for client data.** The server links the explorer's library crates (`ddon-client`, `ddon-client-fs`) and reads the user's own installed 02030004 client at startup. Data only a server knows goes into typed files in the server's repository, keyed by client ids and checked against that catalogue. SQL holds player state only.
- **The `export` route works but does not suit a loader.** Today it is `extract`, then `export --to json [--enrich]`, which writes one document per file in a nested, version-tagged form built for round trips. A table keyed by id needs a new command.
- **Ranked 037 packages for the server:** SERVER-CATALOG-1, SERVER-LAYOUT-SLOTS-1, QUEST-PLACEMENTS-1 (which takes in B2123), NAMES-EXPORT-1, QUEST-EVENTS-1 (B2010), then publishing (B2161 and B2398, the user's call).

# DEFERRED-REJUDGE-SERVER: 037's deferred items judged again for a season 2 server (037 B2486)

Inputs:
- the backlog (`specs/037-client-explorer/tasks.md` § Backlog, lines 580–816, read 2026-12-07);
- the explorer checkout `D:/ddon-client-explorer` at `afcf049` (2026-12-06);
- the client docs `D:/ddon-data-s2/docs`;
- the PC 02030004 archive index `D:/ddon-data-s2/client/02030004.csv` (319,557 rows);
- SERVER-ARROWGENE-1 §5–6 and SERVER-S2-PROTOCOL-1 §3 and §5.

Nothing was written except this report; no git command changed state.

## 1. The items

Open items: 5 in the main backlog, 22 under Deferred, 6 under Proposed (B2486 itself not counted). Found with `awk` over `tasks.md` lines 580–816 for `[ ]`.

| Id | What | Verdict | What the server would use it for, or why it waits |
|---|---|---|---|
| B2337 | RENDER-TEST-SHAPE-1: split ddon-render into a pure draw-list layer and an opt-in device layer | stays deferred | Rendering tests; no server use. |
| B2161 | CI-PUBLISH-1: crates.io publishing from CI | **server-useful** | Lets the server depend on `ddon-client`, `ddon-client-fs` and `ddon-schema` by version instead of a git revision. Not blocking: a git dependency at a pinned revision works until then. |
| B2203 | `docs/reference/external-resources.md`: add the unpacked PC 02030004 client | **server-useful** | The server targets this client, and every server brief cites its path. Still open: `rg -c 02030004` over that file finds 0 matches. A docs line. |
| B84 | GUI-AGGREGATE-VIEWS-1: per-object GUI views | stays deferred | GUI only. |
| B2274 | BCX_YCCA_SRGB textures drawn pink in the 2D tab | stays deferred | A display defect. |
| B10 | BCX channel layouts from `nDraw::Texture::init` | stays deferred | Textures. |
| B22 | rEffectList's parameter buffer; rZone's PS4 layout | stays deferred | Effects and zones; no server data. |
| B51 | GMD-CHAIN-ORDER-1: the bucket-chain order needed for byte-identical `.gmd` writes | stays deferred | A server only reads `.gmd`. Byte-identical writing matters to mods. |
| B73 | STATUS-MODES-1: the material controller's run-time looks | stays deferred | Rendering. |
| B38 | MOD-BYTES-1, the rest: recompute collision boxes; `mod check` names stale `.gmd` references | stays deferred | The mod route. |
| B2010 | QUEST-EVENTS-1: `quest events <id>` from captured process states | **server-useful** | The server sends `resultEventExec(stageNo, eventNo)` inside `CDataQuestProcessState`. Season 2 quest flows can only come from captures, so this command cross-checks the flows a server author writes against the client's event list (`event_list.evp`: stage, event number, quest id). It waits for 036's S2C quest readers. |
| B2015 | UNIT-NAMES-1: names for the scheduler's unit and system DTI ids | stays deferred | Cutscene timelines; no server use. |
| B2032 | STAGE-EVENTS-1: a stage's events through its FSM call | stays deferred | NPC scripts play these events on the client; the server never names them. |
| B1983 | EVENT-RESOLVE-1: a cutscene's units and files | stays deferred | Cutscene assets. A server needs only the (stage, event) ids, which `event list` and `.evp` already give. |
| B1984 | EVENT-EXPORT-1: cutscenes to glTF | stays deferred | Same reason as B1983. |
| B1998 | GUI-EXPORT-2: screen edits that change counts | stays deferred | GUI. |
| B47 | COLLISION-GLTF-1, the way back (glTF to `.sbc`/`.col`) | stays deferred | Writing only. A server that does its own pathing would read `.nav` (438 entries), which is read already. |
| B55 | SHADER-PASS-MAP-1 | stays deferred | The shader line is paused until a server exists. |
| B60 | HLSL-NAMES-1: an fxc loop-counter warning | stays deferred | Shader line. |
| B66 | GUI-EXPORT-1 | stays deferred | GUI. |
| B76 | INFECTION-MATERIAL-1 | stays deferred | Rendering. |
| B85 | EXPORT-DOCS-1: document the export architecture | **server-useful** (one slice) | The document contract is what an offline or non-Rust loader reads: `class`, `layout`, `build`, `data`, `enriched`, and the 298 JSON Schemas. That slice could be done early; the rest of the pass stays at the end. |
| B2123 | XFS-READABLE-1: XFS documents by property name | **server-useful** | rQuestList (479 `.qst`), rStartPos (289 `.stp`) and rOmKey (1 `.omk`) are XFS. Their documents hold positional raw property bytes (`rQuestList.schema.json`: `raw`, `properties`, `objects`). A server table of quest placements and start positions needs names. Not a prerequisite: the Rust library already exposes `xfs::Values`/`PropertyRef` with names from the file's own type table. |
| B2127 | ENRICH-5: enum fields and `cResPath` in `export --enrich` | stays deferred | The id kinds a server needs are already in ENRICH-1 to 4's `NameKind` (`ddon-client/src/enrich.rs`): stage, quest, item, NPC, enemy, enemy group, named enemy, job, area, stage area, field area, spot, land, message. ENRICH-5 adds enum and resource-path names, which a server does not need. |
| B2172 | RENDER-1, RENDER-0's rests | stays deferred | Rendering. |
| B2177 | STAGE-3: one glTF scene for the stage export | stays deferred | Blender convenience. |
| B2485 | SHADER-ENUM-STREAM-1 | stays deferred | Paused until a server exists. |
| B2333 | The next CI cut | stays deferred | Tooling; depends on the hosted run time. |
| B2389 | SA-LAUNCHER-ENTRIES and LAE-ENTRY-ID | stays deferred | Neither is server data. Whether the LAE part is already done was not checked (`53dec7d3` not found by `rg` in the explorer's sources). |
| B2393 | The DDMrlStdEstScr draw | stays deferred | Shader line. |
| B2398 | Publishing decisions (first publish, owners, the secret) | **server-useful** | Pairs with B2161; the decisions are the user's. |
| B2464 | SHADER-REACH-CMD-1 | stays deferred | Shader line (paused). |
| B2484 | Stream the enumeration over the techniques above 10^12 | stays deferred | Shader line (paused). |

**Totals:** prerequisite 0, useful 7, deferred 26, close 0.

## 2. What a server needs from client files

**Sources.**
- **Entry counts** are PC 02030004 archive entries from `D:/ddon-data-s2/client/02030004.csv`, counted with `rg -c "^[^,]*,[^,]*,<ext>,"`.
- **"037 reads"**: the class has a reader, a writer and a JSON Schema in the explorer (`crates/ddon-cli/schemas/<class>.schema.json`, 298 files). Each class below named in the explorer's sources, except rCraftRecipe (0 matches); covered by the 293 of 293 that `verify` round-trips.
- **The client/server split** is from `D:/ddon-data-s2/docs/explanation/features/{quests,enemies,items,shops,world,jobs,npcs}.md` (their "Client side / Server side" tables).

| Domain | Classes and files (PC 02030004 entries) | 037 reads | Only the server (or captures) knows |
|---|---|---|---|
| **Quests and events** | rQuestList `.qst` 479 (per quest × stage: unit sets, object ids, layout, show and erase conditions; XFS); rQuestSequenceList `QuestSequence.qsq` 1; rCycleQuestInfo `cycle_quest_info.cqi` 1; rQuestMarkerInfo `.qmi` 1,086; rFieldAreaMarkerInfo `.fmi` 191; rTutorialQuestGroup `.tqg`, rJobTutorialQuestList `.jtq`; rEventParam `event_list.evp` 1 (stage, event number, quest id, script); rQuestTextData `.qtd` 1,355 | yes. rQuestList is XFS (positional, B2123). `event list` exists. | Which quests exist for a character; process states and their check and result commands (`CDataQuestProcessState`); rewards, levels, gold, EXP (`CDataQuestList`); quest and layout flags; schedules (`SV_QUEST_TYPE`). Season 2 data from season 2 captures only (ARROWGENE §5: its 831 quest JSON files are season 3). |
| **Stages and areas** | rStageList `stage_list.slt` 1; rStageInfo `.sti` 293; rStartPos `.stp` 289 (XFS); rStageConnect `.scc` 46; rStageAdjoinList `.sal` 297; rAreaInfo `.ari`, rAreaInfoStage `.ars`, rLandInfo `.lai`, rStageToSpot `.sts`, rFieldAreaList `.fal` 1 each; rMapSpotData `.msd` 13; rWarpLocation `.wal` 2 (61 warp points and the lobby's 9); area master `.amr`/`.ams`/`.amsd` 17 each | yes | The server's own stage list and ids (`S2C_GET_STAGE_LIST_RES`); which warps are released and their prices; spot state; area-master rank and points. |
| **Spawns and enemies** | rLayout `.lot` 13,648. The `_e` files hold `cSetInfoEnemy`: 14,442 spawn points in 2,259 files, 14,439 of them the placeholder `em010100`. rLayoutGroupParamList `.gpl` 2,054; rLayoutPreset `preset.lop` 1 (386 enemy presets); rEnemyGroup `enemy_group.emg` 1; rNamedParam `named_param.ndp` 1 (1,174 records); rEmLvUpParam `.lup` 316; rCharParamEnemy `.cpe` 318; rEmBaseInfoSv `.ebi_sv` 1; rHumanEnemyParam `.hmeparam` 76; the `EM%06X` archives | yes (rLayout typed: 160 property names, including `Enemy`, `set_em`, `group`, `sub_group_no`) | Which enemy stands at each spawn point, its level, scale, boss flags, erosion and repops (`CDataLayoutEnemyData`); the named-parameter selection in the packet; EXP; drop tables; repop timing. |
| **NPCs** | rNpcLedgerList `npc.nll` 1 (ids, names, institutions); rNpcMeetingPlace `.nmp` 1; rNpcConstItem `.nci` 1; `_n` layouts (378 files); rQuestList sets; rSituationMsgCtrl `.smc`; rAIFSM `.fsm` | yes | Nothing per NPC: no packet names an NPC (npcs.md). The server affects NPCs only through quest and layout flags. |
| **Shops** | rShopGoods `.spg_tbl` 7 in `sg300000`: 104 records with price, currency, stock and dates | yes (typed schema) | The lineup and prices (`S2C_GET_SHOP_GOODS_LIST_RES`). shops.md says 02020005's shop code does not read these 7 files: zero prices, and 46 of 104 item ids not in the catalogue. Treat them as an earlier design: a hint for season 2 lineups, never a fact. Also bazaar, gacha, GP. |
| **Items** | rItemList `itemlist.ipa` 1 (13,459 items, with weapon and armour parameters) | yes | Inventories, storage, upgrades, crests (all packets). |
| **Crafting** | rCraftCapPass `.ccp` 3; rCraftElementExp `.cee` 9; rCraftUpGradeExp `.cuex` 3; rCraftSkillCost `.ckc` 3; rCraftQuality `.cqr` 1; rCraftSkillSpd `.cks` | yes | **Recipes.** rCraftRecipe mirrors `CDataMDataCraftRecipe`, but no client file holds one (items.md; 0 explorer matches). Craft progress and results. |
| **Drops and gathering** | rGatheringItem `gathering_item.gat` 1 (item to gathering type). In `_p` layouts, `cSetInfoOmGather` (1,745 points, `item_list_id` with 489 distinct values) and `cSetInfoOmTreasureBox` (1,257). rOmParam `.omp` 2; rOmKey `.omk` 1 (XFS) | yes | What a point or a drop gives (`S2C_GET_GATHERING_ITEM_LIST_RES`, `S2C_GET_DROP_ITEM_LIST_RES`); saved object states (`CDataOmData`). |
| **Skills, abilities, jobs** | rAbilityList `abilityinfo.abl` 1 (461); rAcquirement `.csd` 10, `.nsd` 10, `.abd` 1, `.aad` 3; rJobBaseParam `.jobbase` 1; rJobLevelUpTbl2 `.jlt2` 9; rJobMasterCtrl `.jmc` 1; rPlayerExpTable `game_common/param/*.exp` (a loose file, 80 levels; 0 archive entries in the index); rGUIDogmaOrb `.dgm` 40; rStatusGainTable, rEquipPreset 21 | yes | A character's jobs, levels, points, learned and set skills and abilities, released orbs. jobs.md says season 2's job-orb tree is not in the files. The EXP curve **is** client data (`.exp`); Arrowgene hard-codes it (`ExpManager.cs`). |
| **Text** | rGUIMessage `.gmd` 6,840; rMsgSet `.mss` 4,655; rQuestTextData `.qtd` 1,355; the names table (`docs/reference/names/names.tsv`, 17,077 rows) | yes. Name lookups exist (`ddon-client::enrich`, `NameKind`). | Message ids inside packets only. |

**Also only the server's:**
- schedules and rotations;
- channels and configuration;
- presence;
- clans, mail, bazaar;
- the GP shop.

Captures are the only season 2 source for these, and Arrowgene's capture-derived files are season 3 data (ARROWGENE §5).

## 3. The export path to a server

**What exists today:**
- `extract` inflates the archives into folders with a manifest.
- `export <files|folders> --to json|yaml --out D [--layout pc|ps4] [--enrich <rom>] [--translation <csv>]` writes one document per file.
- `import` and `check` go back the other way, and `fields` prints field tables.
- Single-purpose exports: `stage export`/`import`/`deps`, `npc export`, `enemy export`, `event list`, `model`, `motion`, `camera`, `collision`, `texture`, `sound`, `font`.
- `verify` round-trips everything.
- **Gap:** `export` takes loose files, so archives go through `extract` first.

**The document's shape** (`ddon-schema/src/document.rs`):
- the top level is `{class, layout, build, data, enriched}`;
- `data` nests by family and version: `data.tbl2.<name>.V<n>.records[...]`, `xfs.<name>.V15...`, `class.<name>...`;
- `enriched` is a read-only view keyed by document path;
- each class has a JSON Schema.

This form is faithful to the file and built for round trips. It is not a table keyed by id, and XFS classes in it are positional.

**Answer: a data crate (the library), not SQL seed.**
- **Client data:** the server (Rust, per SERVER-SIM-1 and ARROWGENE §6) depends on `ddon-client`/`ddon-client-fs`. At startup it reads the user's own client folder in place, read-only, through the archive index. It refuses a build other than 02030004 (`--build` against `dlinfo/versionlist`) and builds typed in-memory catalogues. Nothing from the client is copied into the server repository; that this keeps the server free of redistributed client files is my inference, not checked.
- **Server-only data** (spawns, drops, gathering contents, shops, recipes, quest flows) is authored typed data in the server repository (TOML or JSON with JSON Schema), keyed by client ids. Startup validates every id against the client catalogue: item, enemy, stage, spawn-point, quest. This follows ARROWGENE §6's "an extract command with `--check`".
- **SQL** is only for persistent player state, through migrations.
- **A flattened JSON export** (§4, package 1) is still worth having for review, diffs, offline tools and non-Rust consumers. It would be generated from the same library code.

## 4. Ranked 037 packages for the server

1. **SERVER-CATALOG-1 (new).**
   - **What:** a `ddon-client` module plus a `catalog export <nativePC> --out D [--check]` command. It reads the static tables in place, with no `extract` step, and writes one flat JSON per table: records keyed by id, with the build, each source path and its SHA-256, and a manifest. `--check` re-reads and compares.
   - **Files:** `base/etc/itemlist.ipa`, `stage_list.slt`, `.ari`/`.ars`/`.lai`/`.sts`/`.fal`, `.msd` (13), `.wal` (2), `enemy_group.emg`, `named_param.ndp`, `.ebi_sv`, `.lup` (316), `.cpe` (318), `.hmeparam` (76), `gathering_item.gat`, `abilityinfo.abl`, `.csd`/`.nsd`/`.abd`/`.aad`, `.jobbase`, `.jlt2` (9), `.jmc`, `game_common/param/*.exp`, `.dgm` (40), the craft tables (`.ccp`, `.cee`, `.cuex`, `.ckc`, `.cqr`, `.cks`), `npc.nll`, `.nmp`, `.nci`, `QuestSequence.qsq`, `cycle_quest_info.cqi`, `event_list.evp`, the area master (`.amr`/`.ams`/`.amsd`, 17 each), and the `goods_*.spg_tbl` (7, flagged as leads).
   - **Count it moves:** server tables sourced from client files, about 40 classes.
2. **SERVER-LAYOUT-SLOTS-1 (new).**
   - **What:** per stage and layout group, the slots the server's packets address: enemy spawn points (`cSetInfoEnemy` in the `_e` `.lot` files), gathering points and chests (`cSetInfoOmGather`, `TreasureBox` in `_p`), warps (`OmWarp` `warp_point_id`), NPC sets (`_n`), start positions and connections.
   - **Files:** `.lot` (13,648), `.gpl` (2,054), `preset.lop`, `.stp` (289, XFS), `.scc` (46), `.sal` (297).
   - **Waits on:** 036's wire layouts for `CDataLayoutEnemyData` and the gathering packets, to fix which ids key a slot.
3. **QUEST-PLACEMENTS-1 (new), taking in B2123 XFS-READABLE-1 for rQuestList, rStartPos and rOmKey.**
   - **What:** per quest, its stages, the unit and object sets with their conditions, the flags they test, the markers, the events and the texts. This is the client half a season 2 quest author needs.
   - **Files:** `.qst` (479), `.qmi` (1,086), `.fmi` (191), `.qtd` (1,355), `event_list.evp`, `.omk`.
4. **NAMES-EXPORT-1 (new, small).**
   - **What:** `names export`, written in Rust on the existing `Enricher` lookups. It reproduces `docs/reference/names/names.tsv` (17,077 rows; which tool wrote that file is not verified), for the server's admin views, logs and the startup validation in §3.
   - **Files:** `.gmd` message files (`stage_list.gmd`, item, NPC, enemy, job, area, spot, land names) joined with `.slt`, `.ipa`, `.nll`, `.emg`, `.ndp`, `.ars`, `.fal`.
5. **QUEST-EVENTS-1 (B2010)**, after 036's S2C quest readers.
   - **What:** captured season 2 process states joined to `event_list.evp` and the event archives.
6. **B2161 CI-PUBLISH-1 and B2398** (the user's decisions), so the server pins crate versions. Until then: a git dependency.
7. **The cheap ones:**
   - B2203: the docs line, in this repository.
   - B85's slice: the reference for the document contract and the catalogue.

## Measurements

- **Open items:** `awk 'NR>=580 && NR<=816 && /\[ \]/' specs/037-client-explorer/tasks.md` lists 34; minus B2486, 33.
- **Entry counts per extension:** `rg -c "^[^,]*,[^,]*,<ext>," D:/ddon-data-s2/client/02030004.csv`, giving the counts in §2. `exp` = 0: rPlayerExpTable is a loose file at `nativePC/rom/game_common/param/*.exp`, per its docs page.
- **JSON Schemas:** `ls crates/ddon-cli/schemas | wc -l` = 298.
- **XFS classes:** `rg -l '"xfs"'` over the schemas finds 21, including rQuestList, rStartPos and rOmKey.
- **Typed property names:**
  - rLayout: 160 (jq over `.properties` keys);
  - rShopGoods: typed, including `price`, `stock_num`, `replenish_rate`.
- **Class names in the explorer's sources:** `rg -l -w <class> crates` finds every §2 class except rCraftRecipe (0).

## Not verified

- Whether PC 02030004's loose-file counts match the archive-entry counts above. The docs say "each with a loose twin" but were not re-measured on this client.
- The `rShopGoods` judgement (unread by the shop code) is from the 02020005 docs and is not checked on the PC 2.3 code.
- Whether `mQuestId` in `event_list.evp` is set for most events; EVENTS-PREP-1 said no file maps quest to event.
- Whether B2389's LAE part is done.
- Which tool wrote `names.tsv`.
- **The explorer checkout read is `afcf049`.** Later explorer merges, for example SHADER-ENUM-SMALL-1's, were not read.
- **An older export route exists.** `D:/ddon-data-s2/client/02030004/` (148,556 JSON files) is ddon-extractor's Java output, whose `@class` names show it is the same route Arrowgene's `named_param.ndp.json` came from. Per memory, it is kept only as a baseline until the Rust exports replace it.
