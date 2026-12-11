Slots: none.

# Brief: plan-ENRICH-5: row 8's enum fields proven at their readers' code, first half (037 B2127)

Role: implementer (IDA variant), plan-ENRICH-5. Backlog B2127 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

## Why

**The user's request** (2026-12-04): optional enrichment of the full export, including "a translation of raw numbers to their named enums", as a togglable behaviour. Names come from DWARF, and a field's link to its enum from the code that reads it, never from a hand-written list.

**The count:** fields enriched, of the 4,970 field rows: 170 on explorer main (ENRICH-4). **This package moves it by up to about 20**, the first half of the 39 row-8 fields ENRICH-4 left out for lack of a reader's proof.

**Read first:** ENRICH-4's handoff, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-4/handoff.md`. Read it with `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section <file> 'Row 8: what is left out, and why'`, then the sections `The rules (explorer)` and `Next`. It has the 39 fields, the `ENUMS` table and the `enumerated` rule they extend.

## Do

1. **In this order, as far as the time box goes:**
   - the Enemy group (11 fields);
   - Shops (3);
   - Sound and events (5);
   - Quests and scenarios (5).
2. **For each field,** find in IDA the function that reads, compares, switches on or converts the field: the resource's load or its consumer. Use the 02020005 database's DWARF names; the PC 03040008 database is a lead only. Cite the function's address and the instruction that proves the field is used as that enum.
   - Add one `ENUMS` name, from `cargo xtask enums` over the DWARF-reconstructed headers, and one `enumerated` rule.
   - A field with no such read is left out and listed with what you looked at.
   - About 10 minutes a field; move on at 15.
3. **Rows:** one per new rule's kind, in the existing rstest tables. Plain `export` stays byte for byte unchanged.
4. **The numbers:** fields enriched before and after, of 4,970; and the fields left for ENRICH-6 (the second half: scheduler, properties, items, layouts and UI).

## Where you work

- **The lane:** the explorer is its own repository. Use `D:/ddon-client-explorer-wt/montage-1`: `git -C D:/ddon-client-explorer-wt/montage-1 switch -c enrich-5 main`, where main is 70627b9 or later.
- **Build on D,** with the lane's own `target/` and no `CARGO_TARGET_DIR`. Stop and say so if D falls under 60 GB free.
- **IDA:** your MCP server, headless, on a private copy of `D:/research/DDON-binaries/IDA9.5/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.i64` under your worktree's `target/ida/`. It is read-only: never rename, retype, comment or save.
- **Exports:** only ENRICH-1's subset, at most two kept at a time, under your agent worktree's `target/scratch/enrich-5/`.
- **Files and handoff:** anything the handoff cites is committed under `specs/037-client-explorer/research/enrich-5/` on your agent worktree's branch. Commit no exported game text.
- **The explorer's `AGENTS.md` binds you,** its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor or task ids;
  - tests go in `tests/` as rstest tables;
  - no `unwrap`, and no `#[cfg(test)]` in `src/`.
- **Other lanes:** STAGE-2 (stage import and layouts) and LIB-API-1 (manifests, `deny.toml`, `clippy.toml`, xtask's guards, crate docs) run beside you. Keep out of their files, and merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `export` with and without `--enrich` on the subset | about 4 to 8 each |
| The xtask's `check` | about 640 to 1,010 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing.
- Never write into `D:/DDON_02030004`, `D:/DDON-translation` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the new rules, each with its address;
- fields enriched before and after, of 4,970, and each field left out with its reason;
- plain `export` unchanged;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-5/handoff.md`, with each gate's seconds.
