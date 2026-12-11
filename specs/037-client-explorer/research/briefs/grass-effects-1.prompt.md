Package 037 plan-GRASS-EFFECTS-1 (backlog B2543). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". EFFECT-PARAMS-1 is merged into explorer main with all three commits re-signed, and pushed; so is the NanoPi's EDIT-ZONE-NAVMESH-MATERIAL-1. The lead is 284 of 297. The NanoPi is on rSwingModel's vertex buffer, so don't touch that class. Your branches are kept on the main PC and on GitHub as `keep/morphoserver/*` tags. You may delete `F:\scratch\effect-params-1`.

This package carries on from your EFFECT-PARAMS-1 leads, with IDA 9.5 read-only on a private copy under `F:\scratch\grass-effects-1`, closed without saving:

| class | opaque field | the lead |
|---|---|---|
| rGrass | `vertices` | the readers of rGrass +188 (mUseComp) and +200 (mGrassType) in the grass draw: which of IAGrassHicomp, IAGrassHicomp2 and IAGrassOutsourcing (all stride 8) the client binds for (1, 0), the only pair in all 858 files. Type the buffer by that layout. |
| rEffectList | `params` (mpParamBuff) | first a census by EFL record type code over all 17,181 efl entries. Then the client's per-type readers: type code -> record layout. Type the types that cover the most files first. |
| rEffect2D, rEffectStrip | `params` | the same record family; 92 e2d loose files and 72 efs archive entries. |

Expected: up to +4.

**Rulings that stand:**
- A constant fill or zero is derived, with the census in the field's doc.
- Types come from readers, PC code or cited DWARF names, never a guess.
- A flag or kind is an integer named after what the reader does with it.
- Offsets between EFL records are derived when the writer can recompute them from the order. Otherwise they are typed integers, checked against the record positions.
- A class counts only when every record type its files hold is typed. Name the record types left, with their file counts.

First reply with one line: `ack GRASS-EFFECTS-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `grass-effects-1` from main.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\grass-effects-1`;
- install anything system-wide;
- use Python;
- save or change the IDA database.

**Commits:** they may stay unsigned here; the coordinator re-signs every commit. Commit each class as it turns editable.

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
- per class: editable or not, with the fields or record types left and why;
- the EFL census by type code;
- each IDA fact with its function addresses;
- the files touched and any public API change.

Then end your turn.
