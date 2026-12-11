Slots: none.

# Brief: plan-LAST-READERS-2: five of the last six unread classes read and written back (037 B2073; plan-P5 of plan-RETHINK-037)

Role: implementer, plan-LAST-READERS-2. Backlog B2073 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 291; **285** on explorer main 80b83c7. **This package moves it by up to 5, to 290.** rPawnAIAction stays unread until the user's decision D3.

LAST-READERS-1 did six classes and was cut short at the weekly limit. Its handoff is your starting point: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/last-readers-1/handoff.md`; read it whole. Beside it are `size_probe.py` (the 32-bit record sizes for `nSizeBinary`, derived from each header with four-byte pointers) and `abl_probe.py`.

## The classes, in this order

1. **rSoundBossBgm, rAbilityList and rMagicCommandList (+3).**
   - They are written on branch `last-readers-1-wip` (58ba2c397ff8), but not registered, so their test file does not build. Register them, build, and check them.
   - **rAbilityList:** it keeps `BufferNeedSize` as a stored field, because the derived sizes give 72,476 and the file holds 98,728. Keep it stored unless its `save` computes it from something you can read.
2. **rWeatherInfoTbl and rPriorityThink (+1 each).** Both read a list whose element class a DTI id chooses (`readMtArrayEx`): 5 command classes for the first, 49 for the second.
   - Build that list reader once, shared by both.
   - The element classes' layouts come from their `load`/`save` in the recompilation sources and from the DWARF layouts.
   - rPriorityThink is the one LAST-READERS-1 expected past one hour by hand. Do rWeatherInfoTbl first; it proves the list reader.
3. **rPawnAIAction: not this package.** It waits on D3.

**Stop rule:** a class past one hour of its own goes to the handoff with what blocks it, and you take the next.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/montage-1` (idle and clean, its `target/` warm). Start the branch there:
  - `git -C D:/ddon-client-explorer-wt/montage-1 switch -c last-readers-2 main` (main is 80b83c7 or later);
  - then `git -C D:/ddon-client-explorer-wt/montage-1 merge last-readers-1-wip`.
- **Build and disk:** no `CARGO_TARGET_DIR`. D has about 71 GB free: stop and say so under 30 GB.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/last-readers-2/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/last-readers-2/` on your agent worktree's branch.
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
- **PS4:** `Ps4Route::Same` where the load reads only fixed-width values with no pointer in the file, said per class. Otherwise `Refused { what, why }`, by name, as LAST-READERS-1 did for `nSizeBinary`.
- **Per class:**
  - the module and its registry lines;
  - its rows: no record, one, many; a count past the file, refused; an unknown version;
  - one conformance row over named files in its family;
  - `verify` N of N;
  - its line removed from `crates/ddon-cli/tests/conformance/unread.txt`;
  - a commit, then the next class.
- **Test rows that name an unread class:** a catalog row's "class without a reader" (`crates/ddon-client/tests/catalog.rs`) is `paa` (rPawnAIAction). Keep it on a class you do not read.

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

- per class: N of N in `verify`, and its PS4 route;
- the lead number before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/last-readers-2/handoff.md` (if refused, commit it on your agent worktree's branch and name the commit), with each gate's seconds;
- no proposal that names no count it moves.
