Slots: none.

# Brief: plan-RETHINK-037 research: every resource class of the season 2 client, whether it reads and writes back, and every route to all of them (037 B2086)

Role: researcher, plan-RETHINK-037. Backlog B2086 (037). Read-only. Time box: 75 minutes. Write your census section within the first 30 minutes and keep the report current, so the planner beside you can read it.

IDA: none.

## Why

The user, 2026-12-03: "I feel like we are chasing small increments again and got lost in all the small changes each subagent proposes." Then: "I want you to creatively rethink from scratch how to reach our goal of supporting all read/write roundtrips for all resources first in the season 2 client build. Spawn a new researcher and planner to achieve this goal as fast as possible."

The goal: for every resource class in the season 2 PC client (`D:/DDON_02030004/nativePC/rom`, read-only), the explorer (`D:/ddon-client-explorer`, main 130723b, a Rust workspace; its `AGENTS.md` and README describe it) reads each file and writes it back byte for byte. "First" means this comes before the features built on top (model, texture, motion and scene export and import).

Lately the explorer's work went mostly into those features (Leo's export, shaders, motions, stage dependencies), while the count of classes with no reader stands at 31. You are asked for the measured state and for every route to the goal, with numbers.

## Fresh eyes: what you do not read

Do not read, until your report is written: the open backlog in `specs/037-client-explorer/tasks.md` (anything under `## Backlog`), the roadmaps, earlier briefs under `specs/037-client-explorer/research/briefs/`, or earlier `research/prep*/` drafts. They hold the current plan.

You may read: the explorer's code, tests and docs; the client docs in `D:/ddon-data-s2/docs` (read-only; never write there); the client's files; the reconstructor (this repository: the PS4 build's reconstructed `load` and `save` bodies in the golden bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974`, its harness under `crates/reconstructor-harness/`, `resources/format-census.txt`, `docs/`); the done packages' Status lines in `tasks.md` above `## Backlog` (history: what each cost and delivered).

## Do

1. **The census (first 30 minutes).** One table, one row per resource class the client holds (by extension and class id; say how you count classes and where the "290" comes from): files loose and inside archives, bytes; whether the explorer reads it; whether it writes it back byte for byte, over how many of its files (the explorer's own `verify` and its conformance suite say; the "unread" guard is `the_classes_with_files_and_no_reader_only_fall` in `crates/ddon-cli/tests/conformance/main.rs`); whether the read is typed (values a user can edit) or the bytes are only carried. Then the totals: classes and files at each level, and the list of classes not at the goal, largest first, each with what is missing. Use an existing release build if one fits (`C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release`); at most one release build of the CLI from `D:/ddon-client-explorer` into that target folder, nothing else.
2. **What a class costs, and why.** From the code and the done packages: how the existing readers were made (by hand from the docs, generated from a table, generic rTbl2 or XFS readers, derived from the reconstructed PS4 `load`), how many classes each way covered, and the agent-hours per class where the history gives them. Which of the classes not at the goal fall under a generic route already in the code, and which need new knowledge (a layout nobody has).
3. **Routes.** At least six fundamentally different ways to reach "every class reads and writes back", at least three of which the explorer does not do today. For each: what it is, what proves it (which test, and what a false pass would look like), how many of the missing classes and files it reaches, its cost in rough agent-hours, its risk, and the one experiment under an hour that would kill it. Seeds, to beat and not to follow: readers and writers generated from the reconstructor's proven `load` and `save` bodies (the PS4 build's code, checked against the PC files' differences in `resources/format-census.txt`); a schema language with one generic engine instead of a hand-written reader per class; a levelled definition of "supported" (bytes carried and written back, structure parsed, values typed) so that every class reaches the first level at once and the levels above are counted honestly; batching by format family; the reconstructor's harness, which already loads 288 of 290 roots, as the oracle or as the implementation.
4. **What holds the most.** The smallest set of routes that brings every class to a byte-for-byte write-back, the order by files and by dependency, and what the hard tail is (name the classes).
5. **What does not move the goal.** Kinds of work in the explorer that add no class to the round trip and unblock none.

## Rules

Say "N of M classes read" and "N of M write back", with M stated; never "full round trips" without the count. A check that did not run is `unavailable`. Report each number with its command and input. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never commit game data. C has about 130 GB free and the machine is loaded. Never delete files by hand.

## Done

`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/report.md` with: the census table and totals; how readers were made and what they cost; the route table (reach, cost, risk, proof, the cheap falsifier), ranked; the covering set and the hard tail; what does not move the goal; every claim you did not measure, listed. Scripts under `specs/037-client-explorer/research/rethink-037/scripts/`. A summary of at most 400 words as your final message.
