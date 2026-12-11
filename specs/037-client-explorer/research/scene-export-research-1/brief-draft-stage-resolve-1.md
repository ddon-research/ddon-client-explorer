Slots: none.

# Brief: plan-STAGE-RESOLVE-1: a stage's whole dependency tree through RESOLVE-1's resolver, `stage deps <number>` (037 B64)

Role: implementer, plan-STAGE-RESOLVE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02: "no ad-hoc scripts to discover dependency trees". SCENE-EXPORT-RESEARCH-1 (`research/scene-export-research-1/report.md` §1) traced stage 200 with five scripts. This package makes that trace the explorer's own.

It extends NPC-EXPORT-PREP-1's design (`research/npc-export-prep-1/report.md` §1) and adds no second resolver:
- a key is `ResourceKey::Path{path, type_id}` or `ResourceKey::Id(type_id<<32 | jamcrc(path))`;
- the tree is `Node { key, edge, status, children }`;
- a status is Resolved, Missing (RunTimeOnly, Absent, Unreadable) or NotApplied.

## Where you work

**After RESOLVE-1 (P2) and STAGE-READERS-1 have merged**, in the core lane worktree (`D:/ddon-client-explorer-wt/core-1`), on a new branch `stage-resolve-1` from `main`. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-resolve-1/`. The explorer's `AGENTS.md` and gate apply, and so does the domain/adapter split: `references()` stays pure over bytes, and only the resolver reads the index.

## Do

1. **Measure first**, over all 293 `.sti` files: each stage's node count per edge and per status, through the index alone. The baseline for st0200 is in the research report's tree.
2. **The new `Edge` variants**, each with the field that makes it:
   - from rStageInfo: `Scheduler{role}` (model, filter, light, effect, lantern), `Collision{scr|eff, i}`, `NaviMesh`, `Occluder`, `StartPos`, `Zone{role, i}`, `Weather{role}`, `EffectProvider`, `Location`, `SoundArea`, `Camera{fld|evt}`;
   - from rScheduler: `SchedulerUnit{name, prop}`, for every resource-typed value track (`mpModel`, `mpGrass`, `mpEnvCubeTexture`);
   - from the stage's layouts: `LayoutFile{split, type, group}`. The layout files are the entries of `stage/stNNNN/lot/*.arc`, enumerated from the index, not from a name rule. Then `LayoutUnit{file, id}` → rOmParam record by unit id → `OmModel`, `OmCollision`, and the other `cResPath` fields;
   - from rModel: the existing Material and Texture edges.
3. **Statuses and the rules met in st0200:**
   - a unit whose rOmParam `mrModel` is 0 has no model edge. It is not Missing: five of the stage's 88 object units are like this (collision-only or logic-only);
   - a unit with no rOmParam record is Missing Absent;
   - an NPC record (`cSetInfoNpc`) is NotApplied ("npc", NPC-EXPORT-1's);
   - layout conditions (quest flags, layout groups through rLayoutGroupParamList) are NotApplied: the tree contains every record.
4. **`stage deps <number> [--json]`** prints the tree with the completeness lines that RESOLVE-1 defines. Resolve the stage by its rStageList number; the name comes from `stage_list.gmd`.
5. **Tests:** a fake folder with one stage info, one scheduler naming two models (one absent), one layout with an object whose rOmParam names a model, one whose `mrModel` is 0, one unit with no record, and an NPC. The result is checked node for node.

## Done

- Step 1's counts.
- `stage deps 200`: the 86 scenery models, the 83 object models and the 4 stage collision meshes Resolved, the 5 model-less units without a model edge, the 53 NPC records NotApplied, and the one run-time-only cube map (`scr\sky\DDCube4_CM`) as RunTimeOnly or Absent, with the evidence.
- The tree over all 293 stages, with no Unreadable left unexplained.
- `cargo xtask check` is green, and the handoff is written.

Hand back the tip; the coordinator reviews and merges.
