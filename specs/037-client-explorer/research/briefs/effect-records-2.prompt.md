Package 037 plan-EFFECT-RECORDS-2 (backlog B2558). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". EFFECT-RECORDS-1 is merged into explorer main, its commits re-signed, and pushed. So is the NanoPi's SERVER-CATALOG-1 (`ddon_client::server_catalog`), with serde_json at 1.0.157, which clears RUSTSEC-2026-0649 and -0650: `cargo xtask check` passes deny again. The lead is 287 of 297. Your branches are kept on the main PC and on GitHub as `keep/morphoserver/*` tags. You may delete `F:\scratch\effect-records-1`.

**This package:** the records your census left, one reader per type in the client's runtime effect code. Use IDA 9.5 read-only on a private copy under `F:\scratch\effect-records-2`, closed without saving. Order by files covered: the first rows below unlock the most files.

| class | what is left (files / records over 17,181 loose + 17,181 archive entries) |
|---|---|
| rEffectList | unit types 00 (31,494 / 209,856), 05 (17,662 / 65,180), 02 (9,156 / 26,876), 01 (5,930 / 23,168), then 04, 09, 10, 08, 18, 16, 24, 20, 23, 06, 15, 07, 11, 12; move types 0, 2, 1, 4, 8, 6, 3, 5; the generator records (header types 0, 1 and 2), the joint-shared entry and the +148 record |
| rEffect2D | the 448-byte head (64-byte paths at +64 to +447), the ListNum 16-byte entries (word 1 is offset<<8 \| type), the type 0 record (paths at +112, +176, +240, +304) and the type 4 record (+80); count the archive e2d entries too |

Expected: up to +2. rEffect2D is the smaller one and may come first. A class counts only when every record type its files hold is typed. If rEffectList does not finish, commit each record type as it turns typed, and name the types left with their file counts.

**Rulings that stand:**
- A constant fill or zero is derived, with the census in the field's doc.
- Types come from readers, PC code or cited DWARF names, never a guess.
- A flag or kind is an integer named after what the reader does with it.
- Offsets between records are derived when the writer can recompute them from the order. Otherwise they are typed integers, checked against the record positions.
- A field no reader reads is kept as read, with its census in the doc (as you did with rEffectStrip's `word_4`).

First reply with one line: `ack EFFECT-RECORDS-2 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `effect-records-2` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\effect-records-2`;
- install anything system-wide;
- use Python;
- save or change the IDA database.

**Commits:** they may stay unsigned here; the coordinator re-signs every commit.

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
