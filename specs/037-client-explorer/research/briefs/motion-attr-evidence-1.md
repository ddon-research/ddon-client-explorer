Slots: none.

# Brief: plan-MOTION-ATTR-EVIDENCE-1: the motion attributes an NPC plays with, and why motion 193 sinks 15 cm (037 B78, B46)

Role: researcher (IDA variant), plan-MOTION-ATTR-EVIDENCE-1, read-only. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: read-only, on a private copy of the 9.5 database under `target/ida/` (`bash tools/ida/private_copy.sh <name>`), opened without saving. Facts come from the ELF's code and DWARF; IDA corroborates.

## Why

The user wants Leo's (NPC n0005) animations and poses cycled correctly. MOTION-IK-EVIDENCE-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-ik-evidence-1/report.md`, §2, §5, §6) fixed the IK and the root motion's closed form, but left two things open that decide B78's acceptance ("standing motions keep the feet within 0.5 cm of rest height"):
- the root-motion seed and absolute modes come from the motion attribute (2, 0x400, 0x10000, 0x20, 0x80, 0x2000, mirror 0x8100), set by `setMotionEx`'s callers, not traced;
- in motion 193 of `np400000_co.lmt`, the body lies about 15 cm through the ground, which no ground pass explains.

## Do

1. **The attribute's source for an NPC:** trace `uModel::setMotionEx` (and `setMotion`) callers on the NPC path (`uNpc`, `uHuman`, the action/state code that picks np400000 motions). Where does the attr come from: the call site's constant, the `.lmt`'s own per-motion attr field (`rMotionList` MOTION_INFO), or a table? Give the function, its address range, the rule, and the instruction lines.
2. **Per motion in np400000_co:** if the attr is in the file, list motions 0, 2, 161 and 193's attrs and say which seed and mode each plays with.
3. **Motion 193's 15 cm:** with the attrs and §2's closed form, compute the model placement over motion 193 (`specs/037-client-explorer/research/scripts/motion-ik-evidence-1/compare_ik.py` has the decoder and the solve) and say whether the right seed or mode lifts the body to the ground. If not, name the next candidate (a constraint, `mBaseTrans` at loop, the waist joint's track, a scale) with the code that would apply it.
4. **Lists:** whether each np400000 list's motions share one attr, so the export can read it once per motion.

## Never

- Never change git state, the code or the IDA database: no rename, retype, comment, patch or save.
- No model call.
- Write only under `specs/037-client-explorer/research/motion-attr-evidence-1/` and `research/scripts/motion-attr-evidence-1/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/motion-attr-evidence-1/report.md`. The report holds the attr's source with its evidence, the four motions' attrs and modes, motion 193's verdict with numbers, and the rule for the Rust evaluator (B78) in one paragraph.
