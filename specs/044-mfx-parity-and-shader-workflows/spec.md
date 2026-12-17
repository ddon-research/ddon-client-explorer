# Feature Specification: `.mfx` DX9 Parity Closure, HLSL Shader Replacement & GUI Shader Integration

**Feature Branch**: `main`

**Created**: 2026-12-17

**Status**: Closed

**Input**: Empirical closure of all remaining open HLSL/DX9 bridge gaps after Spec `043` ([open-gaps-forensics.md](research/open-gaps-forensics.md)), end-to-end HLSL shader compilation & safe `.spkg` replacement workflows, `shader_reverse` Phase-2 precision, and wiring Spec `043`/`044` capabilities into the GUI `.spkg` Inspector and 3D viewer.

**Research Inputs**:
- [Open Gaps Forensics](research/open-gaps-forensics.md)
- Spec `043` Forensics & Notes (`specs/043-hlsl-recompilation-accuracy/research/{baseline-forensics.md,dx9-bridge-transforms.md,hlsl-spec-notes.md,pc-ida-shader-audit.md,retrospective.md}`)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - `.mfx` -> `root.spkg` DX9 Bridge Parity Closure (Priority: P1)

As a graphics developer lowering `.mfx` passes to Direct3D 9 SM3 bytecode, I want to eliminate the 100%-identified `CTAB` declaration-ordering shifts, `INTRINSIC_CLIP = 13` off-by-one, `bool : VFACE` sign/cost bug, unbound-texture constant substitution, sub-4 `TEXCOORD#` mask mismatches, array over-reservation, PS-liveness over-pruning, and `playout` instancing/joint unpacking gaps, so table-proven `.mfx` -> `root.spkg` compilation achieves near-100% L1+L2 parity across `--tier small`, `--tier tier1`, and `--tier small --client`.

**Why this priority**: Post-Spec-043 forensics proved that 100% of remaining VS and PS `abi-diff`s and ~90% of PS / 100% of `tier1` VS L2 divergences stem from these exact, localized bugs rather than intractable compiler heuristics.

**Independent Test**: `ddon-schema` unit tests per fix plus `shader programs --proven --tier {small,tier1}` and `--tier small --client` with Win10 `fxc.exe`, alongside optional `sm3::eval` CTAB-name-aligned differential verification and read-only PC `sub_12E4D50` lookup for the remaining 7 `encode_targets` indices.

**Acceptance Scenarios**:

1. **Given** `DDOShaderPackage.mfx` + `root.spkg` under `shader programs --proven --tier tier1`, **When** `CTAB` `.mfx` object ordering, scalar `fScreenHalfPixelOffset`, `float4` `TEXCOORD#` padding, `pl=36/69` `POSITION0.w` packed joints, and `enc=0xa` depth bias are applied, **Then** both VS and PS reach `100%` L1+L2 parity (up from `0/20` VS and `3/3` PS).
2. **Given** `shader programs --proven --tier small` and `--tier small --client`, **When** `INTRINSIC_CLIP = 14`, `float : VFACE`, `Texture::values`, `COLOR0` struct-first placement, pack-before-prune, `texcoord[N]` array compaction, `DEPTH24` `0x0a`, and `ISI.instance_color`/`VERTEXCOLOR` defaults are active, **Then** PS `abi-diff` drops from `47`/`63` toward `0`, VS `abi-diff` drops by `100+` targets, and L2 semantic equivalence climbs from `39.9%`/`35.7%` toward `~100%`.

---

### User Story 2 - End-to-End HLSL Shader Replacement & Editing Workflow (Priority: P1)

As a modder replacing or enhancing client shaders, I want a first-class HLSL compilation & verification command (`shader replace --hlsl` / `shader compile`) in CLI and GUI that compiles edited `.hlsl` back to SM3 with the original program's flags, checks L1 ABI parity (and reports L2/L3 semantic/instruction diffs) before patching the `.spkg`, plus safer/cleaner `.spkg` HLSL decompilation (`annot.rs` trailing-`\` hardening and `mul(v, M)` matrix-multiply reconstruction).

**Why this priority**: Directly delivers the primary shader-editing workflow enabled by Spec `043`: replacing and enhancing game shaders safely from readable HLSL without manual `fxc` flags or silent ABI/regression footguns.

**Independent Test**: Unit/integration tests in `ddon-schema` and `ddon-cli` compiling edited `.hlsl` back into `.spkg`, refusing mismatched ABIs unless overridden, preserving byte-exact round-trip when packed, and reconstructing `mul(v, M)` + trailing-`\` sanitization cleanly.

**Acceptance Scenarios**:

1. **Given** a `.spkg` program index and an edited `.hlsl` file, **When** `shader replace --hlsl` (or GUI HLSL replace) runs with `fxc`, **Then** it compiles with row-major packing / original `CTAB.flags`, verifies L1 ABI compatibility (`version` + `dcl` inputs/outputs/samplers), reports L2 semantic & L3 canonical deltas, refuses ABI breaks unless `--force`, and writes a valid patched `.spkg`.
2. **Given** `.spkg` bytecode containing matrix multiplies or malformed `.mfx` comment strings ending in `\`, **When** `hlsl::decompile` / `decompile_with_effect` runs, **Then** trailing `\` cannot splice lines (verified L2 identical) and matrix multiplies recover clean `mul(v, M)` without instruction bloat.

---

### User Story 3 - GUI 3D Viewer & Inspector Shader Integration + `shader_reverse` Phase 2 (Priority: P1)

As a user inspecting 3D models and shader archives in `ddon-client-explorer-gui`, I want the `.spkg` Inspector to show `.mfx`-enriched HLSL (`decompile_with_effect`) and reverse-mapped `(technique, pass, slot_bindings)` candidates, the 3D viewer's `NativeSpkg` pipeline to resolve real `rTexture` decode formats and skinning weights instead of unnecessary fallbacks, and `shader_reverse` Phase-2 scoring to push Top-3 validation recall toward its static ceiling (~95%+).

**Why this priority**: Connects all Spec `043` CLI/library advances directly to the interactive GUI Inspector and 3D viewer.

**Independent Test**: `ddon-client` `shader_reverse` Phase-2 unit + recall validation tests, `ddon-render` unit tests for `NativeSpkg` texture/skinning/half-pixel handling, and GUI handler tests for `.mfx`-enriched Inspector / jump-to-program links.

**Acceptance Scenarios**:

1. **Given** an `.spkg` opened alongside a cached `DDOShaderPackage.mfx` in `ddon-gui`, **When** viewing a program's HLSL tab or Inspector metadata, **Then** it renders `decompile_with_effect` comments and lists top `shader_reverse` `(technique, pass, score, inferred_slots)` candidates.
2. **Given** a 3D model rendered in `NativeSpkg` mode in `ddon-gui` / `ddon-render`, **When** attaching materials, **Then** actual `rTexture` formats feed `resolve_spkg_binding_with_textures`, skinning weights match mesh vertex weights, `fScreenHalfPixelOffset` is zeroed for modern rasterization, and material diagnostics link directly to resolved `.spkg` programs.

---

### User Story 4 - Conformance Gates, Manual Docs, Hygiene & 5-Pillar Closure (Priority: P2)

As a maintainer, I want fast conformance gates covering proven `.mfx` parity and `shader replace --hlsl`, synchronized user documentation, cleaned-up `< 800`-line file budgets and `Cargo.toml` / `.agents/` rough edges, and a verified end-of-spec 5-pillar closure.

**Independent Test**: Unfiltered `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, `cargo xtask site --write`, and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`.

**Acceptance Scenarios**:

1. **Given** `DDON_CLIENT_DIR` and `fxc.exe`, **When** `cargo xtask conformance shader` runs, **Then** fast non-milestone conformance rows verify proven `.mfx` parity (`tier1` / `small` sample), `shader replace --hlsl`, and `NativeSpkg` texture resolution (`unavailable` when absent).
2. **Given** completed implementation waves, **When** Spec `044` closes, **Then** `docs/manual/{features/shaders.md,reference/commands.md,how-to/inspect-and-translate-shaders.md}` pass `ddon-editor` + `xtask site` + `zensical --strict`, and `research/retrospective.md` documents the verified 5-pillar pass.

### Edge Cases

- What if `shader replace --hlsl` is invoked with modified inputs/outputs/samplers? L1 ABI check rejects the mismatch cleanly before touching `.spkg`, unless explicitly overridden (`--force`).
- What if `DDON_FXC` / `fxc.exe` is unavailable in GUI or CLI? Replace/compile fails gracefully with an actionable diagnostic; GUI Inspector falls back cleanly without blocking viewing.
- What if `sub_12E4D50` or `.mfx` metadata lacks an `encode_targets` slot or a mesh lacks skinning weights? Fallback safely (`encode_targets = 0`, rigid identity weights) without panicking.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `ddon-schema::shader::source` MUST resolve CTAB global ordering by `.mfx` object ID / preamble-first `fScreenHalfPixelOffset`, keep `__invsize` inline with CBuffer globals, emit scalar half-pixel tail, fix `INTRINSIC_CLIP = 14`, `float : VFACE < 0.0`, unbound `crc == 0` -> `Texture::values`, `COLOR0` first in `__BRIDGE_PS_*`, `PC_DECODE_MODES` `0x0a` (`DEPTH24`), `float4` zero-padded `TEXCOORD#`, `texcoord[N]` compaction, pack-before-prune, `ISI.instance_color`/`VERTEXCOLOR` defaults, `pl=36/69` packed joint, `enc=0xa` depth bias, and the `sub_12E4D50`-verified `FOutputEncode*` indices.
- **FR-002**: `ddon-schema::shader_package::sm3::eval` MUST support optional CTAB-name-aligned differential evaluation alongside strict by-register mode for separating register-shift noise from math bugs.
- **FR-003**: `ddon-schema::shader_package::hlsl` MUST sanitize trailing `\` characters against Phase-2 line-splicing in `annot.rs` and reconstruct guarded `mul(v, M)` matrix multiplies while preserving `3,140/3,140` `100.0%` L1+L2 across `launcher.spkg` and `root.spkg`.
- **FR-004**: `ddon-cli` (`shader replace --hlsl` / `shader compile`) and `ddon-gui` (`Replace with HLSL...`) MUST compile edited `.hlsl` with original `CTAB.flags` / `/Zpr`, gate on L1 ABI compatibility, report L2/L3 diffs, and patch `.spkg` safely.
- **FR-005**: `ddon-client::shader_reverse` Phase-2 MUST score `req_res ∪ best_variant`, split VS/PS `CTAB`, and score `encode_target_hints` + SM3 semantic/opcode flags.
- **FR-006**: `ddon-gui` and `ddon-render` MUST wire `decompile_with_effect` and `shader_reverse` into the `.spkg` Inspector and pass real client `rTexture` formats, skinning weights, `fScreenHalfPixelOffset` zeroing, and jump-to-program links in 3D Viewer `NativeSpkg` mode.
- **FR-007**: File sizes (`<= 800` lines), hexagonal architecture, `Cargo.toml` warnings cleanup, `.agents/` hook polish, docs sync, and full workspace gates (`check`, `doc`, `conformance shader`) MUST pass at Spec `044` close.

### Key Entities

- **`BindingMode`**: `ByRegister` vs `ByCtabName` differential evaluation selector in `ddon_schema::shader_package::sm3::eval`.
- **`HlslReplaceReport`**: Compiled HLSL verification receipt (L1 ABI check, L2 semantic equivalence, L3 `instr_delta` & canonical verdict) guarding `.spkg` patching in CLI and GUI.
- **`ReversePassVariant`**: Per-variant resource/CTAB signature inside `shader_reverse` replacing coarse union denominators.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `shader programs --proven --tier tier1` reaches `100%` (`20/20` VS, `3/3` PS) L1+L2 parity; `--tier small` PS `abi-diff` drops `47 -> 0` and L2 semantic equivalence reaches `>= 98%` (`small` VS `abi-diff` `41 -> 0`).
- **SC-002**: `shader replace --hlsl` round-trips edited `.hlsl` safely into `.spkg`, blocks mismatched ABIs by default, and `.spkg` HLSL decompilation remains at `3,140/3,140` (`100.0%`) L1+L2 with `annot.rs` trailing-`\` hardening and `mul(v, M)`.
- **SC-003**: `shader_reverse` Phase-2 Top-3 recall reaches `>= 95%`, and `ddon-gui` / `ddon-render` expose `decompile_with_effect`, `shader_reverse` Inspector views, and real `rTexture` + skinning `NativeSpkg` bindings.
- **SC-004**: Full `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, and `zensical build --strict --clean` pass cleanly at Spec `044` close.
