Slots: none.

# Brief: plan-ENRICH-4: `cResPath` links and the enums the reader code proves, in `export --enrich` (037 B2127)

Role: implementer, plan-ENRICH-4. Backlog B2127 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The user's request** (2026-12-04): optional enrichment of the full export, "links to GMD files or name lookups ... or ... a translation of raw numbers to their named enums. This must be a togglable behavior." The user's enum tables were all read from the binary through IDA. Here, names come from DWARF or from the code that reads the field, never from a hand-written list.

**The count:** fields enriched, of the 4,970 field rows. It is 125 on explorer main a78819e (ENRICH-1 to ENRICH-3). **This package moves it by up to 78, toward about 203**, through ENRICH-RESEARCH-1's ranked rows 9 and 8:
- row 9, `cResPath`: 39 rows;
- the rest of row 8, enums whose link the reader code proves: up to 39 rows.

It moves the lead number by 0.

**Read first:**
- ENRICH-3's handoff, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-3/handoff.md`: the enum table's generator `cargo xtask enums`, its source headers, and the next rows;
- ENRICH-RESEARCH-1's report, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-research-1/report.md`: §4 rows 8 and 9, and the coordinator's correction at its end on the 65 enum types outside the bundle's closure.

## Do

1. **Row 9, `cResPath` (39 rows):** a `cResPath` field gets its resolved class name and its path as a link to the exported document, through the resolver the export already uses. A path that resolves to no file goes to `unnamed`.
2. **The rest of row 8:**
   - For each enum-typed or enum-meant field, cite the reader's code (the PS4 address or the DWARF member) that proves the link.
   - Take the names from the generated table, extending `cargo xtask enums` to the enum types it does not cover yet, still from the DWARF-reconstructed headers.
   - A field with no proof is left out and listed.
3. **Rows** (rstest tables in `tests/`, through public entries): one per kind, one unnamed value, and the plain export unchanged.
4. **The numbers:**
   - fields enriched before and after, of 4,970;
   - on ENRICH-1's subset, the values named per kind, and the plain output byte for byte against main's build.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/montage-1` (ENRICH-3's, merged). Start with `git -C D:/ddon-client-explorer-wt/montage-1 switch -c enrich-4 main` (main is 819641f or later).
- **Build on D this time:** C is short, so use the lane's own `target/` on D, with no `CARGO_TARGET_DIR`. Stop and say so if D falls under 60 GB free.
- **Exports:** only ENRICH-1's subset, at most two kept at a time, under your agent worktree's `target/scratch/enrich-4/`. Name them in the handoff for the coordinator to clear.
- **Scratch and handoff files:** anything the handoff cites is committed under `specs/037-client-explorer/research/enrich-4/` on your agent worktree's branch. No exported game text is committed; counts are fine.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - STAGE-IMPORT-1 (model-vertex-1): the stage import, the layouts and `check`'s layout rules;
  - ENEMY-LOOK-1 (stage-readers-1): the enemy export and the material bakes.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The xtask's `check` | about 640 to 1,010 |
| `export` with and without `--enrich` on the subset | about 4 to 8 each |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004`, `D:/DDON-translation` or `D:/ddon-data-s2`.

## Done

- the new rules, with their rows;
- fields enriched before and after, of 4,970, and each field left out with its reason;
- plain `export` unchanged;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-4/handoff.md`, with each gate's seconds and what is left of rows 8 to 10.
