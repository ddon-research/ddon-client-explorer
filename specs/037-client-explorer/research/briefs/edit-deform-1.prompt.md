Package 037 plan-EDIT-DEFORM-1 (backlog B2577). Budget 2 h. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". EDIT-MSADPCM-1 is merged into explorer main, re-signed, and pushed, beside MorphoServer's EDIT-MATERIAL-2. The lead is 289 of 297. Your `Chunk::Unknown` fallback stays as you named it, like a versioned class's Unknown. MorphoServer works on rMotionList, so don't touch it.

**This package: rDeformWeightMap editable** (LEAD-037-PLAN rank 3; 759 files; no IDA). All 13 opaque fields are flat, and their widths are already in the explorer's code:
- 12 textures of `mVtxTexH` rows × 32 texels:
  - half4 rows: `tex_init`, the 8 `tex_batch_vtx`, `tex_fix_prim_vtx`, `tex_fix_normal`, `tex_wind_normal`;
  - float4 rows: `tex_fix_joint`, `tex_fix_weight`.
- u32 per particle: `vb_byte_idx` and `vb_prim_idx`.
- u32 arrays: `vertex_base` and `reduction_vertex_base`.
- s32: `is_sim_per_prim`.
- `soft_body_vb` (ruling R6): 32-bit words, mSoftBodyVBstride / 4 per vertex. Its vertex layout is external.

Half floats come through the `half` crate (a new dependency is fine; name its version and licence in your reply). The round trip must stay byte for byte, NaN payloads included: a half or float value is kept as its bits wherever a value conversion would change them.

Expected: +1 (289 -> 290).

First reply with one line: `ack EDIT-DEFORM-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first, then a branch `edit-deform-1` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside your worktree and `~/scratch/edit-deform-1`;
- install anything system-wide;
- use Python;
- run more than one build or test run at a time, or raise cargo's `jobs` above 4 (8 GB RAM).

**Commits:** they may stay unsigned here; the coordinator re-signs every commit.

**Gates** (record each command's exit and seconds):
- the new tests (a fixture with one row of each texture kind; a NaN half kept bit for bit);
- `fields --edits` (the class's row before and after, and the total);
- rDeformWeightMap's whole-client unchanged round trip;
- `cargo xtask check` once at the end (ddon-render's coverage fails without a GPU; say so and go on);
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- each field's type;
- `classes editable` before and after;
- the files touched and any public API change.

Then end your turn.
