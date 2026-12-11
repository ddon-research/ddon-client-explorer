Slots: none.

# Brief: plan-LAST-READERS-1: the last twelve unread classes outside TYPED-STREAM-1 read and written back (037 B97 and B2073; plan-P1 and plan-P5 of plan-RETHINK-037)

Role: implementer, plan-LAST-READERS-1. Backlog B97, then B2073 (037). Size L, in turns of 3 hours: at 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 291; 273 since FIXED-RECORDS-1 (explorer main 388a6f2), 18 unread (776 files). TYPED-STREAM-1 (lane font-read-1) holds six of them. This package takes the other twelve, to 285 (279 with TYPED-STREAM-1's, then 291 less what stays refused). The plan is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md` (packages plan-P1 and plan-P5).

The three reader packages before you each did their classes in under an hour by writing each module from the game's `save` (a straight line of writes) and checking it against its `load`. Their handoffs are your shape to copy: `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a34bfe16b04309ada/specs/037-client-explorer/research/fixed-records-1/handoff.md` (this lane's last package) and `.../agent-a8143f3ef107f0b62/specs/037-client-explorer/research/stream-payload-1/handoff.md`.

## The classes, in this order

1. **plan-P1's six (B97):** rPlantTree (34), rEmoteGroup, rNPCEmoMyRoom, rNPCMotMyRoom, rNPCMotionSet, rPartnerPawnTalk (1 each). The plan meant them for the table generator (`xtask/src/tbl2/**`: a counted loop whose count is an earlier read). Choose by what is faster: extend the generator once if four or more fit it, otherwise one hand module per class from its `save`, as the packages before you did.
2. **plan-P5's singles (B2073):** rAbilityList, rSoundBossBgm, rMagicCommandList, rWeatherInfoTbl, rPriorityThink (1 file each), one module each from its `save`.
3. **rPawnAIAction last.** Its record has no `load` body in any source; the ELF holds it. Which source may decide its layout is the user's open decision (D3). Do not guess a layout: report what the ELF's code and the file show and stop there.

**Stop rule:** a class past one hour of its own goes to the handoff with what blocks it, and you take the next.

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/montage-1` (idle and clean; its `target/` in the lane is warm, 31 GB): `git -C D:/ddon-client-explorer-wt/montage-1 switch -c last-readers-1 main` (main is 388a6f2 or later). No `CARGO_TARGET_DIR`. D has 77 GB free: stop and say so under 30 GB. Scratch goes under your agent worktree's `target/scratch/last-readers-1/`; anything a handoff cites is committed under `specs/037-client-explorer/research/last-readers-1/` on your agent worktree's branch.

The explorer's `AGENTS.md` binds you (its Commands and Tests sections as on main): the domain takes bytes and reads no file; a layout cites its source by header or function; comments state what the code is now, with no reference to the reconstructor, task ids or provenance; tests in `tests/`, rstest tables, through public entries; no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file. Facts: the loads and saves in `D:/ddon-data-s2/recompilation/src/` (read only), the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/`, the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/`. **PS4:** `Ps4Route::Same` where the load reads only fixed-width values with no pointer in the file, said per class; otherwise `Refused { what, why }` by name.

Per class: the module, its registry lines, its rows (no record, one, many; a count past the file refused; an unknown version), one conformance row over named files in its family, and `verify` N of N; commit; next. Remove the class's line from `crates/ddon-cli/tests/conformance/unread.txt` (and the stale lines of classes main now reads).

## Gates (each with its seconds)

`cargo xtask check` (146 to 460 s, no client suite); `cargo xtask conformance <families touched>` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (seconds); `verify` from the release CLI (54 to 140 s; the release build after a change to `ddon-client` costs about 525 s, so build it once per two or three classes); your rows. Never the unfiltered `conformance`. TYPED-STREAM-1 adds six classes in another lane at the same time: merge main before you hand back.

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. Commit after each class.

## Done

Per class N of N in `verify` and its PS4 route; rPawnAIAction's report; the lead number before and after and the unread files left; the tip holding main with its `git merge-tree --write-tree main HEAD`; the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/last-readers-1/handoff.md` (if refused, commit it on your agent worktree's branch and name the commit), with each gate's seconds and no proposal that names no count it moves.
