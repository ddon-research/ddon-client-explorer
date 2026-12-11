Package 037 plan-EFFECT-RECORDS-1 (backlog B2551). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". GRASS-EFFECTS-1 is merged into explorer main, its commits re-signed, and pushed. With the NanoPi's SWING-VERTICES-1, also merged, the lead is 286 of 297. Your branches are kept on the main PC and on GitHub as `keep/morphoserver/*` tags. You may delete `F:\scratch\grass-effects-1`. The NanoPi now works on a `catalog` module in `ddon-client`, so don't touch that.

**This package:** the EFL record family that GRASS-EFFECTS-1 left opaque. Your census found unit record types 0–26 and move types 0–8, read by the client's runtime effect code. Use IDA 9.5 read-only on a private copy under `F:\scratch\effect-records-1`, closed without saving.

| class | opaque field | the work |
|---|---|---|
| rEffectList | `params` (mpParamBuff) | type each unit and move record type from the client's per-type reader, the types that cover the most files first |
| rEffect2D, rEffectStrip | `params` | the same records where they share the family; else their own readers |

Expected: up to +3. Fewer is fine when the record types left are named with their file counts.

**Rulings that stand:**
- A constant fill or zero is derived, with the census in the field's doc.
- Types come from readers, PC code or cited DWARF names, never a guess.
- A flag or kind is an integer named after what the reader does with it.
- Offsets between EFL records are derived when the writer can recompute them from the order. Otherwise they are typed integers, checked against the record positions.
- A class counts only when every record type its files hold is typed.

First reply with one line: `ack EFFECT-RECORDS-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `effect-records-1` from main.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\effect-records-1`;
- install anything system-wide;
- use Python;
- save or change the IDA database.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Commits:** they may stay unsigned here; the coordinator re-signs every commit. Commit each record group as it turns typed.

**Gates** (record each command's exit and seconds):
- the new tests;
- `fields --edits`;
- each touched class's whole-client unchanged round trip, loose files and archive entries;
- `cargo xtask check` once at the end;
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- per class: editable or not, with the record types left, their file counts and why;
- each IDA fact with its function addresses;
- the files touched and any public API change.

Then end your turn.
