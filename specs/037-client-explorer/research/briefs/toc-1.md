Slots: none.

# Brief: plan-TOC-1: archive tables read from their prefix, single-entry reads, and the client index timed, for the GUI's tree (037 B2153)

Role: implementer, plan-TOC-1. Backlog B2153 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

## Why

**The user lifted the GUI hold on 2026-12-04**, with egui's look and sound included. The GUI's resource mode needs a tree of the whole client that opens fast and reads one entry without reading its whole archive: 410 archives are over 20 MB, and 7 are over 100 MB.

GUI-PATHWAY-1's report (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/report.md`, package 2) and GUI-RESEARCH-1's §4 name what is left of TOC-1. TEXTURE-RESOLVE-1 already landed the client index (4844a44).

**The count:** moves none of 037's counts. It is the GUI tree's base.

## Do

1. **Measure first:** the client index's build time and memory, over `D:/DDON_02030004/nativePC/rom` (319,556 archive entries, 18,918 `.arc`), warm and cold. Say what dominates.
2. **Archive tables from the prefix:** `ddon_client_fs` reads an archive's entry table from its first bytes only, never the whole file, with a row on a large archive (byte counts read, against the file's size).
3. **Single-entry reads:** read and decompress one entry by its table record, with rows for a compressed and a stored entry.
4. **The index for the tree:** if the build is slow, make it incremental or cacheable (keyed on the archives' sizes and times), so the GUI opens in seconds. Say the before and after.
   - Keep the domain free of file access: the reading stays in `ddon-client-fs`.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/verify-unread-1` (idle; its branch is merged). Start with `git -C D:/ddon-client-explorer-wt/verify-unread-1 switch -c toc-1 main` (main is 79494df or later).
- **Build on D:** use the lane's own `target/` on D, with no `CARGO_TARGET_DIR`. Stop and say so if D falls under 60 GB free.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/toc-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/toc-1/` on your agent worktree's branch. No game file is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - STAGE-2 (model-vertex-1): the stage export and import;
  - ENRICH-4 (montage-1): export's enrichment;
  - RENDER-0 (nav-read-1): the new `ddon-render` crate.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The index measured, before and after | report it |
| `cargo xtask conformance archive`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | measure it |
| The xtask's `check` | about 320 to 810 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the index's time and memory before and after;
- prefix table reads and single-entry reads, with their rows;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/toc-1/handoff.md`, with each gate's seconds.
