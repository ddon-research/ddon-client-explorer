Slots: none.

# Brief: plan-EVENT-LIST-1: `event list`, the client's event register with each event's archive (037 B2009)

Role: implementer, plan-EVENT-LIST-1. Backlog B2009 (037). Size S. Time box: 1.5 hours. At 1.25 hours, commit and end with a handoff.

IDA: none.

Usage: EVENTS-PREP-1 §2 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/events-prep-1/report.md`) found that a client-only `event list` needs no new reader. Explorer main 827796e has no `event` command; it reads rEventParam as a generated rTbl2 class (`crates/ddon-client/src/tbl2/classes.rs:3506-3560`, `EventParam::V18(Tbl2Body<(), CEventParam>)`, fields `type_`, `stage`, `ev_no`, `flag`, `fname`, `quest_id`, `light_ctrl`, …). Measured (PREP13-037-READY, the explorer's `export` of `rom/base/event/event_list.evp` and a script over it):

- 235 records; `mType` 0 ×35, 1 ×12, 2 ×188; no two records share (`mStage`, `mEvNo`); every `mFname` ends in the record's own `stNNNNevMMM`.
- `rom/event/stNNNN/stNNNNevMMM.arc`: 239 archives; 234 records have theirs, 1 does not (`st0100ev155`, type 2); 5 archives have no record (`st0200ev109`, `st0201ev109`, `st0570ev000`, `st0570ev005`, `st0920ev000`).
- The rules, from the game's code (`sEventManager.cpp`, the recompilation's approximate bodies; cite the functions, not the project): an event's id is its record's index, the first whose (`mStage`, `mEvNo`) match (`sEventManager::getEventID`); its name is `st%04dev%03d` of `mStage`, `mEvNo` (`getEventStage`); `mType` is `cEventParam::EVENT_TYPE` (`rEventParam.h`): `TYPE_CUTIN` 0, `TYPE_MOVIE` 1, `TYPE_FSM` 2; `mFlag` bits are `cEventParam::EVENT_FLAG` (`FLAG_LIGHT1` 1, `FLAG_DUMMY` 2, `FLAG_NO_FSM_SDL` 4, `FLAG_NO_PARTY` 8, `FLAG_CHG_SUB_MIXER` 16, `FLAG_ON_STG_BGM` 32, `FLAG_ON_BTL_BGM` 64).

Out of scope, split: `stage events <no>` (B2009's second command: `_fsm.sce` trigger areas → `exe_stNNNNevMMM.fsm` → `CallFsmEvent`'s `mStageNo`/`mEventNo`). EVENTS-PREP-1 found only the process name in the 31 stage FSMs and left the parameter values undecoded, so it needs its own measurement; the handoff files it (STAGE-EVENTS-1).

## Where you work

An explorer lane the coordinator names; a new branch `event-list-1` from main. The explorer's `AGENTS.md` is binding (comments state what the code does; no project, package or count in them). Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Measure first:** confirm the counts above through the explorer (an `export` of the `.evp`), and that `getEventID`'s first-match rule and the record index agree on all 235 (no duplicate pair).
2. **Domain** (`crates/ddon-client`, a new `event_list.rs`): `EventType` and `EventFlags` typed from the cited enums (an unknown type kept as its number, unknown bits kept); `Event { id, stage, number, name, kind, flags, fname }` built from an `EventParam`'s records in file order; the archive path `event/stNNNN/stNNNNevMMM.arc` under `rom`; refusal of an `Unknown` version.
3. **Command** `event list [--rom <dir>]` (`crates/ddon-cli/src/event.rs`, a `Command::Event` line in `lib.rs`): the client folder from `Context` when `--rom` is absent; reads `base/event/event_list.evp` through `context.files.read`; lists `rom/event` once through `context.files.walk` for the archives (no new `Context` field); prints one tab-separated line per event (id, name, type name, flags, fname, `archive` or `no archive`), then the archives with no record, then the totals. Exit 0; a missing `.evp` is an input failure.
4. **Tests** (rstest tables through `ddon_cli::run` with a fake `Context`, synthetic `.evp` written with the schema): no record; one; many; each `EVENT_TYPE` and an unknown type; each flag and unknown bits; a record with and without its archive; an archive with no record; two records with the same pair (the first keeps the id the game finds, the second is listed and warned); a version with no layout (refused); no client folder (unavailable). Domain rows in `crates/ddon-client/tests/event_list.rs`.
5. **Conformance** (a new `crates/ddon-cli/tests/conformance/event.rs` and its `families!`/`mod` line): 235 events, types 35/12/188, 234 with archives, 1 without (`st0100ev155`), 5 archives with no record.

## Files

New `crates/ddon-client/src/event_list.rs`, its `lib.rs` line; new `crates/ddon-cli/src/event.rs`, `crates/ddon-cli/src/lib.rs` (the command line and its match arm); new `crates/ddon-client/tests/event_list.rs`, `crates/ddon-cli/tests/events.rs`, `crates/ddon-cli/tests/conformance/event.rs`; README's command row. Overlap: `ddon-cli/src/lib.rs` and `ddon-client/src/lib.rs` take one line each (LAYOUT-GROUP-1 edits `ddon-client/src/lib.rs`; a one-line merge); `conformance/main.rs` only for the `mod` line (TABLES-REST-1 and LAYOUT-GROUP-1 edit its ratchet line). No overlap with TEXTURE-RESOLVE-1 or MATERIAL-BLEND-1. `tbl2/classes.rs` is read only (TABLES-REST-1 regenerates it; `CEventParam` is unchanged on its branch).

## Gates

The explorer's `cargo xtask check` with the client folder set; release conformance.

## Done

`event list` over the client prints 235 events (35 cutin, 12 movie, 188 FSM), 234 with archives and `st0100ev155` without, and the 5 archives with no record; the rows; the conformance family; STAGE-EVENTS-1 filed in the handoff; a handoff with the tip. Before EVENT-RESOLVE-1 (B1983), which lists from it.
