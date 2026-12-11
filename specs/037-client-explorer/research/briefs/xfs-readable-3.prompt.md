Package 037 plan-XFS-READABLE-3 (backlog B2522). Budget 2 h. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". XFS-READABLE-2 (merged as explorer main, re-signed) made 15 of the 21 XFS classes editable by files (`verify <rom> --entries`). Six are left: rAIFSM, rCameraParamList, rQuestList, rShlParamList (shared keys, and rShlParamList's HERMITECURVE values), rOccluderEx (12 AABB), rScenario (418 AABB, 3 SPHERE, 2 CYLINDER). Expected: up to +6.

**The coordinator's rulings:**
1. **Shared keys:** two or more properties of one type with one name in one graph are read as one property of that name whose value is the ordered list of the occurrences, in file order. The writer writes them back in the same order at the same positions. No invented suffix or name: the name stays the file's own. An edit that changes the list's length is refused (the positions are fixed by the file). A shared key whose occurrences differ in type stays refused, named.
2. **Struct values:** type AABB, SPHERE, CYLINDER, OBB and HERMITECURVE, and QUATERNION if a file ever holds one, from the PS4 02020005 DWARF member layouts below, as the coordinator's reconstruction gives them. They are a lead for the PC client, not a fact. A layout counts only when every value of that type in the client has exactly the layout's byte size and round-trips byte for byte. Otherwise that type stays raw, named, with the size found.

```
MtAABB        { MtVector3 minpos @0x0; MtVector3 maxpos @0x10 }                         32 bytes
MtSphere      { MtFloat3A pos @0x0 (x, y, z f32); f32 r @0xc }   alignas(16)           16 bytes
MtCylinder    { MtVector3 p0 @0x0; MtVector3 p1 @0x10; f32 r @0x20 }                    48 bytes (members end at 0x24; alignas(16) from MtVector3)
MtOBB         { MtMatrix coord @0x0; MtVector3 extent @0x40 }                           80 bytes
MtHermiteCurve{ f32 x[8] @0x0; f32 y[8] @0x20 }                                         64 bytes
MtQuaternion  { f32 x, y, z, w } alignas(16)                                            16 bytes
MtVector3     { f32 x, y, z, pad_ } alignas(16)                                         16 bytes
MtVector4     { f32 x, y, z, w } alignas(16)                                            16 bytes
MtMatrix      { MtVector4 m[4] }                                                        64 bytes
```

The padding words (`pad_`, the cylinder's tail) are kept as their own named fields with their file values, so a file with non-zero padding still round-trips.

First reply with one line: `ack XFS-READABLE-3 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head (fetch origin; your xfs-readable-2 is in it, re-signed), then a branch `xfs-readable-3` from main. Reusing your existing worktree's build cache is fine.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside the worktree and `~/scratch/xfs-readable-3`;
- install anything system-wide;
- use Python.

**Commits:** they may stay unsigned here; the coordinator re-signs them.

**Do:**
1. Count first: per class, the shared-key graphs by whether their occurrences share one type, and per struct type the value sizes found.
2. The shared-key list (ruling 1), with a unit row for read, write, an edited value and a refused length change.
3. The struct types (ruling 2), each with a round-trip row and a size-refusal row.
4. `verify <rom> --entries` and `fields --edits` before and after.

**Gates** (record each command's exit and seconds):
- the new and touched unit tests;
- the round trip over every XFS file, plus the readability row (a milestone row; run it once);
- `verify <rom> --entries`;
- `cargo xtask check` (ddon-render's coverage on this GPU-less board is known; name it and carry on).

**Done:** commit on your branch, then reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` by verify before and after;
- per class: files, byte-identical, raw values and refused graphs, before and after;
- each struct type: typed or left raw, with the sizes;
- the files touched and any public API change.

Then end your turn.
