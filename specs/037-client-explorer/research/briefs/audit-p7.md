Slots: none.

# Brief: plan-AUDIT-P7: the audit on explorer main: the lead measured again, every archive entry by class, the field values sampled (037 B2095, B2149)

Role: implementer, plan-AUDIT-P7. Backlog B2095, B2149 (037). Size M. Time box: 2 hours. At 1 hour 45, commit and end with a handoff and receipt.

IDA: none.

## Why

037's lead, classes read and written back byte for byte, stands at **295 of 295** with 0 files carried, but it was last measured 2026-12-04 on the REGIONS-MATERIAL-1 tip; nobody has run `verify` on today's main (f813433 or later). STATUS-037 (`specs/037-client-explorer/research/status-037/report.md`, its table's "All resources" and "Read and write" rows) found the file total at 295 classes and `verify --entries` at 295 unmeasured, and the mod route's motion steps 3-4 and enemy step 5 counted from older commits (2d65f6d, 48ed3f3). The round-trip plan's last package, plan-P7 (`specs/037-client-explorer/research/rethink-037/plan.md`), is this audit: a file that differs reopens its class.

## Do

1. **Build once** (release) on the lane, then `verify` over `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (read-only): classes read, classes writing back, files carried, classes framed, each with its command and wall; and `verify --entries` (every archive entry by class, 319,556 at 273 classes on 12-03). Compare with the 12-04 numbers; any class that no longer round-trips is a finding with its first failing file.
2. **The full conformance once** (the explorer's conformance suite on the client, release), its counts.
3. **Field values against the engine's:** the reconstructor harness's field dump (164 table roots; the explorer's `fields` command and the reconstructor's harness dump, per `research/rethink-037/plan.md` plan-P7) compared with the explorer's documents on a sample of each class that has both (10 files a class, seeded). A value that differs reopens the class: report it, do not fix it here.
4. **B2149:** rerun the motion Blender loop (unedited and three edits at 30 fps) and the goblin's `mod build` and `mod check` on this build (MOD-ROUTE-RECOUNT-1's commands, `research/mod-route-recount-1/`), so the mod route's 24 of 24 rests on today's main.

## Today's layout

- **Where you work:** the D: lane worktree `D:/ddon-client-explorer-wt/model-vertex-1`, `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -C audit-p7 main` (main f813433 or later). Its target dir stays on D:. Run `cargo clean` there at the end.
- **Your receipt:** on branch `037-audit-p7` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/audit-p7/` (cut logs to the lines the receipt cites; no file over 256 KB).
- **Memory:** `CARGO_BUILD_JOBS=8`. Other agents and the reconstructor's milestone are running.
- **Never:** write into the client folders; commit client bytes; push. No code change is expected: if a fix is needed, file it in the handoff.

## Gates

| Gate | Seconds |
|---|---|
| the release build | about 660 |
| `verify` and `verify --entries` | about 350 each |
| the conformance run | its measured value |
| the field sample and B2149's loop | under 1,200 together |

## Done

- **The receipt** states M, classes read, classes writing back, files carried and classes framed, entries by class, each with its command, plus the field sample's differing classes and B2149's step results.
- `done = "B2095, B2149"` when every number is measured on today's main; a class that reopens becomes a backlog item named in the handoff.
