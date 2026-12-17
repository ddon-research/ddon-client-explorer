---
description: "Task list for Spec 043: HLSL Compatibility, Semantic Equivalence, and DX9 Bridge Parity"
---

# Tasks: HLSL Compatibility, Semantic Equivalence, and DX9 Bridge Parity

**Input**: Design documents from `/specs/043-hlsl-recompilation-accuracy/`
**Prerequisites**: `spec.md`, `plan.md`, `research/baseline-forensics.md`
**Concurrency Rule**: Execute **strictly ONE implementation subagent at a time** sequentially across waves (read-only Wave 0 researchers may run in parallel).

## Phase 1 (Wave 0): Setup, External Reference & PC 2.3 IDA Audit

- [x] T001 Record initial compiler/diff forensics baseline (`D3DCompiler_43` vs `47`, `launcher.spkg` 13-program autopsy, `root.spkg` 10% `def`-masking proof, `breakc`/`rcp` findings, `.mfx` 6-transform taxonomy) in `specs/043-hlsl-recompilation-accuracy/research/baseline-forensics.md`.
- [x] T002 [P] Clone `https://github.com/AndresTraks/HlslDecompiler` to `D:\research\HlslDecompiler` and evaluate its SM3 expression DAG, idioms, and control flow in `specs/043-hlsl-recompilation-accuracy/research/hlsl-decompiler-eval.md` (`B2949`)
- [x] T003 [P] Audit newly recovered March `02030004` PC 2.3 IDA database (`D:\research\DDON-binaries\IDA9.5\PC_DDON_2.3_recovery_2026-12-15\02030004\expanded\02030004.expanded.pe.i64`) read-only via private copy for any newly recovered `sShader2` / HLSL / draw-state functions in `specs/043-hlsl-recompilation-accuracy/research/pc-ida-shader-audit.md` (`B2950`)

---

## Phase 2 (Wave 1): 4-Layer Verification & Semantic Equivalence Engine (`US1`)

- [x] T004 [US1] Fix `Instruction::predicated` omission in `crates/ddon-schema/src/shader_package/sm3.rs` and `crates/ddon-cli/src/shader/source/specialize.rs`, and implement `sm3::canonical` (ABI/`def`/body split, `def` literal inlining, commutative normalization, temp alpha-renaming, full multi-diff counts, `instr_delta`) with unit tests in `crates/ddon-schema/tests/it/` (`B2951`)
- [x] T005 [US1] Implement pure-Rust 2×2-quad SM3 VM and seeded differential oracle `sm3::eval` (`crates/ddon-schema/src/shader_package/sm3/eval.rs` + `eval/ops.rs`) covering all SM3 opcodes, `texkill`, `mova` ties-to-even, `dsx`/`dsy`, and analytic mock samplers, plus opcode + planted-bug unit tests (`B2952`)
- [x] T006 [US1] Wire L1–L4 reporting (`CTAB.creator`, `CTAB.flags`, L2 semantic status, L3 canonical verdict & unmasked body buckets, L4 instruction/byte parity) into `crates/ddon-cli/src/shader/{hlsl.rs,disasm.rs}` and capture full `launcher.spkg` + `root.spkg` baseline sweep (`B2953`)

---

## Phase 3 (Wave 2): `.spkg` Recompilation Accuracy & Def-Use DAG (`US2`)

- [x] T007 [US2] Fix all L2 semantic divergences surfaced in Wave 1 plus verified decompiler bugs (`breakc` compound loop headers for `659/3,104` shaders, multi-use `rcp`→`/` folding, fused-multiplier `sincos` + paired `sincos(v, s, c)`, `mova` rounding, `break`/`breakc` liveness in `schedule.rs`, unrestricted `normalize`, `class == 2` matrix arrays, gradient-safe `[branch]`/`[loop]`) in `crates/ddon-schema/src/shader_package/hlsl/` with unit tests (`B2954`, `B2955`)
- [x] T008 [US2] Implement per-basic-block def-use DAG (`crates/ddon-schema/src/shader_package/hlsl/dag.rs`) for interleaved SM3 idiom recovery (`normalize`, `length`, `sqrt`, `div`, `trunc`, `floor`, `sincos`, `pow`, `mul(v, M)`) verified at `100%` L1+L2 across `3,140` client programs (`B2956`)
- [x] T009 [US2] Add optional `--effect <DDOShaderPackage.mfx>` metadata comment enrichment (`CB*__packedN.xyzw` names, `SS*__t*` split, `playout` `vN` labels) to `shader hlsl` with zero bytecode drift (`B2957`)

---

## Phase 4 (Wave 3): Custom DDON `.mfx` → `root.spkg` DX9 Bridge Parity (`US3`)

- [x] T010a [P] Convert downloaded official HLSL/DX9/MSVC PDFs (`C:\Users\morph\Downloads\{hlsl,windows-win32-direct3dhlsl,cpp-build-msvc-170}.pdf`) to markdown + shallow-clone/fetch `microsoft/hlsl-specs`, `microsoft/DirectX-Specs`, and `HLSLChanges.rst` under `D:\research\hlsl-docs\`, distilling DX9/SM3/FXC answers into `specs/043-hlsl-recompilation-accuracy/research/hlsl-spec-notes.md` (`B2963`)
- [x] T010 [US3] Wire `shader_reach` + `shader_enum` table-proven `(technique, pass, States, RequestHead) -> (vs_idx, ps_idx)` pairs into `crates/ddon-cli/src/shader/source/` (`shader programs --package`) with L1–L4 differential reporting (`B2958`)
- [x] T011 [US3] Empirically derive and implement Capcom's DX9 bridge transforms (`VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc` decode modes, `encode_targets` RT encode, `playout` `IEF_*` vertex decode, 19-signature VS→PS interpolator packing, `SQ_SYSTEM` / `CBUFFER` defaults) in `crates/ddon-schema/src/shader/source/` with unit tests per transform (`B2959`)
- [x] T012 [US3] Add CTAB + `SHADER::resources` reverse-mapping (and any newly recovered PC draw-state slot rules from Wave 0) to resolve unhashed `root.spkg` programs back to `.mfx` candidates (`B2960`)

---

## Phase 5 (Wave 4): Conformance Gates, Documentation, Retrospective & 5-Pillar Revalidation (`US4`)

- [x] T013 [P] [US4] Add fast non-milestone conformance rows in `crates/ddon-cli/tests/conformance/shader.rs` asserting L1 (`100%`) and L2 (`0` divergences) on `launcher.spkg` and a deterministic `root.spkg` sample (`B2961`)
- [x] T014 [P] [US4] Update manual documentation (`docs/manual/features/shaders.md`, `docs/manual/reference/commands.md`), run `ddon-editor`, `cargo xtask site --write`, and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml` (`B2961`)
- [x] T015 [US4] Run full verification (`cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`), write `specs/043-hlsl-recompilation-accuracy/research/retrospective.md`, and complete the mandatory end-of-spec revalidation, check, and improvement pass across **docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`)** before closing Spec `043` (`B2962`)

---

## Backlog

- [x] B2949 [high] HLSL-REF-1 (`specs/043-hlsl-recompilation-accuracy/tasks.md#phase-1` Wave 0, T002): clone `AndresTraks/HlslDecompiler` to `D:\research\HlslDecompiler` and evaluate SM3 expression DAG, idioms, and control flow in `research/hlsl-decompiler-eval.md`. (done 2026-12-16: `.NET 10.0.405` build + 5-shader head-to-head eval)
- [x] B2950 [high] PC-IDA-1 (`specs/043-hlsl-recompilation-accuracy/tasks.md#phase-1` Wave 0, T003): audit newly recovered March `02030004` PC 2.3 IDA database (`02030004.expanded.pe.i64` private copy) for any newly recovered `sShader2` / HLSL / draw-state functions in `research/pc-ida-shader-audit.md`. (done 2026-12-16: `sShader2::convertToHLSL` confirmed stripped; `sub_13EFE90`/`sub_13EF560`/`sub_131C1C0` & `ReferenceFunction` mapped)
- [x] B2951 [high] VERIFY-CANON-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us1,tasks.md#phase-2}` Wave 1, T004): fix `predicated` comparison in `sm3.rs`/`specialize.rs` and implement `sm3::canonical` section-split multi-diff comparator with unit tests. (done 2026-12-16: `sm3::canonical` + `shader_verify.rs`)
- [x] B2952 [high] VERIFY-EVAL-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us1,tasks.md#phase-2}` Wave 1, T005): implement pure-Rust 2×2-quad SM3 VM and differential oracle `sm3::eval` with opcode + planted-bug unit tests. (done 2026-12-16: `sm3::eval` + `ops.rs` + `compare.rs`, `def` pool isolation)
- [x] B2953 [high] VERIFY-CLI-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us1,tasks.md#phase-2}` Wave 1, T006): wire L1–L4 metrics and `CTAB` metadata into `ddon-cli shader hlsl` and capture `launcher.spkg` + `root.spkg` baseline sweep. (done 2026-12-16: `launcher` 36/36 L1+L2; `root` 3,104/3,104 L1, 3,020/3,104 L2, `0` eval errors, `84` genuine `fxc` miscompilations surfaced)
- [x] B2954 [high] SPKG-FIX-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us2,tasks.md#phase-3}` Wave 2a, T007): fix any L2 semantic divergences, `breakc` compound loop headers, multi-use `rcp`→`/`, and fused-multiplier/paired `sincos` in `ddon-schema/src/shader_package/hlsl/`. (done 2026-12-16: `3,140/3,140` 100.0% L1+L2 across `launcher.spkg` + `root.spkg`; compound `rep+breakc`, `vFace > 0`, `x != 0.0`, paired `sincos`)
- [x] B2955 [medium] SPKG-FIX-2 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us2,tasks.md#phase-3}` Wave 2a, T007): fix `mova` rounding, `break`/`breakc` liveness, unrestricted `normalize`, `class == 2` matrix arrays, and gradient-safe `[branch]`/`[loop]`. (done 2026-12-16: `break`/`breakc`/`breakp` liveness, `TEMP` `try_normalize`, commutative `try_div`; `mova` truncation + multi-use `rcp` + `class == 2` deferred to Wave 2b DAG)
- [x] B2956 [high] SPKG-DAG-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us2,tasks.md#phase-3}` Wave 2b, T008): implement per-basic-block def-use DAG (`hlsl/dag.rs`) for interleaved SM3 idiom reconstruction at `100%` L1+L2 equivalence. (done 2026-12-16: `3,140/3,140` 100.0% L1+L2; `root.spkg` `canonical-equivalent` `39 -> 469`, `instruction-identical` `277 -> 329`, `total-instr-delta` `+6,167 -> +1,165`; adversarial RAW/induction edge-case guards verified)
- [x] B2957 [low] SPKG-MFX-ANNOT (`specs/043-hlsl-recompilation-accuracy/{spec.md#us2,tasks.md#phase-3}` Wave 2b, T009): add `--effect <DDOShaderPackage.mfx>` metadata comment enrichment to `shader hlsl`. (done 2026-12-16: `hlsl/annot.rs` comment-only enrichment + control-char sanitization + `hlsl.json` byte-for-byte invariance verified)
- [x] B2958 [high] MFX-PROVEN-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us3,tasks.md#phase-4}` Wave 3a, T010): feed `shader_reach` + `shader_enum` proven targets into `shader programs --package` with L1–L4 diffing. (done 2026-12-16: `EnumeratedHit` `fn_choices`/`tex_choices`/`build_states`/`request_head` + `shader programs --proven` L1–L4 harness verified across `398` proven `.mfx`->`root.spkg` targets)
- [x] B2963 [medium] HLSL-DOCS-1 (`specs/043-hlsl-recompilation-accuracy/tasks.md#phase-4` Wave 3a, T010a): convert `hlsl.pdf`, `windows-win32-direct3dhlsl.pdf`, `cpp-build-msvc-170.pdf` to markdown and extract official HLSL/DX9/FXC spec rules from Microsoft specs/repos into `D:\research\hlsl-docs\` and `research/hlsl-spec-notes.md`. (done 2026-12-16: converted `116k+` lines under `D:\research\hlsl-docs\` and distilled Q1–Q4 rules into `research/hlsl-spec-notes.md`)
- [x] B2959 [high] MFX-BRIDGE-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us3,tasks.md#phase-4}` Wave 3b, T011): derive and implement Capcom DX9 bridge transforms (`VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc`, `encode_targets`, `playout` decode, VS→PS interpolator packing) in `ddon-schema/src/shader/source/`. (done 2026-12-16: all 6 transforms derived in `research/dx9-bridge-transforms.md` + implemented in `bridge*.rs` via `program_for_request` + 7 adversarial fixes verified; `--tier tier1` PS `3/3` `100%` L4/L2, `--tier small` PS `instruction-identical` `2 -> 54`, `abi-diff` `224 -> 47`)
- [x] B2960 [medium] MFX-REVERSE-1 (`specs/043-hlsl-recompilation-accuracy/{spec.md#us3,tasks.md#phase-4}` Wave 3c, T012): implement CTAB + `SHADER::resources` reverse-mapping and recovered draw-state slot rules. (done 2026-12-16: `ddon_client::shader_reverse` + `Effect::reference_functions` + pass-17/`tDSFBuffer` + `MaterialHit::tex_choices` + `shader reverse`; `6,738/6,738` shaders mapped, `Top-1 = 0.7989`, `Top-3 = 0.9374`, `MRR = 0.8650`)
- [x] B2961 [medium] HLSL-GATES-DOCS (`specs/043-hlsl-recompilation-accuracy/{spec.md#us4,tasks.md#phase-5}` Wave 4, T013–T014): add fast non-milestone shader conformance rows and synchronize `docs/manual/{features/shaders.md,reference/commands.md}`. (done 2026-12-16: `shader/hlsl_verify.rs` 3 fast rows + manual `shaders.md`/`commands.md`/`inspect-and-translate-shaders.md` polished & `zensical build --strict` passing)
- [x] B2962 [medium] RETRO-043 (`specs/043-hlsl-recompilation-accuracy/tasks.md#phase-5` Wave 4, T015): write `research/retrospective.md` and revalidate, check, and improve docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`) before closing Spec `043`. (done 2026-12-17: `cargo xtask check` 84.3% workspace, `cargo xtask doc` exit 0, `cargo xtask conformance shader` 20/20 passed, 5-pillar audit in `research/retrospective.md`)
