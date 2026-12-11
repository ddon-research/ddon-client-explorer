Package 037 plan-SERVER-CATALOG-1 (backlog B2549). Budget 2 h 30. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**Why:** spec 039 (the season 2 server) reads the user's own installed 02030004 client at startup through the explorer's library crates, read-only, and builds typed catalogues from it. 039's GAMEDATA-CATALOG-1 waits on this package. SQL holds player state only; nothing from the client is copied into the server's repository.

**The count:** server tables sourced from client files, now 0, about 40 classes in reach. The explorer's lead ("classes editable by field") does not move.

**What:**
- a `catalog` module in `ddon-client` that reads the static tables below in place, through the archive index, with no `extract` step;
- a command `catalog export <nativePC> --out D [--check]`:
  - writes one flat JSON per table: records keyed by the table's own id, fields named as the typed schema names them;
  - writes a `manifest.json`: the build (from `dlinfo/versionlist`), and each table's source paths with their SHA-256;
  - refuses a build other than 02030004, naming the build it found;
  - `--check` re-reads the client and compares the result with D by value, with a non-zero exit on any difference.
- The tables use the readers the explorer already has (every class reads). A table whose id is not a field of its records says where its key comes from in the module's doc, from the reader, never a guess.

**Tables, in this order** (the server's first slices need the top rows first):
1. `base/etc/itemlist.ipa` (rItemList, 13,459 items with weapon and armour parameters);
2. `stage_list.slt`, then `.ari`, `.ars`, `.lai`, `.sts`, `.fal`, `.msd` (13), `.wal` (2), the area master `.amr`/`.ams`/`.amsd` (17 each);
3. jobs and levels: `.jobbase`, `.jlt2` (9), `.jmc`, `game_common/param/*.exp`;
4. enemies: `enemy_group.emg`, `named_param.ndp`, `.ebi_sv`, `.lup` (316), `.cpe` (318), `.hmeparam` (76), `.dgm` (40);
5. `gathering_item.gat`, `abilityinfo.abl`, `.csd`, `.nsd`, `.abd`, `.aad`;
6. crafting: `.ccp`, `.cee`, `.cuex`, `.ckc`, `.cqr`, `.cks`;
7. NPCs and quests: `npc.nll`, `.nmp`, `.nci`, `QuestSequence.qsq`, `cycle_quest_info.cqi`, `event_list.evp`;
8. `goods_*.spg_tbl` (7): export them, with a manifest flag `lead_only: true`. Season 2's shop code does not read them (zero prices; 46 of 104 item ids are not in the catalogue).

Each file count above is from the main PC's census. Report the counts you find, and any table you could not export, with the reason.

**Client:** `~/DDON_02030004/Dragon's Dogma Online/nativePC` on this machine.

First reply with one line: `ack SERVER-CATALOG-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first (it now has SWING-VERTICES-1 and MorphoServer's GRASS-EFFECTS-1), then a branch `server-catalog-1` from main. You may delete the worktrees and scratch folders of your earlier packages: they are merged and kept on the main PC.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside your worktree and `~/scratch/server-catalog-1`;
- install anything system-wide;
- use Python;
- run more than one build or test run at a time, or raise cargo's `jobs` above 4 (8 GB RAM).

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Commits:** they may stay unsigned here; the coordinator re-signs every commit. Commit after each group of tables.

**Gates** (record each command's exit and seconds):
- the new tests (unit tests on small byte fixtures; one test for the build refusal; one for `--check` reporting a changed value);
- `catalog export` over the whole client, then `catalog export --check` against it;
- `cargo xtask check` once at the end;
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- the count: tables exported, of the list above, with their record counts;
- each table not exported and why;
- the manifest's build line;
- the files touched and any public API change.

Then end your turn.
