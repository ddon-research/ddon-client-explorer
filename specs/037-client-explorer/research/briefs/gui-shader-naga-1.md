Slots: none.

# Brief: plan-GUI-SHADER-NAGA-1: the game's SM3 bytecode as naga modules, validated (037 B2187)

Role: remote session on the NanoPi (desktop-app SSH connection `nanopi`, `/home/sehkah/src/ddon-client-explorer`), plan-GUI-SHADER-NAGA-1. Backlog B2187. Budget 2 h 30. Lead (requests reached) moves 0. Its count is naga-validated programs, 0 to 3,104 ("validated", never "correct").

IDA: none. No model call.

The brief the session got is its start prompt, recorded here. The plan is `research/next-037-prep/report.md` (P3), and the coordinator approved the naga route (D2). The coordinator fetches the branch over SSH, re-signs it here and merges it.

Its rules:
- **Never:** push; run or sign in to codex or agy; read a key; use sudo; write outside its worktree and `~/scratch`; run more than one build at a time or more than 4 cargo jobs.
- **Do:**
  - make the SM3 decoder (`shader_package/hlsl/decode.rs`) public, never copied;
  - add a ddon-export `shader` feature that turns token streams into `naga::Module` (naga 30.0.2), checks them with the Validator, writes WGSL, and adds an externals.tsv row;
  - add `shader naga <spkg>` in ddon-cli `shader.rs` and `shader/naga.rs`;
  - add test rows per instruction class.
- **Gates:** the ddon-export `--features shader` tests, the ddon-cli shader tests, `shader naga`, and `cargo xtask check`.
- **Reply:** the branch, head and gates with their seconds, N of 3,104 with the refusals by cause, the files, and peak memory and swap.
