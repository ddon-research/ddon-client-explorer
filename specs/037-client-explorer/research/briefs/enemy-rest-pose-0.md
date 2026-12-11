Slots: none.

# Brief: plan-ENEMY-REST-POSE-0: why the goblin's head tilts back in its exported rest pose (037 B2143)

Role: researcher, plan-ENEMY-REST-POSE-0. Backlog B2143 (037). Read-only. Time box: 45 minutes.

IDA: read-only, on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/` (this variant's MCP server or scripted idalib); never save a database.

## Why

**The count:** the mod route, cells at "works", of 24; 15 on explorer main 3950fb3. Enemy step 2 (opens in Blender) counts as works only once its look lines are permanent. A wrong rest pose is not, so this finding decides whether that cell holds after DME-COLOR-1.

`enemy export 0x010100` (the goblin) imports into Blender 5.3 with its head tilted far back in the rest pose (ENEMY-EXPORT-1's renders, `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-afa96f33b0e718a2a/target/scratch/enemy-export-1/em010100-left.png`; its handoff `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-export-1/handoff.md`).

## Do

1. **Measure the export:** with explorer main's release CLI (build it with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release`, or use the one there if it holds main), export the goblin's model alone (`model export --client`) and `enemy export 0x010100`, into `C:/ddon-dwarf-reconstructor-rust/target/scratch/enemy-rest-pose-0/`.
   - Read the neck and head joints' local transforms, and the skin's inverse bind matrices, from the glTF.
   - Compare them with the `.mod` file's joint records (`JOINT_INFO`, the local matrix and `mImat`).
2. **Compare with a motion:** sample frame 0 of the goblin's idle motion on those joints. Does the idle pose bring the head forward, so the bind pose itself leans back?
3. **Check the client:** in the PS4 ELF, find how the client builds a joint's bind pose from the `.mod` (the local matrix, or the inverse of `mImat`). Say which one the explorer uses, and whether they differ for these joints.
4. **Check an NPC:** run the same check on `npc export 5`'s rest pose.

## Rules

- Read-only: no repository change outside `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-rest-pose-0/`, and no git change. Exports go under the scratch folder above; name them for the coordinator to clear.
- Never rename, retype, comment or save in IDA.
- Never write into `D:/research`, `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/ddon-client-explorer`. Never delete files by hand.
- Say "N of M" with M stated.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 400 words:
- the cause: the export, or the asset's own bind pose;
- the evidence: joint numbers and matrices, and the client's function and address;
- if the export is at fault, the fix's files and its size.
