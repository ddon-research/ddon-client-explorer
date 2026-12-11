Slots: none.

# Brief: plan-ENRICH-3: message text for index fields, and the enums DWARF types, in `export --enrich` (037 B2127)

Role: implementer, plan-ENRICH-3. Backlog B2127 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The user's request** (2026-12-04): optional enrichment of the full export, "links to GMD files or name lookups for items and NPCs etc. or ... a translation of raw numbers to their named enums. This must be a togglable behavior." On enums, the user also said: "there are no "hand-written" tables ... I wrote everything by basing it on the IDA dumps."

**The count:** fields enriched, of the 4,970 field rows. It is 101 on explorer main 7214594 (ENRICH-1 and ENRICH-2). **This package moves it by up to 36, to about 137**, through ENRICH-RESEARCH-1's ranked rows 6 and 8. It moves the lead number by 0.

**Read first:**
- ENRICH-2's handoff, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-2/handoff.md`: its rules, its left-out rows and its "Next package";
- ENRICH-RESEARCH-1's report, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-research-1/report.md`: §4 rows 6 and 8, and the coordinator's correction at its end.

## Do

1. **Row 6, message text for index fields (31 rows):**
   - Build a table of GMD paths per class, each entry citing the reader or the file naming that gives it. Example: `rAcquirement::cNormalSkillData::mMsgIndex` reads `normal_skill_name_<job>.gmd`, with the job taken from the file's name.
   - Use the `At::Index` lookup and the message-file cache that are in place.
   - This should also name the 10 skill rows ENRICH-2 left out; say how many it names.
2. **Row 8, enums DWARF types (5 rows first):**
   - A field whose DWARF type is an enum gets the enumerator's name for its value. The names come from the season 2 PS4 ELF's DWARF, never from a hand-written table, through a generated table the explorer carries. Its generator and the ELF's identity (path and SHA-256 from the repository's `AGENTS.md` Facts) are stated in the handoff.
   - Then, as time allows, the fields whose enum the reader code proves (up to 44). Each names the reader's address or DIE, or it is left out.
   - A value with no enumerator goes to the `unnamed` lines.
3. **For every lookup:**
   - it cites the class, table, GMD key or DIE it uses;
   - a value with no entry is never guessed;
   - a field whose value is not the key its name suggests is left out, and the handoff says why.
4. **Rows** (rstest tables in `tests/`, through public entries): one per lookup kind with a known value, one unnamed value, and the plain export unchanged.
5. **The numbers:**
   - fields enriched before and after, of 4,970;
   - on ENRICH-1's subset (base, game_common, quest, stage/st0100/lot), the values named per kind, and the plain output byte for byte against the base build.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/montage-1` (ENRICH-2's, merged). Start with `git -C D:/ddon-client-explorer-wt/montage-1 switch -c enrich-3 main` (main is 7214594 or later).
- **Build:** set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/<your agent worktree>/target/explorer-target` for every cargo call in the lane, the xtask's `check` included. Stop and say so if C has under 100 GB free.
- **Exports:** only ENRICH-1's subset, never the whole client. Write them under your agent worktree's `target/scratch/enrich-3/`, at most two exports kept at a time, and name them in the handoff for the coordinator to clear. Never delete files by hand.
- **Scratch and handoff files:** anything the handoff cites is committed under `specs/037-client-explorer/research/enrich-3/` on your agent worktree's branch. No exported game text is committed; counts are fine.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - SKINNED-BOUNDS-1 (stage-readers-1): model import's bounds;
  - STAGE-EXPORT-1 (model-vertex-1): the stage export and the scene assembler;
  - DME-COLOR-1, if it starts: the enemy export's montage colours.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The xtask's `check` | about 440 to 730 |
| `export` with and without `--enrich` on the subset | about 4 to 8 each |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004`, `D:/DDON-translation` or `D:/ddon-data-s2`.

## Done

- the new rules, with their rows;
- fields enriched before and after, of 4,970, and each field left out with its reason;
- plain `export` unchanged;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-3/handoff.md`, with each gate's seconds and the next rows (9, `cResPath`; the rest of 8).
