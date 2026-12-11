
- **The reported 17 counts one cell twice.** Character step 4 was counted by BLENDER-LOOP-1 (4→7) and again by SKINNED-BOUNDS-1 (14→15). The merges claim 16 distinct cells.
- **Three more cells already work by the route's bar, but no merge counted them:** motion steps 3 and 4, and enemy step 5. By the evidence, main a78819e is at **19 of 24**.
- **The two running packages would make it 24:** DME-COLOR-1 (enemy step 2) and STAGE-IMPORT-1 (stage steps 3 to 6).
- **Two claims rest on evidence that does not prove them:** stage step 2 (the group offset was never measured) and enemy step 2's lines that are not about the look.
- I ran no new command. Every cell below is settled by a handoff or by the explorer's README on main.

## The 24 cells on explorer main a78819e
| Kind | 1 Export | 2 Opens in Blender | 3 Edit and write back | 4 Import | 5 `mod build` | 6 Proof |
|---|---|---|---|---|---|---|
| Character | works (npc-export-1) | works (body-edit-1, face-shape-1; the 2 eye-colour lines are a glTF limit) | works (blender-loop-1) | works (blender-loop-1, skinned-bounds-1) | works (mod-route-1, mod-check-1) | works (mod-check-1, 0.0007 cm) |
| Stage | works (stage-export-1) | works with a doubt (stage-export-1; see below) | missing | missing | missing | missing |
| Motion | works (mod-route-1) | works (mod-route-1) | **works, not counted** | **works, not counted** | works (mod-route-1) | works (mod-check-1, 0.1312°) |
| Enemy | works (enemy-export-1) | limit: the colour set (DME-COLOR-1) | works (blender-loop-1) | works (motion-relayout-2) | **works, not counted** | works (mod-check-1) |

**The evidence for the three uncounted cells:**
- **Motion 3:** the README ("A mod from an edit in Blender", item 2) documents a Frame Rate of 30. A key off that grid is refused by name (`relay.rs` `OFF_GRID`). MOTION-IMPORT-NODES-1 exported its edits with Blender 5.3 headless at 30 fps (handoff in commit d7892909cc).
- **Motion 4:** the same handoff shows the unedited Blender round trip comes back `identical`, and all three edits apply with exit 0. Anything not held is refused by name.
- **Enemy 5:** MOD-CHECK-1's `mod build` on the goblin exited 0, and MOTION-RELAYOUT-2 built and checked an edited sharer.
- These were measured at 2d65f6d and 48ed3f3, not re-run on a78819e.

**The two doubtful claims:**
- **Stage 2:** the `.gpl` group offset (`mPartsOffset`) is not applied, no line marks such placements, and how many there are was never measured (stage-export-1, "For the coordinator"). Shadow proxies and water are drawn in with the scenery.
- **Enemy 2:**
  - of its 48 not-applied lines, 36 are for resources that are not drawn (`does not follow it`: collisions, AI, sound, effects, motion parameters);
  - the eyelids montage 70 is not applied, and it is printed as an `inferred` line, not a not-applied line;
  - by the route's bar ("every not-applied line gone or a named permanent limit") these need a ruling.

## Left after DME-COLOR-1 and STAGE-IMPORT-1
- If both land whole, nothing is left. STAGE-IMPORT-1 is size L and its first turn may be cut short.
- **Stage 5** has never been run.
- **Stage 2** holds by its look only once the group offset is measured.
- **Enemy 2** holds only if the coordinator rules the 36 not-drawn lines and the eyelids outside the look bar.

## The ordered path to 24
1. **Recount, by the coordinator.** No package, 0 h. Fix the double count and count motion 3, motion 4 and enemy 5: 17 becomes **19**.
2. **DME-COLOR-1, running.** Size S. Enemy 2: **20**.
3. **STAGE-IMPORT-1, running.** Size L, likely 2 turns. Stage 3 to 6: up to **24**.
4. **STAGE-GROUP-OFFSET-1.** 2 to 3 h, after package 3 since they share files. It counts and then applies `mPartsOffset` (SCENE-EVIDENCE-1 rule 3) in `stage export`. It lifts STAGE-IMPORT-1's group-offset refusal and makes the stage 2 claim proven. Moves +0, but protects 5 cells.
5. **EYELIDS-0.** 30 min, research only. Is montage 70 a run-time blink state (a permanent limit) or a look line to apply? Moves +0, and settles enemy 2.
6. **ROUTE-RECHECK-1.** 1 h. Re-run the motion Blender loop and the goblin's `mod build` and `mod check` on main's build, so the three recounted cells rest on a current run. Moves +0.

**Dropped as permanent, each one the client itself shows the same way:**
- the goblin's rest pose (the asset's own bind pose, ENEMY-REST-POSE-0);
- 11 view-dependent `tAlbedoBlendMap` lines;
- the `DDCube0_CM` render target;
- Leo's eye-colour pair (a glTF limit).

## Files
- The goblin's export used for the line counts (on main 3950fb3): `C:/ddon-dwarf-reconstructor-rust/target/scratch/enemy-rest-pose-0/enemy-010100.txt`.
- Nothing was written under `target/scratch/mod-route-recount-1/`.
