Slots: none.

# Brief: plan-ENRICH-2: item, NPC, enemy, job, area, spot, land and skill names in `export --enrich` (037 B2127)

Role: implementer, plan-ENRICH-2. Backlog B2127 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The user's request** (2026-12-04): optional enrichment of the full export, "links to GMD files or name lookups for items and NPCs etc. or ... a translation of raw numbers to their named enums. This must be a togglable behavior."

**The count:** fields enriched, of the 4,970 field rows. ENRICH-1 (merging to explorer main) built:
- the switch `export --enrich <rom> [--translation <csv>]`;
- the `enriched` section;
- the shared cache;
- 57 rules: 31 stage fields and 26 quest fields.

**This package moves the count by up to 61, from 57 toward 118**, through ENRICH-RESEARCH-1's ranked rows 4, 5 and 7. It moves the lead number by 0.

**Read first:**
- ENRICH-1's handoff, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-1/handoff.md` (its rules, the cache, the report lines, the measurement);
- ENRICH-RESEARCH-1's report, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-research-1/report.md` (§1's lookup table and §4's ranked list), with its `out/`.

## Do

1. **Row 4, item, NPC, enemy and job names (27 rows):**
   - items through rItemList `NameId`, then `item_name.gmd`, with `item_info.gmd` as the description;
   - NPCs through rNpcLedgerList `name_id`, then `npc_name.gmd`;
   - enemies through rEnemyGroup, then `msg_index`;
   - jobs through `job_name.gmd`, message by id.
2. **Row 5, area, spot and land names (24 rows):**
   - areas through `area_list.gmd`, key `AREA_NAME_<id>`;
   - spots through `spot_name.gmd`, key `SPOT_NAME_<id>`;
   - lands through `land_name.gmd`, message (id − 1);
   - area ids by stage number through rAreaInfoStage, where a field holds a stage number but means its area.
3. **Row 7, skill names (10 rows):** through the skill GMD the report names.
4. **For every lookup:**
   - it cites the class, table or GMD key it uses;
   - a value with no entry goes to the export's `unnamed` lines, never guessed;
   - a field whose value is not the key its name suggests (as cSetInfoOmWarp's bitsets were) is left out, and the handoff says why.
5. **Rows (rstest tables in `tests/`, through public entries):** one per lookup kind with a known value, one unnamed value, and the plain export unchanged.
6. **The numbers:**
   - fields enriched before and after, of 4,970;
   - on ENRICH-1's subset (base, game_common, quest, stage/st0100/lot), the values named per kind and the plain output byte for byte against the base build.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/montage-1` (ENRICH-1's lane). Start the branch there once the coordinator has merged enrich-1: `git -C D:/ddon-client-explorer-wt/montage-1 switch -c enrich-2 main`.
- **Build:** set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/<your agent worktree>/target/explorer-target` for every cargo call in the lane, the xtask's `check` included. Stop and say so if C has under 100 GB free.
- **Exports:** only ENRICH-1's subset, never the whole client (the whole client's export is 62 GB). Write them under your agent worktree's `target/scratch/enrich-2/`, and name them in the handoff for the coordinator to clear. Never delete files by hand.
- **Scratch and handoff files:** anything the handoff cites is committed under `specs/037-client-explorer/research/enrich-2/` on your agent worktree's branch. No exported game text is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - ENEMY-EXPORT-1 (model-vertex-1): the NPC assembler and the `.dme` edges;
  - MODEL-IMPORT-FOLLOWUPS-1 (stage-readers-1): model import;
  - REGIONS-MOTION-1's last step (font-read-1): rMotionList and the verify ledger's tests.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The xtask's `check` | about 440 to 1,000 |
| `export` with and without `--enrich` on the subset | about 5 to 30 each |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004`, `D:/DDON-translation` or `D:/ddon-data-s2`.

## Done

- the new rules, with their rows;
- fields enriched before and after, of 4,970, and each field left out with its reason;
- plain `export` unchanged;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-2/handoff.md`, with each gate's seconds and the next rows (6, message text for index fields; 8, DWARF-typed enums) as the next package.
