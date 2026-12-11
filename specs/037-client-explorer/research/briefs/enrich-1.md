Slots: none.

# Brief: plan-ENRICH-1: `export --enrich`, the enriched section, the GMD cache, and the stage and quest names (037 B2127)

Role: implementer, plan-ENRICH-1. Backlog B2127 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The user's request** (2026-12-04): "After adding read/write support for all client resources in season 2, I want you to run a researcher and check on the kind of metadata we can use to optionally enrich the full export dump like I did in ddon-extractor. Usually I added links to GMD files or name lookups for items and NPCs etc. or added a translation of raw numbers to their named enums. This must be a togglable behavior."

**When:** goal A, every class with files read and written back, is reached with LAST-READERS-3 (295 of 295). The user's ruling D1 resumes feature work at goal A.

**The count:** fields enriched, of the 4,970 field rows ENRICH-RESEARCH-1 counted. It is 0 now. **This package moves it to 32, and to 59 if the quest names fit.** It moves the lead number (classes read and written back) by 0.

**The research:** ENRICH-RESEARCH-1's report (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-research-1/report.md`; read it whole, with its `scripts/` and `out/`). Its §3 (design) and §4 rows 1 to 3 are this package. One correction to that report:
- The extractor's 65 enum types outside the bundle are **not** hand-written tables. The user wrote them from the IDA dumps.
- They are DWARF enums in the PS4 ELF (their enumerators are in `.debug_str`, for example `AIPAWN_ACT_GROUP_ATK_PHYS` at 0x2ed378e5).
- They are not this package, but nothing you write may call them unproven or hand-made.

## Do

1. **The switch:**
   - `export --enrich <client folder> [--translation <csv>]` turns enrichment on;
   - without the flag, `export`'s output is byte for byte what it is today;
   - `import` and `check` never read the enriched section.
2. **The section:**
   - one optional `enriched` field per document, keyed by the document path `Located` prints in errors (for example `data.tbl2.event_param.V18.records[0].stage`), each value a small object naming what the raw value stands for;
   - it follows rMaterial's `named` precedent: the JSON Schema gains one optional property, and `deny_unknown_fields` stays.
3. **The cache:**
   - GMD files are read lazily, once, by path, with lookup by index and by key, shared across the export's rayon workers;
   - so are the tables a lookup needs (rStageList for stages).
   - The domain takes bytes; the CLI reads the files.
   - `--translation` adds the English text from the user's CSV (`D:/DDON-translation/gmd.csv`, ddon-extractor's source) beside the Japanese, keyed as the extractor keys it.
4. **Stage names (report row 2, 32 rows):** every field the report lists as a stage number gets its stage name through rStageList and `stage_list.gmd`.
5. **Quest names (row 3, 27 rows),** if time allows: through each quest's `quest_info/qN_00.gmd`, message 0.
6. **Rows (rstest tables in `tests/`, through public entries):**
   - export without `--enrich` writes no `enriched` section;
   - export with it names a known stage, or a known quest;
   - a value with no entry is left out of the section, and named in the export's completeness lines rather than guessed;
   - `import` of an enriched document gives the same bytes as of the plain one.
7. **The numbers:**
   - fields enriched before and after, of 4,970;
   - `export --enrich` over the whole client, wall time against plain `export`.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/montage-1`, LAST-READERS-3's lane, with a warm build.
- **Starting the branch:** wait until `git -C D:/ddon-client-explorer branch --merged main` lists `last-readers-3`; the coordinator merges it first. Then `git -C D:/ddon-client-explorer-wt/montage-1 switch -c enrich-1 main`.
- **Build and disk:** no `CARGO_TARGET_DIR`. D is near 34 GB free: stop and say so under 30 GB. Write the whole-client export to a scratch folder on C, under your agent worktree's `target/scratch/enrich-1/`, and delete it through `cargo clean`-style tooling only, never by hand. If it would not fit, export a subset and say which.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/enrich-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/enrich-1/` on your agent worktree's branch. No exported game text is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - REGIONS-MATERIAL-1 (verify-unread-1): `material.rs`;
  - REGIONS-MOTION-1 (font-read-1): `motion_list.rs`;
  - FACE-SHAPE-1 (model-vertex-1): npc and model edit.

  If you touch the export's driver, merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The xtask's `check` | about 450 to 1,000 |
| `export` with and without `--enrich` over the client | measure it |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004`, `D:/DDON-translation` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the switch, the section and the cache, with their rows;
- stage names (and quest names if they fit), with fields enriched before and after, of 4,970;
- plain `export` unchanged, byte for byte;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-1/handoff.md`, with each gate's seconds and the next rows of the report's ranked list as the next package.
