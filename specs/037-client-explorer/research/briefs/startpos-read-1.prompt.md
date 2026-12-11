Package 037 plan-STARTPOS-READ-1 (backlog B2566). Budget 2 h. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**Why:** spec 039's CHARACTER-CREATE-1 (+21 on the server's lead) places a new character at a start position. 039's GAMEDATA-CATALOG-1 found start positions missing from your catalogue: rStartPos (`.stp`, 289 files) is an XFS resource whose properties the explorer keeps as raw bytes (`data.xfs.start_pos.V15.root.instance.properties[].raw.bytes`). NAMES-EXPORT-1 is merged into explorer main, re-signed, and pushed. On the main PC's client the export, `--check` and `names compare` agree with your numbers. Your branch is kept as the tag `keep/nanopi/names-export-1`.

**The count:** server tables sourced from client files, 42 now; this adds 1 (`start_position`). rStartPos also leaves the explorer's "by files" column for the schema column when every property is typed.

**What:**
1. **Type rStartPos's properties** from the file's own XFS type table: each property's name and type as the table declares them, values decoded by type. Derive nothing the table does not give. A property type the explorer cannot decode yet stays raw and is named in your reply with its file count. Every one of the 289 files (loose and archive entries) must round-trip byte for byte.
2. **A `start_position` table in `ddon_client::server_catalog`:** one record per start position, keyed as the type table and the files allow (stage and the position's own id, if it has one; else by place, with the reason in the table's doc). Add it to `TABLES` and `catalog export`, and refresh the manifest.
3. **Tests:** a small fixture of one `.stp` with two positions (typed read and write back); the catalogue row; `--check` noticing a changed position.

First reply with one line: `ack STARTPOS-READ-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first (it now has NAMES-EXPORT-1), then a branch `startpos-read-1` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside your worktree and `~/scratch/startpos-read-1`;
- install anything system-wide;
- use Python;
- run more than one build or test run at a time, or raise cargo's `jobs` above 4 (8 GB RAM).

**Commits:** they may stay unsigned here; the coordinator re-signs every commit.

**Gates** (record each command's exit and seconds):
- the new tests;
- rStartPos's whole-client unchanged round trip, loose files and archive entries;
- `fields --edits` (rStartPos's row before and after);
- `catalog export` over the whole client, then `--check`;
- `cargo xtask check` once at the end (ddon-render's coverage fails without a GPU; say so and go on);
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- rStartPos's properties with their types, and any left raw with file counts;
- the `start_position` table's key and record count;
- the files touched and any public API change.

Then end your turn.
