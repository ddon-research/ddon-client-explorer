Slots: none.

# Brief: plan-REGIONS-SMALL-1: six framed classes' byte regions become fields (037 B2094; plan-P6 of plan-RETHINK-037, the small classes first)

Role: implementer, plan-REGIONS-SMALL-1. Backlog B2094 (037), its first package. Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 291; 285 on explorer main 80b83c7. **This package moves it by 0.** It moves plan-P6's count, **classes framed: 8 → up to 2**. A framed class reads and writes back its files byte for byte, but keeps a region to the file's end as bytes: its model is not yet fields. The measure is `verify`'s lead line (`... classes framed 8`), from LEDGER-1 (B2093).

LEDGER-1's table: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/ledger-1/handoff.md`, "the 8 framed classes, with each region's bytes over every file". The coordinator orders by region bytes, smallest first, so each class is cheap and the count moves soonest. rMaterial (43.6 MB over 14,122 files) and rMotionList (380.8 MB) each get a package of their own after this one.

## The classes, in this order (the region's bytes over every file, its share of the files)

1. rSoundDirectionalSet: 1 file, 72 bytes (0.209).
2. rSoundCurveSet: 1 file, 7,464 bytes (0.076).
3. rRigidBody: 83 files, 32,688 bytes (0.228); its region is `V77de39d8.parameters`.
4. rDDOModelMontageEm: 336 files, 520,128 bytes (0.972).
5. rArchiveListArray: 256 files, 2,311,436 bytes (0.843).
6. rDDOModelMontage: 2,038 files, 7,593,120 bytes (0.982).

The modules are `sound_set.rs`, `rigid_body.rs`, `montage_em.rs`, `archive_list.rs` and `montage.rs` under `crates/ddon-client/src/`; each declares its region with the resource attribute's `region = ...`.

- **Interpret as the class's own `load` does.** Each region becomes fields as far as that `load` interprets it.
- **A buffer the load copies whole stays a named payload with its length.** It is a payload, not a region. Then the class is no longer framed, because its bytes have a name and a length.
- **Write-back stays byte for byte.** The class's `verify` line keeps N of N, and carried files stay 0.

**Stop rule:** a class past one hour of its own goes to the handoff with what blocks it, and you take the next.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/font-read-1` (idle, clean, merged; its `target/` is warm, 33 GB). Start the branch there: `git -C D:/ddon-client-explorer-wt/font-read-1 switch -c regions-small-1 main` (main is 80b83c7 or later).
- **Build and disk:** no `CARGO_TARGET_DIR`. D has about 71 GB free: stop and say so under 30 GB.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/regions-small-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/regions-small-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a layout cites its source by header or function;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Facts, all read only:**
  - the loads and saves in `D:/ddon-data-s2/recompilation/src/`;
  - the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/`;
  - the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/`.
- **Per class:**
  - the fields;
  - its rows: the fields of a named file; a region shorter or longer than its count, refused by name;
  - `verify` N of N, with its level `load-deep`;
  - a commit, then the next class.
- **Other lanes:** LAST-READERS-2 works in lane montage-1 on other classes at the same time. Merge main before you hand back.

## Gates (each with its seconds)

| Gate | Seconds |
|---|---|
| `cargo xtask check` (no client suite) | 140 to 460 |
| `cargo xtask conformance <families touched>`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | seconds to minutes |
| `verify` from the release CLI (`cargo run --release --locked -p ddon-cli -- verify D:/DDON_02030004/nativePC/rom`) | 54 to 140 |
| Your rows | seconds |

- The release build after a change to `ddon-client` costs about 525 s: build it once per two or three classes.
- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- per class: the fields, `verify` N of N and its level;
- `verify`'s lead line before and after (classes framed, and classes read, which stays 285 or more);
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-small-1/handoff.md`, with each gate's seconds;
- no proposal that names no count it moves.
