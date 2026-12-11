Package 037 plan-NAMES-EXPORT-1 (backlog B2562). Budget 2 h. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**Why:** spec 039's server will show names beside ids in its logs, its dashboard and its admin views, and its start-up check can name an unknown id. SERVER-CATALOG-1 (yours) is merged as c481feb and pushed, and explorer main is now a4e67d2. The server pins a4e67d2 for its catalogues.

**The count:** name kinds exported, of the 10 that `names.tsv` holds. The explorer's lead does not move.

**What:** `names export <nativePC> --out D [--check]`, in Rust, on the existing `Enricher` lookups (`ddon_client::enrich`), joining the `.gmd` message files with the catalogue's tables. Reproduce the user's reference file `names.tsv` (17,077 lines with the header; which tool wrote it is not recorded), copied to `~/scratch/names-export-1/names.tsv` by the coordinator. Its columns:

`space id key file en jp jp_from type category members groups area area_en area_jp class_en class_jp job_en`

Its kinds and rows: items 13,459; quests 1,355; npcs 704; spots 497; stages 371; enemies 367; enemy-groups 292; areas 17; jobs 11; lands 3.

- One TSV in that column order, rows ordered by kind and id as the file orders them. Optionally one JSON per kind, keyed by id.
- `en` comes from the client's own message files where the client has them. The reference's `jp` and `jp_from` columns name the 02030010 build as their source. If the 02030004 client cannot give a column, leave it empty and say so; never copy values from the reference file.
- `--check` re-reads the client and compares with D by value.
- **The verdict:** the rows identical to the reference, per kind and per column. Explain each difference (a different source build, a missing message file) with one example row.

First reply with one line: `ack NAMES-EXPORT-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first (a4e67d2), then a branch `names-export-1` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside your worktree and `~/scratch/names-export-1`;
- install anything system-wide;
- use Python;
- run more than one build or test run at a time, or raise cargo's `jobs` above 4 (8 GB RAM).

**Commits:** they may stay unsigned here; the coordinator re-signs every commit.

**Gates** (record each command's exit and seconds):
- the new tests (small fixtures: a gmd and a table joined; `--check` reporting a changed name);
- `names export` over the whole client, then `--check` against it;
- the comparison with the reference file;
- `cargo xtask check` once at the end;
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- the count: kinds exported, with rows per kind;
- the comparison: rows identical per kind and column, with the differences explained;
- the files touched and any public API change.

Then end your turn.
