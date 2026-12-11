Package 037 plan-SHADER-PROGRAMS-1 (backlog B2374, B2417). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC. It fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it. Counts on the shader line: 177 of 7,860 shader requests reached (the lead, which this package doesn't move); programs compiled 141 of 299 at the default states; byte-identical 10 of 3,104 (this package moves these two).

First reply with one line: `ack SHADER-PROGRAMS-1 <git rev-parse --short HEAD>`.

**Branch:** work in a worktree on a branch `shader-programs-1` from main (a14f63b or newer). If the session didn't create one, run `git worktree add .claude/worktrees/shader-programs-1 -b shader-programs-1 main` and work there.

**Never:** push (to GitHub or anywhere); run or sign in to codex or agy; read any key or credential file; write outside this worktree, `F:\scratch\shader-programs-1` and `F:\scratch`; install anything system-wide; use Python (the explorer's AGENTS.md forbids Python helpers; `python` here is the Store stub). Commit with the git identity already configured globally. If a commit-signing step fails, stop and report.

**Inputs (read-only):**
- The client: `F:\DDON_02030004\Dragon's Dogma Online\nativePC` (archives only, no extracted loose files). Double-quote the path. Extract only what you need (for example `sa/DX9/root.arc` and `usershader/DDOShaderPackage.mfx`) into `F:\scratch\shader-programs-1`.
- fxc: `F:\tools\fxc\fxc.exe` (9.29.952.3111, June 2010 DX SDK, the version the game's shaders were built with; check `fxc /?` reports it, else stop).

**Do:** the shader writer's first errors, so more of the package's programs compile and match.
1. In `crates/ddon-schema/src/shader/source/{program,direct3d9,expression}.rs` and `source.rs`:
   - no semantic on a void function (FDissolve 5, FVertexDisplacement 2);
   - overloads by argument count (FViewProj 2, sampleDepth);
   - VFACE for isfrontface (1);
   - then Load and SampleCmpLevelZero in the 5 functions that use them.
   Add one test row each in `crates/ddon-schema/tests/shader_source.rs`.
2. `shader programs <mfx> --out D --fxc F --package S` in `crates/ddon-cli/src/shader/source.rs` only (ProgramsArgs, run_programs; never `crates/ddon-cli/src/shader.rs`, another package owns it). It compiles each program with `/Zpr` and matches it against the package, on whole bytes and on instructions alone. Reuse shader hlsl's fxc runner and `shader_package::hlsl::compare`, and copy neither. It prints:
   - compiled N of M;
   - byte-identical and instruction-identical;
   - the first error per program, grouped by cause.
   Add a test in `crates/ddon-cli/tests/it/shader_programs.rs`.

Out of scope: vertex output packing (SHADER-TREE-3 cause 3). Each new rule fails closed. Mark any value not read from a source with `// inferred:` and say so in your reply.

**Gates** (record each command's exit and seconds):
- `cargo test -q --locked -p ddon-schema --test shader_source`
- `cargo test -q --locked -p ddon-cli --test it shader_programs`
- `shader programs` on the extracted DDOShaderPackage.mfx, before and after your change
- `cargo xtask check`
Conformance runs on the main PC after the merge, so don't run it here.

**Done:** commit on your branch, then reply with:
- the branch and head commit, and the commits;
- each gate command with its exit and seconds;
- compiled, byte-identical and instruction-identical, before and after, with the first errors by cause;
- the files touched and any public API change;
- what is left.
Then end your turn.
