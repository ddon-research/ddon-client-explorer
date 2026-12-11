Package 037 plan-EDIT-MOTION-1 (backlog B2589). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". EDIT-MATERIAL-2 is merged into explorer main, re-signed, and pushed, so the lead is 288 of 297. Your correction to R3 stands, and the rulings file now says so. The NanoPi works on rSoundSourceMSADPCM, so don't touch it.

**This package: rMotionList editable** (LEAD-037-PLAN rank 5; 1,818 files). Its opaque fields:

| field | what your plan found |
|---|---|
| `blocks[].Sequence` | flat 8-byte entries (32,908 in the 609 files read) |
| `blocks[].KeyframeKeys` | flat KEYINFO_U32 records of 16 bytes (4,562 in the 609 files) |
| `blocks[].Unreferenced` | ruling R7: derived as fill, or absent, as a census over all 1,818 files shows (absent in the 609 read) |
| `blocks[].Keys` | already the motion import's payload; it stays one |

Read the motion list's load once in IDA 9.5, read-only on a private copy under `F:\scratch\edit-motion-1`, closed without saving. Take each Sequence and KeyframeKeys field's name and type from its reader, with the function addresses, and cite DWARF or a header name where one exists.

Expected: +1 (288 -> 289). If the census finds `Unreferenced` holding data that no reader reads, keep it as read, with its census, and say so; the class then counts only if a ruling covers it.

**Rulings that stand:**
- A constant fill or zero is derived, with the census in the field's doc.
- Types come from readers, PC code or cited DWARF names, never a guess.
- A flag or kind is an integer named after what the reader does with it.
- Offsets are derived when the writer can recompute them from the order. Otherwise they are typed integers, checked against the positions.
- A field no reader reads is kept as read, with its census in the doc.

First reply with one line: `ack EDIT-MOTION-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `edit-motion-1` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\edit-motion-1`;
- install anything system-wide;
- use Python;
- save or change the IDA database.

**Commits:** they may stay unsigned here; the coordinator re-signs every commit.

**Gates** (record each command's exit and seconds):
- the new tests;
- the `Unreferenced` census over all 1,818 files;
- `fields --edits`;
- rMotionList's whole-client unchanged round trip, loose files and archive entries;
- the motion import's tests;
- `cargo xtask check` once at the end;
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- each field typed or derived, with its reader's address and the census behind each derivation;
- the files touched and any public API change.

Then end your turn.
