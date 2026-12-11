Slots: none.

# Brief: plan-MOTION-IK-EVIDENCE-1: the ELF's two-bone IK and motion application, for MOTION-POSE-1 (037 B78)

Role: researcher (IDA variant), plan-MOTION-IK-EVIDENCE-1, read-only. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: read-only, on a private copy of the 9.5 database under `target/ida/`, opened without saving. Facts come from the ELF's code and DWARF; IDA corroborates.

Usage: the user asked to cycle Leo's animations. MOTION-CODEC-RESEARCH-1 (`specs/037-client-explorer/research/motion-codec-research-1/report.md` §3) played decoded motions with a guessed two-bone IK. The hinge axis (legs local +X, arms ±Y) and the swing were its own choice. It did not apply the game's foot and ground correction (rLegCtrl, rIKCtrl). Before the Rust pose evaluator (B78) is built, the ELF decides these.

## Do

For each item, give: the function, its address range, the rule as the code computes it, and the instruction lines it rests on. Then say whether the research's guess holds.

1. **`uModel::updateMotionJointParamEx` and the `calcIk*` family.** How a jnt_type 23 or 24 chain is solved:
   - the hinge axis and the pole or bend plane;
   - the order of the swing and the bend;
   - how the end's rotation is set;
   - whether the targets are model space.
2. **Root motion:** joint 255 with usage 3 and 4. How it reaches the model's transform.
3. **Interpolation and frame rate:** `calcMotionKey`'s nlerp, and the frame rate a motion frame is played at (30 is assumed).
4. **Ground and foot correction:** whether rLegCtrl or rIKCtrl runs for an NPC playing an np400000 list, and what it changes.

## Where things stand

- **The bundle:** `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (search with `rg PAT output_2026-12-01_024_merge900`). Proven bodies are facts; stubs are not.
- **The research's script:** `specs/037-client-explorer/research/scripts/motion-codec-research-1/motion_to_gltf.py`, its IK as a reference.

## Never

- Never change git state, the code or the IDA database: no rename, retype, comment, patch or save.
- No model call.
- Write only under `specs/037-client-explorer/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/motion-ik-evidence-1/report.md`. The report holds:
- the rules with their evidence;
- the verdict on each of the research's choices;
- the corrected solve, written as a spec for the Rust evaluator;
- what stays unproven.
