Package 037 plan-EDIT-GUI-MATERIAL-1 (backlog B2564). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field", 287 of 297 on explorer main a4e67d2. Your EFFECT-RECORDS-2 map is filed: its re-plan (the buffer model, the curve sub-records, then each record family) costs about five packages for rEffect2D's +1, so the effect family waits as deferred. Keep `F:\scratch\effect-records-2`: the map's outputs are its evidence.

**This package:** the two classes with the fewest and flattest opaque fields among the ten left. `fields --edits` on main lists them:

| class | opaque fields |
|---|---|
| rMaterial | `materials[].animation.animations[].params[].keys`, `materials[].animation.fill`, `materials[].states.constants`, `textures[].data.path.fill` |
| rGUI | `sections.extend_data`, `sections.font_filters`, `sections.strings`, `sections.values8`, `sections.values32`, `sections.values128`, `sections.vertices` |

Notes:
- **rMaterial:** EDIT-ZONE-NAVMESH-MATERIAL-1 left it on "key layouts, constant buffers". The two `fill` fields are padding: derive them, with the census, as the rulings say.
  - The `constants` are per state block. MATERIAL-STATES-1 named each state block's class by its dti hash, so type the constants by the block's class layout from the client's state readers.
  - The animation `keys` are typed by the param's key type as the material animation reader reads them.
- **rGUI:** it reads byte for byte today (484 of 484, explorer b6f5931). These sections are tables that the records index into, by offset or index. Type each table's entries from the GUI readers, and derive any offset the writer can recompute from the order.

Use IDA 9.5 read-only on a private copy under `F:\scratch\edit-gui-material-1`, closed without saving.

Expected: up to +2 (287 -> 289). rMaterial may come first. A class counts only when every field is typed or derived; name each field left, with its file count and why.

**Rulings that stand:**
- A constant fill or zero is derived, with the census in the field's doc.
- Types come from readers, PC code or cited DWARF names, never a guess.
- A flag or kind is an integer named after what the reader does with it.
- Offsets are derived when the writer can recompute them from the order. Otherwise they are typed integers, checked against the positions.
- A field no reader reads is kept as read, with its census in the doc.

First reply with one line: `ack EDIT-GUI-MATERIAL-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `edit-gui-material-1` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\edit-gui-material-1`;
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
- per class: editable or not, with the fields left, their file counts and why;
- each IDA fact with its function addresses;
- the files touched and any public API change.

Then end your turn.
