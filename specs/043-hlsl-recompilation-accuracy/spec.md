# Feature Specification: HLSL Compatibility, Semantic Equivalence, and DX9 Bridge Parity

**Feature Branch**: `main`

**Created**: 2026-12-16

**Status**: Closed (2026-12-17)

**Input**: Strategic reset on HLSL compatibility and recompilation accuracy across `.spkg` SM3 decompilation, `.mfx` DX9 bridge lowering, 4-layer equivalence verification, reference decompiler evaluation (`AndresTraks/HlslDecompiler`), and newly recovered PC 2.3 IDA database inspection (`02030004.expanded.pe.i64`).

**Primary Accuracy Goal & End-Use Context**:
- **Primary metrics:** **L1** (`100%` compile + ABI validity) + **L2** (`100%` pure-Rust SM3 semantic output equivalence) + **L3** (canonicalized structural multi-diff & zero spurious instruction bloat). **L4** (exact raw instruction/byte identity) is tracked strictly as an informational secondary benchmark — we do not chase `fxc`'s non-deterministic register/scheduler choices, and modern `fxc` producing tighter bytecode with identical output behavior is expected and desirable.
- **Target end uses:** (1) enabling full shader replacement and enhancement in `.spkg` from clean, readable, recompilable HLSL with guaranteed ABI and output behavior, and (2) mapping `.spkg` shader usage back to `.mfx` techniques, passes, materials, and render states for the GUI 3D viewer (`ddon-gui` / `ddon-render`).

**Research Inputs**:
- [Baseline Forensics](research/baseline-forensics.md)
- [HlslDecompiler Evaluation](research/hlsl-decompiler-eval.md)
- [PC 2.3 IDA Shader Audit](research/pc-ida-shader-audit.md)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - 4-Layer HLSL Verification & Semantic Equivalence Engine (Priority: P1)

As a graphics developer or CI maintainer validating SM3 decompilation and recompilation, I want a layered verification engine separating compilation/ABI validity (L1), pure-Rust differential mathematical equivalence (L2), canonicalized structural multi-diff (L3), and exact token/byte identity (L4), so compiler register/scheduler variance is never conflated with genuine semantic bugs and `def` differences no longer mask downstream body divergences.

**Why this priority**: Currently `sm3::compare` stops at the first raw token mismatch, so `1,680 / 2,824` (`59.5%`) of `root.spkg` failures terminate at instruction 0 (`the operands of def`) even though `98.7%` have underlying body diffs, while semantically identical `fxc` choices (`dp3` channel rotation, `rcp` register choice, `sqrt` interleaving) look identical in the metrics to broken math.

**Independent Test**: Unit tests in `crates/ddon-schema/tests/it/` verifying `sm3::canonical` (ABI checks, `def` literal inlining, commutative/alpha normalization, multi-diff counts, `Instruction::predicated` comparison) and `sm3::eval` (every SM3 opcode plus planted semantic-bug regressions), paired with `shader hlsl --fxc` emitting all 4 layers in `hlsl.json` across `launcher.spkg` and `root.spkg`.

**Acceptance Scenarios**:

1. **Given** an original and recompiled SM3 shader pair, **When** `sm3::canonical` compares them, **Then** ABI (`version` + `dcl`), `def` pool, and instruction body are evaluated independently without short-circuiting at instruction 0, and `Instruction::predicated` differences are never missed.
2. **Given** an original and recompiled SM3 shader pair, **When** `sm3::eval` executes deterministic 2×2-quad test vectors with analytic mock texture samplers across all SM3 opcodes, **Then** any mathematical divergence (`abs_err` / `rel_err` / ULP or `texkill` mismatch) is reported with the failing register, lane, and case index, while pure register/schedule/constant-packing rearrangements pass as semantically equivalent.
3. **Given** `launcher.spkg` (`36` programs) or `root.spkg` (`3,104` programs), **When** `ddon-client-explorer shader hlsl --fxc <fxc>` runs, **Then** `hlsl.json` and the summary report L1 compile/ABI rate, L2 semantic equivalence rate, L3 canonical verdict + unmasked multi-diff body buckets + `instr_delta`, and L4 exact instruction/byte parity with `CTAB.creator` & `CTAB.flags`.

---

### User Story 2 - `.spkg` SM3-to-HLSL Recompilation Accuracy & Def-Use DAG (Priority: P1)

As a shader researcher reading or recompiling `.spkg` HLSL, I want every decompiled shader in `launcher.spkg` and `root.spkg` to be 100% semantically equivalent to its original SM3 bytecode, free of spurious instruction bloat (`breakc` loop inflation, split multi-use `rcp` division, fused-multiplier `sincos` duplication, `mova` rounding drift), and backed by a per-block def-use DAG with optional `.mfx` metadata annotations.

**Why this priority**: Baseline forensics identified three verified decompiler gaps driving huge instruction bloat and body diffs (`breakc -> ifc + break_ne + endif` in `659 / 3,104` shaders, multi-use `rcp` division in `~19%` of `root.spkg`, and fused-multiplier `sincos` in `launcher.spkg` `PROG 04`), plus latent correctness/coverage gaps (`temps_dead_after` ignoring `break`/`breakc`, `mova` truncation, `try_normalize` restricted to outputs, `relative()` refusing `class == 2` matrix arrays, and split `cos`/`sin`).

**Independent Test**: `ddon-schema` black-box unit tests per bug/idiom/DAG rule + L2 semantic equivalence (`0` divergences) and L3/L4 regression checks via `shader hlsl --fxc` on `launcher.spkg` and `root.spkg`, plus `--effect <DDOShaderPackage.mfx>` annotation round-trip checks.

**Acceptance Scenarios**:

1. **Given** `launcher.spkg` (`36` programs) and `root.spkg` (`3,104` programs), **When** decompiled and recompiled with `fxc`, **Then** L1 compile/ABI validity is `100.0%` (`3,140 / 3,140`) and L2 semantic equivalence reaches `100.0%` (`0` mathematical divergences).
2. **Given** `rep` loops with `breakc`, multi-use `rcp + mul` divisions, and fused-multiplier `sincos` range reductions, **When** decompiled to HLSL, **Then** `[loop]` compound loop headers restore `rep` + `break_<cmp>`, shared `rcp` divisions fold to `/`, and arbitrary finite range multipliers fold into `sincos(v, dst.y, dst.x)`, eliminating the spurious instruction bloat in `launcher.spkg` `PROG 04` and `root.spkg`'s `breakc` / `rcp` families.
3. **Given** interleaved SM3 instructions, relative-indexed matrix arrays, `mova` address loads, or `--effect <DDOShaderPackage.mfx>`, **When** decompiled through the per-block def-use DAG emitter, **Then** interleaved idioms (`normalize`, `length`, `sqrt`, `div`, `trunc`, `floor`, `sincos`, `pow`, `mul(v, M)`) reconstruct cleanly and `--effect` adds accurate `CB*__packedN` / `SS*__t*` / `playout` metadata comments with zero bytecode drift.

---

### User Story 3 - Custom DDON `.mfx` → HLSL → `root.spkg` DX9 Bridge Parity (Priority: P1)

As a graphics researcher matching `DDOShaderPackage.mfx` passes against `root.spkg`, I want `shader programs --package` to target table-proven `(technique, pass, States, RequestHead) -> (vs_idx, ps_idx)` pairs from `shader_reach` and `shader_enum` and implement Capcom's DX9 bridge transforms (`VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc` decode, `encode_targets` RT encode, `playout` vertex decode, and VS→PS interpolator packing), so `.mfx` lowering reproduces real game shaders rather than failing on 24 blind presets.

**Why this priority**: Only `24 / 300` MFX pass programs (`9 / 3,104` `root.spkg`) match today because `specialize.rs` guesses `<= 24` blind presets and lacks Capcom's DX9 bridge transforms; wiring existing `shader_reach` (`177` hits) + `shader_enum` (`370+` hits) pairs turns each missing transform into a controlled single-variable diff.

**Independent Test**: `ddon-schema` unit tests per DX9 bridge transform + `shader programs DDOShaderPackage.mfx --fxc <fxc> --package root.spkg` (with proven-pair resolution) verified by the L1–L4 comparator on matched `(vs_idx, ps_idx)` pairs.

**Acceptance Scenarios**:

1. **Given** `DDOShaderPackage.mfx` and `root.spkg` (plus `shader_reach` / `shader_enum` proven keys), **When** `shader programs` compiles proven `(technique, pass, States, RequestHead)` targets, **Then** each compiled `.mfx` program is compared directly against its exact `root.spkg` `(vs_idx, ps_idx)` target across L1–L4.
2. **Given** table-proven pairs exhibiting `VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc` decode, `encode_targets` RT encode, `playout` `IEF_*` vertex decode, and VS→PS interpolator packing, **When** `Dialect::Direct3D9` emits HLSL for those pairs, **Then** the verified DX9 bridge transforms are emitted accurately and significantly raise L2/L3/L4 parity against `root.spkg`.
3. **Given** unhashed `root.spkg` shaders whose `CTAB` symbols and `SHADER::resources` handles match `.mfx` objects, **When** reverse-mapped or enriched with any newly recovered PC draw-state slot rules, **Then** candidate `(technique, pass, slot_bindings)` resolve without requiring exhaustive hash brute-force.

---

### User Story 4 - Reference Evaluation, Conformance Gates, Docs & 5-Pillar Closure (Priority: P2)

As a maintainer, I want external reference findings (`HlslDecompiler`) and PC 2.3 IDA audit findings documented up front, fast non-milestone shader conformance gates enforcing L1+L2 on `launcher.spkg` and a stratified `root.spkg` sample, synchronized manual documentation, and a verified end-of-spec 5-pillar closure.

**Why this priority**: Keeps verification fast in CI and developer inner loops while locking in regressions, keeping docs honest, and adhering to Spec Kit closure standards.

**Independent Test**: `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, and `cargo xtask site` + `zensical build --strict --clean`.

**Acceptance Scenarios**:

1. **Given** `DDON_CLIENT_DIR` and `fxc.exe`, **When** `cargo xtask conformance shader` runs, **Then** fast non-milestone conformance rows verify L1 (`100%` compile/ABI) and L2 (`0` semantic divergences) across `launcher.spkg` (`36`) and a deterministic `root.spkg` sample (reporting `unavailable` if `DDON_CLIENT_DIR` or `fxc` is absent).
2. **Given** completed implementation waves, **When** Spec `043` closes, **Then** `docs/manual/features/shaders.md` and `docs/manual/reference/commands.md` pass `ddon-editor` + `xtask site` + `zensical build --strict --clean`, `research/retrospective.md` is complete, and the 5-pillar audit passes.

### Edge Cases

- What happens when `fxc.exe` is missing from `PATH` and `--fxc` is omitted? Conformance tests report `unavailable`, never passed; CLI fails cleanly with a clear diagnostic.
- What happens when a shader contains `NaN`/`Inf`, `texkill`, uninitialized temp channels, `loop`/`aL`, or `CTAB.flags = 0x10c` (`/Od`)? `sm3::eval` detects `texkill` discard divergence and `NaN`/`Inf` mismatches deterministically; `shader hlsl` records `CTAB.flags` and handles `0x10c` without crashing.
- What happens when `D:\DDON_02030004\nativePC` is absent in CI? `cargo xtask check` stays 100% client-independent (`unavailable` for client suites), while pure unit tests in `ddon-schema` cover all canonicalizer, evaluator, DAG, and bridge rules synthetically.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST separate shader verification into four explicit layers (L1 Compile/ABI, L2 Pure-Rust SM3 Semantic Equivalence, L3 Canonicalized Multi-Diff, L4 Exact Token/Byte Identity) and MUST NOT omit `Instruction::predicated` in `sm3::compare` or `PackageIndex`.
- **FR-002**: `ddon-schema::shader_package::sm3::eval` MUST evaluate SM3 instructions over 2×2 pixel/vertex quads in pure Rust (`unsafe_code = "forbid"`, zero new third-party dependencies) with bounded step count, analytic mock samplers, and deterministic seeded differential testing.
- **FR-003**: `ddon-schema::shader_package::sm3::canonical` MUST decouple `version`/`dcl` ABI checks from `def` literal inlining and body instruction normalization, reporting full multi-diff counts and `instr_delta` rather than stopping at instruction 0.
- **FR-004**: `ddon-schema::shader_package::hlsl` MUST fix `breakc` loop lowering, multi-use `rcp`→`/` folding, fused-multiplier `sincos` + paired `sincos(v, s, c)`, `mova` rounding, `break`/`breakc` liveness in `temps_dead_after`, unrestricted `normalize` (including `TEMP`), `class == 2` matrix-array relative indexing, and gradient-safe `[branch]`/`[loop]` emission.
- **FR-005**: `ddon-schema::shader_package::hlsl` MUST use a per-basic-block def-use DAG to match interleaved SM3 idioms cleanly while preserving `100%` L1/L2 compatibility, and `ddon-cli shader hlsl` MUST support optional `--effect <mfx>` comment enrichment.
- **FR-006**: `ddon-cli shader programs` MUST support table-proven `(technique, pass, States, RequestHead) -> (vs_idx, ps_idx)` matching via `shader_reach` + `shader_enum`, and `ddon-schema::shader::source` MUST implement the empirically verified Capcom DX9 bridge transforms (`VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc` decode, `encode_targets` RT encode, `playout` vertex decode, and VS→PS interpolator packing).
- **FR-007**: All `.rs` files MUST stay `<= 800` lines, preserve hexagonal crate boundaries (`xtask/architecture/{crates,externals}.tsv`), and pass `cargo xtask check`, `cargo xtask doc`, and `cargo xtask conformance shader`.

### Key Entities

- **`CanonicalReport`**: Result of section-split SM3 comparison (`AbiDiff`, `DefLayoutOnly`, `CanonicalEquivalent`, `Differs` with multi-diff body buckets and `instr_delta`).
- **`QuadEvaluator` / `SemanticResult`**: Pure-Rust 2×2-quad SM3 VM and differential oracle returning `Equivalent { max_abs_err, max_rel_err, max_ulp, cases_run }` or `Diverged { case_idx, register, lane, original, recompiled, abs_err, ulp }`.
- **`ProvenTarget`**: Table-proven `(technique, pass, States, RequestHead) -> (vs_idx, ps_idx)` binding derived from `shader_reach` / `shader_enum` for exact `.mfx` ↔ `.spkg` differential testing.
- **`Dx9BridgeContext`**: Per-program `.mfx` lowering context carrying `playout`, `encode_targets`, `texture_crc` decode modes, and pass flags for Capcom's DX9 bridge transforms.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `launcher.spkg` (`36/36`) and `root.spkg` (`3,104/3,104`) achieve `100.0%` L1 compile + ABI validity and `100.0%` L2 pure-Rust SM3 semantic equivalence (`0` mathematical divergences).
- **SC-002**: Spurious instruction inflation from `breakc` (`659/3,104` shaders), multi-use `rcp` division (`~19%` of `root.spkg`), and `launcher.spkg` `PROG 04` (`+4` instrs) is eliminated, cutting `instr_delta` and raising L3 canonical equivalence while delivering clean, editable HLSL suitable for `.spkg` shader replacement/enhancement (L4 raw instruction parity tracked strictly as an informational benchmark).
- **SC-003**: `DDOShaderPackage.mfx` ↔ `root.spkg` parity via table-proven targets and DX9 bridge transforms exceeds Spec `042`'s `24/300` (`9/3,104`) baseline with verified unit/conformance tests per bridge transform and expanded `.mfx` ↔ `.spkg` shader usage mapping for the GUI 3D viewer.
- **SC-004**: `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, and `zensical build --strict --clean` all pass with zero warnings or regressions at spec close.
