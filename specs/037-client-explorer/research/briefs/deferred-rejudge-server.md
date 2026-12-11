Slots: none.

# Brief: plan-DEFERRED-REJUDGE-SERVER: 037's deferred items judged again for a season 2 server (037 B2486)

Role: researcher, read-only. Budget: 40 min. Write only `specs/037-client-explorer/research/deferred-rejudge-server/report.md`.

IDA: none.

## Why

The user, 2026-12-07: "We should reinvestigate the deferred work in the ddon-client-explorer and have a few researchers and planners properly detail out a server implementation spec." The order now is 036's packet work, then a season 2 server for the PC 2.3 client. The shader-request line is paused until that server exists.

SERVER-ARROWGENE-1 (`specs/036-packet-io/research/server-arrowgene-1/report.md` §5) found that Arrowgene's static game data never comes from client files: spawns, shops, crafting, stages and quests were hand-converted from season 3 captures. A season 2 server needs its own, and the explorer reads the 2.3 client's files.

## Do

1. **Every open and deferred item** in `specs/037-client-explorer/tasks.md` § Backlog (about 25 deferred and 5 open). For each, one row:
   - its id;
   - what it is;
   - the verdict: **server-prerequisite** (a server needs its output), **server-useful**, **stays deferred** (with the reason), or **close** (stale or done);
   - for the first two, what the server would use it for.
2. **What a server needs from client files,** which the explorer reads today or could read:
   - quests and their events, stages and areas, spawns and enemy parameters, NPCs and shops;
   - items, crafting, drops and gathering, skills and abilities, and jobs;
   - text and messages.

   For each, name the resource classes (`r*`) and files that hold it, and whether 037's readers cover them (read and written back is 293 of 293 classes on 02030004), using the explorer's docs (`D:/ddon-data-s2/docs`), its `AGENTS.md`, and `rg` over `D:/ddon-client-explorer/crates`. Note what only a server can know: captures, server-side tables, the parts SERVER-ARROWGENE-1 §5 lists.
3. **The explorer's export path to a server:** which `export` commands exist, and the shape a server's data loader would want. Answer: is it a data crate the server reads, or generated SQL seed data?

## Done

The report has the item table, the client-data map, and a ranked list of 037 packages that would serve the server first, each with the files it reads.
