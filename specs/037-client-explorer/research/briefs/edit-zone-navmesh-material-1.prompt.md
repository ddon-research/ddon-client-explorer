Package 037 plan-EDIT-ZONE-NAVMESH-MATERIAL-1 (backlog B2532). Budget 2 h 30. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". XFS-READABLE-3 is merged as explorer main e79b0fd (re-signed; together with WAVE-CHUNKS-1, which counts a payload for one case of a shared field as opaque). All 21 XFS classes are now editable by files. MorphoServer is on EDIT-SMALL-1 (montage, effects, rCnsTinyChain, rCollision, rGrass, rSwingModel): don't touch those.

This package takes three classes, in this order, and stops at the budget:

| class | opaque fields (`fields --edits`) |
|---|---|
| rZone | `contents_pool.root.instance.properties[].raw.bytes`, `layout_elements[].extend.root.instance.properties[].raw.bytes` (the XFS raw values your readable form now reads) |
| rNavigationMesh | `path_base.areas[].children`, `path_base.areas[].links` |
| rMaterial | `materials[].animation.animations[].params[].keys`, `materials[].animation.fill`, `materials[].states.constants`, `textures[].data.path.fill` |

Expected: up to +3.

**The coordinator's rulings:**
1. **rZone:** use XFS-READABLE-2 and -3's readable form for its embedded XFS graphs, with the same by-files rule. A class counts when `verify <rom> --entries` finds no raw value left.
2. **Padding, reserved, fill:** a field whose every byte holds one value in every file of the class, over the whole client (loose files and archive entries), is `derived`. That value is named in its x-edit, the writer writes it, and any other value is refused. A field with mixed bytes stays opaque, named, with its counts.
3. **Typing:** take each layout from the explorer's existing readers, the PC client's code, or the PS4 DWARF names the explorer already cites. Never from a guess. If a field cannot be typed from those, keep it opaque and name it.

First reply with one line: `ack EDIT-ZONE-NAVMESH-MATERIAL-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head e79b0fd or newer first, then branch `edit-zone-navmesh-material-1` from main.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `~/scratch/edit-zone-navmesh-material-1`;
- install anything system-wide;
- use Python.

**Commits:** they may stay unsigned here; the coordinator re-signs them. Commit each class as it turns editable.

**Coverage:** your last check put ddon-cli at 79.9% on this board. If this package's new code is in ddon-cli, cover it so the crate is back over 80%.

**Gates** (record each command's exit and seconds):
- the new tests;
- `fields --edits` and `verify <rom> --entries`;
- each touched class's whole-client unchanged round trip;
- `cargo xtask check` once at the end (ddon-render's coverage on this board is known).

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after, from both meters;
- per class: editable or not, with the fields left and why;
- the files touched and any public API change.

Then end your turn.
