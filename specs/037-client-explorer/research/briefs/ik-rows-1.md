Slots: none.

# Brief: plan-IK-ROWS-1: the game's IK solve as reference rows a Rust test can pin (037 B117)

Role: researcher, plan-IK-ROWS-1, read-only. Time box: 30 minutes. At 25 minutes, write what you have and end.

IDA: none.

## Why

MOTION-POSE-1 (037 B78, draft `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep5-enemy-motion/brief-draft-motion-pose-1.md`) ports the two-bone IK the client's limbs use into Rust. Its acceptance is "reproduces `game_solve` to 0.001 cm / 0.01°". MOTION-IK-EVIDENCE-1's `compare_ik.out` keeps only the largest error per chain, so a Rust test has no rows to pin.

## Inputs

- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-ik-evidence-1/report.md`, §5 the IK spec: the chain is joint numbers N, N+1 and N+2; the hinge is `up × normalize(mid.offset)`; the root sits at mOffset; keys interpolate by nlerp at 30 fps.
- `research/scripts/motion-ik-evidence-1/compare_ik.py` and `game_solve` in it, with the inputs it reads.

## Do

1. Copy `compare_ik.py` to `research/scripts/ik-rows-1/` and extend the copy to write `game_solve_rows.json`. Each row holds:
   - the motion, chain, frame, and the model's file;
   - the mid joint's model-space position (cm);
   - the root's world quaternion (x, y, z, w);
   - the end effector's target.

   Write a row for motions 0, 2, 161 and 193, chains 6, 10, 14 and 18, and the first, middle and last frame of each motion: 48 rows, or fewer where a motion lacks a chain (say which).
2. Run it and check two things:
   - the rows reproduce `compare_ik.out`'s maxima for those chains;
   - every quaternion has unit length to 1e-6.
3. Say in which units and frames the rows are written, so the Rust test can read them without the script.

## Never

- Never change git state, nor any code in either repository.
- Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/ik-rows-1/` and `research/scripts/ik-rows-1/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/ik-rows-1/report.md`. The report gives the rows file's path, its row count, the check against `compare_ik.out`, and the format in one paragraph.
