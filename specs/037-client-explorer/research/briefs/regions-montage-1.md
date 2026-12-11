Slots: none.

# Brief: plan-REGIONS-MONTAGE-1: rDDOModelMontage's byte region becomes fields (037 B2094)

Role: implementer, plan-REGIONS-MONTAGE-1. Backlog B2094 (037). Size S-M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

## Why

**The count:** this package moves plan-P6's count, classes framed, **from 3 to 2**. It moves the lead number (classes read and written back) by 0.

**Where the class stands:** REGIONS-SMALL-1 turned five framed classes into fields and was cut short before rDDOModelMontage (2,038 files, 7,593,120 region bytes). Its handoff, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-small-1/handoff.md` (read it whole, with its `scripts/`), measured the class's layout over all 2,038 files. It has the same pattern as rDDOModelMontageEm, which REGIONS-SMALL-1 finished:
- tables at 16-byte boundaries, or straight after the one before;
- zero gaps;
- ending at the file's end.

**Why it is bigger than its sibling:** `montage/color.rs`, `montage/parts.rs` and the CLI's `src/model/colors.rs` (the glTF colours) read its bytes directly. NPC-EXPORT-1 (explorer main 143ed91) now uses the montage colours too.

## Do

1. Model the region as fields, following `montage_em.rs`. A buffer the load copies whole stays a named payload with its length.
2. Move the three readers of its bytes onto the fields, with no change to the glTF colours. As the check:
   - `npc export 5` writes the same glTF before and after, byte for byte;
   - the `montage_color` conformance family passes.
3. Rows:
   - the fields of a named file;
   - a table of another length than its count, refused by name.
4. `verify`: 2,038 of 2,038 read and written back, with level `load-deep`, and the lead line's classes framed at 2.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/font-read-1`, which holds REGIONS-SMALL-1's work. Its build is warm, 33 GB on D.
- **Starting the branch:** wait until `git -C D:/ddon-client-explorer branch --merged main` lists `regions-small-1`; the coordinator merges it first. Then `git -C D:/ddon-client-explorer-wt/font-read-1 switch -c regions-montage-1 main`.
- **Build settings:** no `CARGO_TARGET_DIR`. D has about 65 GB free: stop and say so under 30 GB.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/regions-montage-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/regions-montage-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a layout cites its source by header or function;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.

## Gates

| Gate | Seconds |
|---|---|
| The xtask's `check` | about 390 |
| `cargo xtask conformance montage_color parts`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 45 |
| `verify` from the release CLI | about 130 |
| `npc export 5`, before and after | about 45 each |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the fields;
- `verify` 2,038 of 2,038 at `load-deep`;
- classes framed 3 to 2;
- `npc export 5`'s glTF unchanged;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-montage-1/handoff.md`, with each gate's seconds.
