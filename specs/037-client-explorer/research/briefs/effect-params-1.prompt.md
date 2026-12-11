Package 037 plan-EFFECT-PARAMS-1 (backlog B2533). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". EDIT-SMALL-1 is merged as explorer main c880fb7, all three commits re-signed. With XFS-READABLE-3 in, all 21 XFS classes are editable by files, so the lead is 261 by schema + 21 = 282 of 297. **Ruling on the vacuous field:** NodeBinaryCommon's padding is derived as zero. No file holds a type-2 tree, so no document carries that field, and the writer refuses a non-zero value. rCollision stays editable.

This package takes the classes you left, in this order, using the PC client's code (IDA 9.5, read-only, a private copy under `F:\scratch\effect-params-1`, closed without saving), and stops at the budget:

| class | opaque fields | the lead to follow |
|---|---|---|
| rSwingModel | `prim_quant_info` word at 0x30 (bit fields) | its reader's shifts and masks name the bit widths; name each bit field after what the code does with it |
| rSwingModel, rGrass | `vertices` | the client's vertex declaration for these resources (the D3D9 `D3DVERTEXELEMENT9` array or the input layout the renderer builds for them), tied to `mVertexStride` |
| rEffect2D, rEffectList, rEffectStrip | `params` (mpParamBuff, about 75 EFL_* record types by type code, linked by offsets) | the client's EFL parameter readers: type code -> record layout. Type the records the client reads by code. Offsets between records are derived from the order if the writer can recompute them; otherwise they are typed integers checked against the record positions |

Expected: up to +5. rEffect* may not fit in the budget. Type what you can, commit, and name the record types left with their file counts.

**Step 0 (housekeeping, before the lead work):** run `cargo xtask public-api` to regenerate the snapshots for EDIT-SMALL-1's API changes (Fill, the tiny chain, collision and montage fields). Commit that separately.

**Rulings that stand:**
- A constant fill or zero is derived, with the census in the field's doc.
- Types come from readers, PC code or cited DWARF names, never a guess.
- A flag or kind is an integer named after what the reader does with it.

First reply with one line: `ack EFFECT-PARAMS-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head c880fb7 or newer first, then branch `effect-params-1` from main.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\effect-params-1`;
- install anything system-wide;
- use Python;
- save or change the IDA database.

**Commits:** they may stay unsigned here; the coordinator re-signs every commit of the branch. Commit each class as it turns editable.

**Gates** (record each command's exit and seconds):
- the new tests;
- `fields --edits`;
- each touched class's whole-client unchanged round trip, loose files and archive entries (prove the loose ctc/sbc copies too if you touch them);
- `cargo xtask check` once at the end.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- per class: editable or not, with the fields left and why;
- for each IDA fact: the function addresses and what they show;
- the files touched and any public API change.

Then end your turn.
