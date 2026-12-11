Slots: none.

# Brief: plan-SHADER-PROGRAMS-1: the shader writer's first errors and `shader programs --fxc` (037 B2374, B2417)

Role: remote session on MorphoServer (desktop-app SSH connection `MorphoServer`, `F:\ddon-client-explorer`), plan-SHADER-PROGRAMS-1. Backlog B2374, B2417. Budget 2 h 30. Lead (requests reached) moves 0; it moves compiled (141 of 299) and byte-identical (10 of 3,104).

IDA: none. No model call.

The brief the session got is its start prompt, recorded here. The plan is `research/next-037-prep/report.md` (P2). The coordinator fetches the branch over SSH, re-signs it here and merges it (coordinate skill, "Remote devices"). Conformance runs here after the merge.

Its rules:
- **Never:** push; run or sign in to codex or agy; read a key; write outside its worktree and `F:\scratch`; install anything system-wide; use Python.
- **Inputs:** the client archives under `F:\DDON_02030004`, and fxc 9.29.952.3111 at `F:\tools\fxc\fxc.exe`.
- **Do:** fix the void-function semantics, the overloads by argument count, VFACE, and Load/SampleCmpLevelZero in `crates/ddon-schema/src/shader/source/**`. Add `shader programs --fxc --package` in `crates/ddon-cli/src/shader/source.rs` only.
- **Gates:** the shader_source and shader_programs tests, `shader programs` before and after, and `cargo xtask check`.
- **Reply:** the branch, head and gates with their seconds, the counts before and after, and the files.
