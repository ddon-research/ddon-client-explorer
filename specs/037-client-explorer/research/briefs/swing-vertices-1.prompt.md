Package 037 plan-SWING-VERTICES-1 (backlog B2542). Budget 2 h. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". Your EDIT-ZONE-NAVMESH-MATERIAL-1 and MorphoServer's EFFECT-PARAMS-1 are merged as explorer main (re-signed, pushed). Lead: 284 of 297 (by schema plus by files). Your branches are also kept on the main PC and on GitHub as `keep/nanopi/*` tags (the user: no branch only on a remote).

This package does one class, rSwingModel, whose last opaque field is `vertices`. Expected: +1.

**What MorphoServer read from the PC 02030004 client** (EFFECT-PARAMS-1; IDA, read-only):
- 0x142B830, the rSwingModel load. It reads the header, the count, count × 64 bytes of quant records into +104, then a size and that many bytes into the vertex buffer (+108). After those: +116 mSwingMode, +120 mFrequencyFactor, and +112..+115 the four mode bytes, mHighPrecisionMode among them.
- The shader package's input layouts:
  - `IASwing`: stride 4. SWING_ORIGIN is 3 × IEF_U8N at offset 0, SWING_WEIGHT is 1 × IEF_U8N at offset 3.
  - `IASwingHighPrecision`: stride 8. 3 × IEF_S16N at offset 0, then 1 × IEF_S16N at offset 6.
- Census: mHighPrecisionMode is 0 in all 412 files (206 loose, 206 archive). Each quant record's stride byte is 4, or 0 for an unswung primitive.
- `prim_quant_info` is already typed (`Vec<QuantInfo>`, swing_model.rs).

**The rule:**
- `vertices` becomes a typed list of `SwingVertex { origin: [u8; 3], weight: u8 }` when mHighPrecisionMode is 0, or `SwingVertexHp { origin: [i16; 3], weight: i16 }` when it is not.
- Read it in two passes: the bytes first, then the vertices by the mode read after them.
- A length that is not a multiple of the stride is refused, with a named error.
- The writer writes the vertices back in the same layout.
- The high-precision branch has no file. It gets a unit row from a built fixture only.

First reply with one line: `ack SWING-VERTICES-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `swing-vertices-1` from main.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `~/scratch/swing-vertices-1`;
- install anything system-wide;
- use Python.

**Commits:** they may stay unsigned here; the coordinator re-signs them.

**Coverage:** ddon-cli stood at 79.9% on your last check. If your new code is in ddon-cli, cover it.

**Gates** (record each command's exit and seconds):
- the new tests (case tables through the public entry: mode 0, the high-precision fixture, a bad length refused, an empty buffer);
- `fields --edits`;
- the whole-client unchanged round trip of rSwingModel, loose files and archive entries (412 files);
- `cargo xtask check` once at the end;
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- the files touched and any public API change.

Then end your turn.
