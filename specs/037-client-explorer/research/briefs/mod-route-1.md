Slots: none.

# Brief: plan-RETHINK-037, the mod route: the high-level object import and export features, and the fastest way to finish them (037 B2086)

Role: researcher, plan-RETHINK-037 (its third step). Backlog B2086 (037). Read-only. Time box: 75 minutes. Write the per-object table within the first 35 minutes and keep the report current.

IDA: none.

## Why

The user, 2026-12-03, after asking for a from-scratch plan to every resource class reading and writing back: "Next, I want you to continue researching the high level object import/export mod features and how we finish this route the fastest." Earlier the same day: "I feel like we are chasing small increments again and got lost in all the small changes each subagent proposes."

The explorer (`D:/ddon-client-explorer`, main 130723b; its `AGENTS.md` and README describe it) has an export and import route for whole objects, built package by package over the last days: Leo's character (NPC n0005) with models, materials, textures and character edit; motions; stage 200 with its dependency tree; `mod build` and `mod diff`. The user's order for it stands: Leo correct first, then scenes (stage 200), motions, enemies; an export resolves its own dependency tree and warns when incomplete; samples are checked in Blender headless; the CLI before any GUI; Rust only.

The route has no stated end. Each package added a part and proposed more parts. You are asked where the end is and what the shortest way to it is.

## What you read

Unlike the from-scratch steps, you continue existing research, so everything is open to you: the explorer's code and tests; the handoffs under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/*/handoff.md`; the done packages' Status lines and the open backlog in `specs/037-client-explorer/tasks.md`; the new from-scratch plan at `specs/037-client-explorer/research/rethink-037/plan.md` (read it first: it puts every class reading and writing back before the features, and lists which features get cheaper once that is reached) and, when it exists, `rethink-037/report.md`; the samples under `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/`. Read the backlog as evidence of what was thought missing, never as the list of what to do.

## Do

1. **What "finished" means, per object kind.** For each of: a character or NPC (Leo), a stage or scene (stage 200), a motion, an enemy, and any other object kind the code already handles (a font, a texture, a GUI): the acceptance test a modder would recognise, end to end: export with the client alone; open and edit in the outside tool (Blender 5.3 for meshes and motions); import; `mod build`; and what proves the result (the import's re-export equals the edit within a stated tolerance; the built archive's entries read back; the unchanged parts byte for byte). The game itself is not run here: say what stays unproven without it and what would prove it.
2. **Where each stands (the table, first 35 minutes).** For each object kind and each step of its acceptance test: works (with the test or sample that shows it), works with a named limit, missing. Count the "not applied", "inferred" and "refused by name" notes that exports and imports emit today on Leo, stage 200 and one motion, grouped by cause: these are the route's real distance to its end. Use an existing release build if one fits (`C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release`); at most one release build of the CLI into that folder.
3. **The shortest path.** For each object kind, the fewest packages that close its acceptance test, in order, each with what it closes in the table and its size. Which of them wait for a class that does not read or write back yet (name the class and its place in the rethink plan), and which do not. What is shared between kinds (one dependency resolver, one material model, one glTF writer) so that it is built once.
4. **What to drop.** Work on this route that closes no cell of the table: name it by kind, and name the open backlog items that are of that kind (their ids with one line each).
5. **The order against the round-trip goal.** One recommendation with its reason: finish the route for one object kind first (which), interleave, or wait for every class to read and write back. Say what each choice costs in days on the other goal.

## Rules

Say "N of M" with M stated for every count. A check that did not run is `unavailable`. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never commit game data; anything you export goes under your scratch folder `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-route-1/`. Change nothing in `D:/ddon-client-explorer` or in the lanes under `D:/ddon-client-explorer-wt/` (two implementers work there). Never delete files by hand. The machine is loaded.

## Done

`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md` with: the acceptance test per object kind; the table; the counts of notes by cause; the shortest path per kind; what to drop, with the backlog ids; the recommendation on order. Scripts under `.../mod-route-1/scripts/`. A summary of at most 400 words as your final message.
