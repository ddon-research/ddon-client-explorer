Slots: none.

# Brief: plan-SHADER-SLOTS-2: TMaterialStd at all-default states paired against the program table, to tell a PC draw path from a wrong texture-state rule (037 B2186)

Role: implementer, plan-SHADER-SLOTS-2. Backlog B2186 (037). Size S. Time box: 1 hour. At 50 minutes, commit and end with a handoff and receipt.

IDA: none.

## Why

SHADER-SLOTS-1 (yours; merged as explorer ec7f836) added the seven draw-time slot rules, and requests reached stayed at 0 of 7,860. Your handoff's first next step: pair `TMaterialStd` at all-default states against the table. A hit there points at the texture-state rule; no hit points at a PC draw path that differs from the PS4's.

## Do

1. In the C: lane (`C:/ddon-client-explorer-wt/shader-tree-1`, `git switch -C shader-slots-2 main`; main is ec7f836 or later), run the probe once with `TMaterialStd` and every slot at its default against `sa/DX9/root.spkg`'s request ids. Then do the same with each of your seven choices varied alone.
2. Report the requests reached in each run, and which single change, if any, first reaches one.
3. If none reaches a request, compare one request's key bits (its id decoded by `shader_package::key`) with the nearest computed key, field by field. Name the first field that differs.
4. Commit only probe code under the research folder, unless a library fix is plainly needed and tested. Run `cargo clean` with the lane's target at the end.

## Done

- **The handoff** gives the runs' counts, the first differing key field, and the next step: either a texture-state fix, or the PC draw path, which needs the PC database and so waits for the user.
- **The receipt** sets `done = ""`.
