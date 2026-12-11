Package 037 plan-EDIT-MATERIAL-2 (backlog B2575). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field", 287 of 297. Your LEAD-037-PLAN ranking is accepted; the rulings are filed in the main repository's `specs/037-client-explorer/research/lead-037-plan/rulings.md`. The NanoPi takes rSoundSourceMSADPCM and rDeformWeightMap. You take rMaterial now, then rShaderPackage and rMotionList, which each need one IDA read.

**This package: rMaterial editable, on the rulings.**
- **R1 `states.constants`:** 32-bit words. You confirmed it: loadEnd 0x13B7FA0 → 0x131BAF0 memmoves the block, and its switch only rebases the cbuffer pointer.
- **R2 `animation.fill`:** derived. The writer emits the 16 bytes of f32 1.0 and the 0xCD tail that the 26 lists hold. If typing type 4's keys at their full width already places those 16 bytes, derive only the 0xCD rest. Say which in the field's doc, with the census.
- **R3 PARAM types 6 and 7:** keys as 32-bit words (6 per 24-byte PARAM). The key reader 0x1316890 has no case for them.
- **Types 0, 1, 3, 4 and 5** are typed from 0x1316890 as your census read them:
  - 0: (u32 frame, f32 value);
  - 1: frame + 4 values;
  - 3 and 5: (frame, value) pairs from +8;
  - 4: 20-word records with the bits word (curve type, mode, period), then f32 from and to.
  The word at PARAM+8 moves out of `keys` into its own field, named for what the setter or the type-4 test does with it.

Expected: +1 (287 -> 288). Use IDA 9.5 read-only on a private copy under `F:\scratch\edit-material-2`, closed without saving, only where a type-4 field's width needs it.

**Rulings that stand:**
- A constant fill or zero is derived, with the census in the field's doc.
- Types come from readers, PC code or cited DWARF names, never a guess.
- A flag or kind is an integer named after what the reader does with it.
- A field no reader reads is kept as read, with its census in the doc.

First reply with one line: `ack EDIT-MATERIAL-2 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `edit-material-2` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\edit-material-2`;
- install anything system-wide;
- use Python;
- save or change the IDA database.

**Commits:** they may stay unsigned here; the coordinator re-signs every commit.

**Gates** (record each command's exit and seconds):
- the new tests;
- `fields --edits`;
- rMaterial's whole-client unchanged round trip, loose files and archive entries;
- `cargo xtask check` once at the end;
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- rMaterial's fields, each typed or derived, with the census behind each derivation;
- the files touched and any public API change.

Then end your turn.
