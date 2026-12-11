Slots: none.

# Brief: plan-RETHINK-037 plan: the fastest route to every resource class reading and writing back, planned from the goal (037 B2086)

Role: planner, plan-RETHINK-037. Backlog B2086 (037). Read-only. Time box: 90 minutes.

IDA: none.

## Why

The user, 2026-12-03: "I feel like we are chasing small increments again and got lost in all the small changes each subagent proposes." Then: "I want you to creatively rethink from scratch how to reach our goal of supporting all read/write roundtrips for all resources first in the season 2 client build. Spawn a new researcher and planner to achieve this goal as fast as possible."

The goal: for every resource class in the season 2 PC client (`D:/DDON_02030004/nativePC/rom`, read-only), the explorer (`D:/ddon-client-explorer`, main 130723b, a Rust workspace; its `AGENTS.md` and README describe it) reads each file and writes it back byte for byte. "First" means this comes before the features built on top (model, texture, motion and scene export and import), which have taken most of the recent work while 31 classes with files still have no reader.

You plan the route from the goal, as if the backlog did not exist.

## Fresh eyes: what you do not read

Do not read, until your plan is written: the open backlog in `specs/037-client-explorer/tasks.md` (anything under `## Backlog`), the roadmaps, earlier briefs under `specs/037-client-explorer/research/briefs/`, or earlier `research/prep*/` drafts. A second step, after you, holds your plan against that backlog; the comparison is worth something only if your plan was not shaped by it.

You may read: the explorer's code, tests and docs; the client docs in `D:/ddon-data-s2/docs` (read-only); the client's files; the reconstructor in this repository (the PS4 build's reconstructed `load` and `save` bodies in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974`, the harness under `crates/reconstructor-harness/`, `resources/format-census.txt`, `docs/`); the done packages' Status lines in `tasks.md` above `## Backlog` (history only).

A researcher works beside you on the measured side and writes `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/report.md`: its census of every class comes within about 30 minutes, the routes' estimates later. Start top-down without it; read it when it exists and again before you finish; where you need a number it lacks, measure it yourself and say so.

## Do

1. **The goal, made countable.** What exactly has to be true for "every resource class reads and writes back in the season 2 client": the classes that count, what "writes back" means (every file of the class, byte for byte), whether carried bytes count and at which level, and the number left today. One table.
2. **Strategies.** At least five fundamentally different strategies to close that number, at least two of which the explorer does not follow today. Think about what the problem is, not how the explorer currently works: a few hundred binary formats written by one engine with shared conventions; a second project (the reconstructor) that already holds the engine's own `load` and `save` code for the PS4 build and executes it on these files; a definition of done that can be staged. For each strategy: the mechanism, the proof (which test, and what a false pass would look like), the reach, the cost in agent-hours, the risk, and the one experiment under an hour that would kill it.
3. **Choose and order.** The route, or the combination, that reaches the goal fastest, with the reason against each rejected one. Phases with a measurable milestone each (classes and files that write back after the phase), the order forced by dependencies, and what can run side by side on disjoint files (the explorer's packages work in separate lanes, about 4 at once; disk for build folders is the limit).
4. **The first packages.** The first five to eight packages, each with: its one mechanism, the files it owns, the classes it brings to the goal, the count it should move and the stop rule if it does not, its size, and what it depends on.
5. **What waits.** Kinds of explorer work this plan does not need before the goal is reached: name them as kinds, since you have not read the backlog. Say which of them would become cheaper once the goal is reached (export and import of an object whose every part already reads and writes back).
6. **How we keep from drifting again.** Two or three rules for the coordinator, each checkable.

## Rules

Say "N of M classes read" and "N of M write back", with M stated; never "full round trips" without the count. Estimates are labelled `measured (command, input)`, `sampled (n)` or `estimate`. No build. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md` with the six parts above, at most about 2,500 words, tables where they carry numbers. A summary of at most 400 words as your final message: the countable goal, the chosen route in three sentences, the phases with their milestones, and the three largest unknowns.
