Slots: none.

# Brief: plan-MODEL-VERTEX-1: rModel's vertices decoded and encoded through the effect file's input layouts (037 B41)

Role: implementer, plan-MODEL-VERTEX-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants models converted to common formats and back. This is the step every model export needs.

## Where you work

A new explorer worktree on D with its target on C: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/model-vertex-1 -b model-vertex-1 main` (main 07c15ea), and `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` for every cargo call. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build; set `DDON_PS4_CLIENT_DIR` too when the PS4 cross-checks apply). The user's rules as they stand there: comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse. Never push; never write into the client folders. Scratch under your own worktree's `target/scratch/<package>/`. MOD-PACK-1 runs beside you in core-1 (archives, CLI): stay in rModel's vertex code and its tests.

## Do

From MODEL-SHADER-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/model-shader-research-1/report.md`) and SHADER-1 (merged 9a98aa3): all 188,918 rModel primitives resolve their input layout in the effect file by the handle's low 12 bits plus the stride.

1. **Prove the joint remap rule first** (the report names it), on every primitive with joints, before building on it.
2. **Decode** each primitive's vertex buffer into typed attributes (all 14 IEF formats, SCMP3N, S16N quantisation), through the layout SHADER-1 decodes; no per-class copy of the layout table.
3. **Encode** back: decode then encode byte-identical on every PC primitive (count them, name every failure class).
4. **Tests** (`tests/`): one case table per format (a value at each format's minimum, maximum and zero, and a quantisation boundary), the remap rule's rows, and one real primitive per layout family.

## Done

The tip with `cargo xtask check` green, the decode/encode counts, and the handoff. Hand back the tip; the coordinator reviews and merges.
