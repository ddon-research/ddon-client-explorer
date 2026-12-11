Slots: none.

# Brief: plan-EDIT-LEDGER-1: the meter for "classes editable by field" (037 B2494)

**Role:** remote session on MorphoServer (`F:\ddon-client-explorer`), plan-EDIT-LEDGER-1, backlog B2494, budget 1 h 30.

**Lead:** classes editable by field. The user picked it on 2026-12-07 (DEFERRED-REJUDGE-037 D1). A static estimate puts it at about 258 of 295 (`research/deferred-rejudge-037/report.md` §2.1). This package makes the estimate a measured count, and moves no class.

IDA: none. No model call.

**The prompt:** the session's start prompt is `edit-ledger-1.prompt.md`, beside this file.

**Merging:** the coordinator fetches the branch over SSH, re-signs it and merges it. After the merge, on the main PC's full client (`D:\DDON_02030004\nativePC\rom`), it runs once:
- `verify`;
- the whole-client `import(export(f)) == f` audit.

That audit is a milestone run, not a gate.

**Next:** XFS-READABLE-1 (B2123, +21 classes). The user lifted its hold on 2026-12-07.
