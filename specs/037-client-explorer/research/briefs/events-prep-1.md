Slots: none.

# Brief: plan-EVENTS-PREP-1: SCHEDULER-VALUES-1's brief against explorer main, and the quest-to-event index (037 B1981, B1985)

Role: researcher, plan-EVENTS-PREP-1, read-only. Backlog B1981 (the brief only) and B1985 (the research). Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: none.

Usage: the user asked for events (cutscenes, scripted events, quest events) in the explorer. EVENT-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/event-research-1/report.md`, §4 "Packages (ranked)") cut the line: B1981 SCHEDULER-VALUES-1 first, then B1982 CAMERA-LIST-1 (briefed, queued), B1983 EVENT-RESOLVE-1, B1984 EVENT-EXPORT-1. SCHEDULER-VALUES-1 waited on STAGE-READERS-1, which is merged (explorer main b6c82ba; main is now ddaa08e: it built the typed read accessor over rScheduler's values). Neither B1981 nor B1985 has a brief.

## Part 1: SCHEDULER-VALUES-1's brief (B1981)

1. Read B1981's text (`C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md 'Backlog'` and find B1981, or `rg -n 'B1981' …/tasks.md`) and the report's §1 and §4 on rScheduler.
2. Check against explorer main ddaa08e (`git -C D:/ddon-client-explorer show main:<path>`, source only) what STAGE-READERS-1's accessor already gives (`crates/ddon-client/src/scheduler.rs` and whatever it added) and what the typed document still lacks: each value kind B1981 lists (int/bool/ref/event i32, float, vector, matrix, resource as DTI and path, string; the frame word's 24/8 split; units named by DTI), and the import back byte-identical.
3. Measure the scope: count `.sdl` files under `D:/DDON_02030004/nativePC` (read-only) and how many are event timelines; check the canary `st0120ev045.sdl` exists; name the DWARF layouts (`C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/shared/`) and the load/save sources (`D:/ddon-data-s2/recompilation/src`) it cites.
4. Write `brief-scheduler-values-1.md` in the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/stage-readers-1.md`: where it works (a new explorer worktree from main, `CARGO_TARGET_DIR` on C), Do with a measure-first step, tests as rstest tables per value kind and boundary, its files (and overlap with the running GUI-READ-1, ITEMLIST-1, FONT-READ-1, NAV-READ-1 and DTI-MOVIE-1 B2001), Done with the round-trip counts, time box at most 3.5 hours (split into -1 and -2 when larger).

## Part 2: the quest-to-event index (B1985)

How a quest (`.qst`, `.qmi`, `.fsm`), rEventParam or rScenario names and starts an event `stNNNNevMMM`. Read the reconstruction sources (`D:/ddon-data-s2/recompilation/src`) and the client docs (`D:/ddon-data-s2/docs/reference/resource-classes/`) for the classes that hold an event id or path, and test the answer on three quests with events (name them) from the client files. Say which readers the index needs (B94 FRAMED-1's qmi, fmi, pqt, or others), whether the explorer reads them on main, and what a `quest events <id>` command would print. Write `report.md` §2 with the evidence (source function, file, offsets) and what you could not confirm.

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; build nothing; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/events-prep-1/`.

## Done

`brief-scheduler-values-1.md`, `report.md` (§1 what SCHEDULER-VALUES-1's draft changed from B1981's text, §2 the quest-to-event index), and your handback (first line `Report: …`).
