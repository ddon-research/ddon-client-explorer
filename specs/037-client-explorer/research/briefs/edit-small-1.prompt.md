Package 037 plan-EDIT-SMALL-1 (backlog B2528). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field", 272 of 297 (257 by schema, `fields --edits` on explorer main 5bbe039, plus 15 XFS classes by files). WAVE-CHUNKS-1 is merged as 5bbe039 (re-signed; one doc-comment conflict with XFS-READABLE-2 resolved). rSoundSourceMSADPCM stays out: your census showed the client reads no tIME or ver. chunk. Typing `fmt ` and `smpl` moves no count, so it is filed, not queued.

The XFS classes and rZone are the NanoPi's (XFS-READABLE-3). rShader2, rShaderPackage, rModel and rMotionList wait on their own imports. This package takes the small opaque sets left, in this order, and stops at the budget:

| class | opaque fields (`fields --edits`) |
|---|---|
| rDDOModelMontageEm | `montages[].kind` |
| rDDOModelMontage | `montages[].kind`, `body`, `expression`, `se` |
| rEffect2D, rEffectList, rEffectStrip | `params` |
| rCnsTinyChain | `groups[].padding`, `groups[].tail`, `nodes[].padding`, `nodes[].tail`, `reserved` |
| rCollision | `leaves[].common_use_vertex_index`, `leaves[].no_common_vertex_index`, `trees[].flags`, `trees[].nodes.Binary[].common.padding`, `triangles[].adjust_param` |
| rGrass | `vertices` |
| rSwingModel | `vertices`, `prim_quant_info` |

Expected: up to +8.

**The coordinator's rulings:**
1. **Padding and reserved bytes:** count the whole client first. A padding, reserved or tail field that is zero in every file is `derived` (the writer writes zeros). The document keeps no copy, and the writer refuses a non-zero value. A field that is non-zero anywhere stays opaque, named, with the count of files where it is non-zero.
2. **Typing:** take a field's layout from the explorer's existing readers, the PC client's code (read-only IDA, as in WAVE-CHUNKS-1), or the PS4 DWARF names the explorer already cites. Never from a guess. A vertex buffer is typed by the vertex layout its file declares, when it declares one. Otherwise it stays opaque, with the reason.
3. **Flags and kinds:** an integer the reader branches on is typed as an integer, named after what the reader does with it. An enum's variant names only where the code names them.

First reply with one line: `ack EDIT-SMALL-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head 5bbe039 or newer first, then a worktree on branch `edit-small-1` from main.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `F:\scratch\edit-small-1` (check that every redirect's variable is set);
- install anything system-wide;
- use Python.

**Commits:** they may stay unsigned here; the coordinator re-signs them. Commit each class as it turns editable, so a cut-short run still lands what it did.

**Do (per class, in the table's order):** count first, type or derive the fields, regenerate the schemas, add a round-trip unit row and a refusal row per new rule, and check every file of the class unchanged (verify or the class's conformance row).

**Gates** (record each command's exit and seconds):
- the new tests;
- `fields --edits`;
- each touched class's whole-client unchanged round trip;
- `cargo xtask check` once at the end.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- per class: editable or not, with the fields left and why;
- the zero-padding counts;
- the files touched and any public API change.

Then end your turn.
