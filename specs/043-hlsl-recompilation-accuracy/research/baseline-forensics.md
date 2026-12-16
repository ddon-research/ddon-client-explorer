# Baseline Forensics: HLSL Recompilation & DX9 Bridge Parity (2026-12-16)

Measured prior to Spec `043` implementation against `D:\DDON_02030004\nativePC` (`launcher.spkg`, `root.spkg`, `DDOShaderPackage.mfx`) using `D3DCompiler_43.dll` (`9.29.952.3111`), Windows Kits `10.0.22621.0` (`10.0.22621.5040`), and Windows Kits `10.0.26100.0` (`10.0.26100.9457`).

---

## 1. Compiler Forensics & DLL/Flag Sensitivity

- **Original compiler (`CTAB.creator`):** `100%` of `launcher.spkg` (`36/36`) and `root.spkg` (`3,104/3,104`) were compiled with **`Microsoft (R) HLSL Shader Compiler 9.29.952.3111`** (DirectX SDK June 2010, installed at `C:\Program Files (x86)\Microsoft DirectX SDK (June 2010)\Utilities\bin\x64\fxc.exe` and `C:\Windows\System32\D3DCompiler_43.dll`).
- **Original `CTAB.flags`:**
  - `launcher.spkg`: `36/36` `0x108` (`PACKMATRIX_ROWMAJOR | NO_PRESHADER`, default `/O1` + `/Zpr`).
  - `root.spkg`: `3,090/3,104` `0x108`; `14/3,104` pixel shaders `0x10c` (`SKIPOPTIMIZATION`, `/Od`: indices `1773, 1802, 1833, 1957, 1958, 1990, 2036, 2141, 2161, 2207, 2210, 2320, 2423, 2680`).
- **`D3DCompiler_43` (`9.29.952.3111`) vs `D3DCompiler_47` (`10.0.26100.9457`):**
  - `launcher.spkg` (`36/36`): **`36/36` (`100%`) instruction-identical** between `43` and `47` (`43` produces `2` `byte-identical` + `21` `instruction-identical`; `47` produces `0` `byte-identical` + `23` `instruction-identical`).
  - `root.spkg` (`N=60`, `len <= 90`): **`59/60` (`98.3%`) instruction-identical** between `43` and `47` (`47` matched `16/60`, `43` matched `15/60`).
  - **Speed:** `D3DCompiler_47` was **`12.7x` faster** than `D3DCompiler_43` on complex SM3 shaders (`2.08s` vs `26.42s` for the first `20` `root.spkg` programs).
- **Flag sensitivity on `launcher.spkg`:** `/Zpr` (default `/O1`), `/O0`, `/O2`, `/O3`, `/Gfp`, `/Gfa`, `/Ges`, and `/Zpc` all produced `23/36` across all 3 compiler DLLs; `/Od` (`2/36`), `/Gpp` (`8/36`), and `/Gec` (`11/36`, `19` failures) regressed.

---

## 2. `launcher.spkg` Complete 13-Diff Autopsy (`23/36` Identical, `13/36` Differ)

- **(a) Decompiler bug (`1/13`):** `PROG 04` (`vs_3_0`, `40 -> 44` instrs): fused `(2*pi/4096)*(1/2*pi)` misses `try_sincos` (`INV_TWO_PI` literal check), causing double range-reduction (`+4` instrs + extra `def c7`).
- **(b)+(d) `def` + scheduling/CSE (`3/13`):** `PROG 01` (`8/8`, `mov o0.zw`/`mul o1` swap flips `def c0`), `PROG 12` (`67->66`), `PROG 29` (`65/65`).
- **(c) Compiler version/flag drift:** `0/13`.
- **(d) Pure `fxc` scheduling / channel allocation / commutative canonicalization (`9/13`):** `PROG 00` (`27/27`), `PROG 09` (`23/23`), `PROG 15` (`15/15`), `PROG 16` (`16/16`), `PROG 17` (`42/42`), `PROG 20` (`37/37`), `PROG 28` (`12/12`), `PROG 30` (`25/25`), `PROG 33` (`42/42`).

---

## 3. `root.spkg` Stratified 10% Sample (`N=311`, `D3DCompiler_47 /Zpr`) & `def`-Masking Proof

Full `root.spkg` baseline (`shader hlsl --fxc` on `10.0.26100.0`): `3,104/3,104` compile, `280/3,104` (`9.0%`) `instruction-identical`, `2,824` `differs`, `3,104/3,104` Naga WGSL valid.

On the `N=311` stratified sample (`10.0%` of `root.spkg`, `0` compile failures):
- `the operands of def`: `157` (`50.5%`), `the operands of mul`: `33` (`10.6%`), `instruction-identical`: `27` (`8.7%`), `ifc where the original has breakc`: `25` (`8.0%`), `the operands of add`: `17` (`5.5%`), `the operands of dp3`: `13` (`4.2%`), `the operands of mov`: `13` (`4.2%`), `the operands of rcp`: `6` (`1.9%`), `mov where the original has mul`: `4` (`1.3%`), `mul where the original has texld`: `3` (`1.0%`), other: `13` (`4.2%`).
- **Unmasking `the operands of def` (`N=157`)** by inlining `def` values into body operands:
  - Pure `def`-only (`body-identical after def-value substitution`): **`2 / 157` (`1.3%`)** (`PROG 1030`, `PROG 2580`).
  - Genuine underlying body diffs masked by `def`: **`155 / 157` (`98.7%`)** — led by `the operands of mul` (`25`), `ifc where the original has breakc` (`21`), `the operands of mov` (`16`), `the operands of add` (`16`), `the operands of rcp` (`11`), `the operands of texld` (`9`).

### Verified High-ROI Decompiler Bugs & Gaps
1. **`breakc` → `ifc + break_ne + endif` (`659/3,104` = `21.2%` of `root.spkg`):** `+2` instrs per loop (`+6` per wind-loop shader). Replacing `if (cond) break;` with `[loop] for (int i0 = 0; i0 < N && !(cond); i0++)` (verified in-process with `D3DCompiler_47`) restores exact `defi + rep + break_<cmp>`.
2. **Multi-use `rcp` + `mul` → `/` (`~19%` of `root.spkg`):** When one `rcp` temp feeds multiple `mul`s, emitting `r0.xy / c14.y` instead of `r0.zz * r0.xy` restores `fxc`'s `mul dst, rcp_reg, vec` operand order.
3. **Fused-multiplier `sincos` (`launcher.spkg` `PROG 04`):** `try_sincos` only checks literal `INV_TWO_PI`. Also `statement.rs:166` and `idiom.rs:324` emit split `cos`/`sin` instead of `sincos(v, dst.y, dst.x)`.
4. **Code-audit correctness & coverage bugs:**
   - `sm3::compare` (`sm3.rs:356`) and `PackageIndex` (`specialize.rs:63`) ignore `Instruction::predicated`.
   - `schedule::temps_dead_after` (`schedule.rs:222-260`) omits `BREAK`/`BREAKC` exit paths.
   - `mova` (`statement.rs:265`) emits float assignment (truncation on array index) instead of round-to-nearest.
   - `try_normalize` (`idiom.rs:455-456`) restricts destination to `OUTPUT | COLOROUT` (missing `TEMP`).
   - `try_div` (`idiom.rs:534-540`) misses commutative `s2`.
   - `relative()` (`hlsl.rs:330`) rejects `class == 2` matrix arrays.
   - `[branch]`/`[loop]` (`statement.rs:205-230`) emitted unconditionally without checking gradient ops.
   - `add_expression`/`mad_expression` literal sign preservation missing for `mad` p3, `sub`, `mul`, `cmp`, `slt`, `sge`, `ifc`, `breakc`.

---

## 4. `.mfx` (`DDOShaderPackage.mfx`) → `root.spkg` Parity Baseline

- `shader programs --fxc --package root.spkg`: `300/300` (`100%`) compiled; `24/300` (`9/3,104` `root.spkg`) instruction-identical.
- **Bottleneck 1 — Blind matching (`specialize.rs`):** Only tries `<= 24` heuristic `DrawState`/single-slot presets per pass and ignores `shader_reach` (`177` material hits -> `147` shaders -> `65` VS + `30` PS) and `shader_enum` (`370+` enumerated system/post-process hits) already in `ddon-client`.
- **Bottleneck 2 — Stripped DX9 bridge transforms (`sShader2::convertToHLSL`):**
  1. `VPOS + 0.5` pixel-center offset (`wrapper.rs:455-460` lacks `+ 0.5`).
  2. `fScreenHalfPixelOffset` VS projection offset.
  3. `texture_crc` fetch decode (`0x80` sRGB `r * r` + 13 `PC_DECODE_MODES` in `key.rs`).
  4. `encode_targets` RT output encoding (`sqrt(r)` etc.).
  5. `playout` VS input decompression (`14` `IEF_*` formats, `v * 2 - 1`).
  6. Capcom's 19-signature VS→PS interpolator packer (`o1.xy: COLOR0` in `1,213/1,692` VS) + unresolved `SQ_SYSTEM` / `CBUFFER` `initial_values`.

---

## 5. Wave 1 Calibrated 4-Layer Baseline Scorecard (`sm3::eval` + `sm3::canonical`, `fxc` `10.0.26100.0`)

Measured with `ddon-client-explorer shader hlsl` after separating `def` constant pools from external uniform arrays (`def_c`/`def_i`/`def_b`) and `STEP_LIMIT = 65_536`:

### `launcher.spkg` (`36` programs)
- **L1 (Compile & ABI):** `36 / 36` compiled (`0` refused, `0` failed), **`0` ABI diffs** (`100.0%`).
- **L2 (Semantic Equivalence):** **`36 / 36` (`100.0%`)** (`0` diverged, `0` eval errors).
- **L3 (Canonical):** `23` `instruction-identical`, `1` `canonical-equivalent`, `12` `body-differs`, **`total-instr-delta = +2`** (`+4` from `PROG 04` sincos, `-2` CSE).
- **L4 (Informational Raw Parity):** `23 / 36` `instruction-identical` (`63.9%`).

### `root.spkg` (`3,104` programs)
- **L1 (Compile & ABI):** `3,104 / 3,104` compiled (`0` refused, `0` failed), **`0` ABI diffs** (`100.0%`).
- **L2 (Semantic Equivalence):** **`3,020 / 3,104` (`97.3%`)**, `0` eval errors, **`84` genuine `fxc` miscompilations**:
  - `79` wind-loop VS (`flags = 0x108`): `if (cond) break;` caused `fxc` to emit `break_ne -c0.y, -c0.y` (always false -> 255 iterations into out-of-bounds memory).
  - `5` `/Od` (`flags = 0x10c`) `VFACE` PS (`PROG 1833`, `2141`, `2161`, etc.): raw `vFace` `cmp` + `x + -0.0` + `if (x != -x)` chain caused `fxc /O1` to emit `cmp r0.x, vFace, c0.x, c0.x` (`0.5` on both branches).
- **L3 (Canonical):** `280` `instruction-identical`, `37` `def-layout-only`, `41` `canonical-equivalent`, `2,746` `body-differs`, **`total-instr-delta = +3,955`**.
  - Top unmasked body diff buckets: `the operands of mul` (`14,615`), `the operands of mad` (`12,849`), `the operands of mov` (`6,478`), `the operands of add` (`5,900`), `the operands of dp3` (`3,943`), `the operands of cmp` (`3,692`), `mad where the original has mul` (`2,306`), `the operands of rcp` (`2,036`), `endif where the original has breakc` (`1,968`), `extra ifc` (`1,953`), `extra breakc` (`1,947`), `mul where the original has mad` (`1,887`).
- **L4 (Informational Raw Parity):** `280 / 3,104` `instruction-identical` (`9.0%`).

---

## 6. Wave 2a Scorecard — `100.0%` L1 + L2 (`3,140 / 3,140`, `fxc` `10.0.26100.0`)

After Wave 2a fixes (`rep` + leading `breakc` compound loop headers, `x != -x -> x != 0.0`, `vFace > 0` `cmp`, paired `sincos(v, dst.y, dst.x)` with exact `INV_TWO_PI`, commutative `try_div`, `TEMP`-enabled `try_normalize`, and `break`/`breakc` liveness guards):

### `launcher.spkg` (`36` programs)
- **L1 (Compile & ABI):** **`36 / 36` (`100.0%`)** (`0` failures, `0` ABI diffs).
- **L2 (Semantic Equivalence):** **`36 / 36` (`100.0%`)** (`0` diverged, `0` errors).
- **L3 (Canonical):** `23` `instruction-identical`, `1` `canonical-equivalent`, `12` `body-differs`, `total-instr-delta = +2`.

### `root.spkg` (`3,104` programs)
- **L1 (Compile & ABI):** **`3,104 / 3,104` (`100.0%`)** (`0` failures, `0` ABI diffs).
- **L2 (Semantic Equivalence):** **`3,104 / 3,104` (`100.0%`)** (`0` diverged, `0` errors — all `79` dead wind-loop `break_ne -c0.y, -c0.y` and all `5` `/Od` `VFACE` `cmp` miscompilations resolved).
- **L3 (Canonical):** `277` `instruction-identical`, `26` `def-layout-only`, `39` `canonical-equivalent`, `2,762` `body-differs`, `total-instr-delta = +6,167` (note: Wave 2b `mova` rounding / `a0` & def-use DAG will target the `extra frc`/`add`/`mad` truncation overhead and `total-instr-delta`).

---

## 7. Wave 2b Scorecard — Per-Block Def-Use DAG, Loop Induction & `--effect` Enrichment (`3,140 / 3,140`, `fxc` `10.0.26100.0`)

After Wave 2b (`hlsl/dag.rs` + `dag_emit.rs` + `induction.rs` + `annot.rs`, `temps_dead_after` across `REP`/`BREAKC`/`ENDREP`, `class == 2` matrix indexing, `mova` `round()`, interleaved idiom recovery, and all 6 adversarial review fixes verified):

### `launcher.spkg` (`36` programs)
- **L1 (Compile & ABI):** **`36 / 36` (`100.0%`)** (`0` failures, `0` ABI diffs).
- **L2 (Semantic Equivalence):** **`36 / 36` (`100.0%`)** (`0` diverged, `0` errors).
- **L3 (Canonical):** `23` `instruction-identical`, `1` `canonical-equivalent`, `12` `body-differs`, **`total-instr-delta = +2`** (`unchanged`).
- **L4 (Informational Raw Parity):** `23 / 36` `instruction-identical` (`63.9%`).

### `root.spkg` (`3,104` programs)
- **L1 (Compile & ABI):** **`3,104 / 3,104` (`100.0%`)** (`0` failures, `0` ABI diffs).
- **L2 (Semantic Equivalence):** **`3,104 / 3,104` (`100.0%`)** (`0` diverged, `0` errors).
- **L3 (Canonical):**
  - `instruction-identical`: `277 -> 329` (`+52`)
  - `def-layout-only`: `26 -> 75` (`+49`)
  - `canonical-equivalent`: `39 -> 469` (`+430`, `12.0x`)
  - `body-differs`: `2,762 -> 2,231` (`-531`)
  - **`total-instr-delta`: `+6,167 -> +1,165` (`-5,002` instructions, `-81.1%` bloat reduction)**
- **L4 (Informational Raw Parity):** `329 / 3,104` `instruction-identical` (`10.6%`), `873 / 3,104` (`28.1%`) structurally/canonically matched (`instruction-identical + def-layout-only + canonical-equivalent`, up from `342 / 3,104` = `11.0%`).
- **Top `l3-body` buckets (`root.spkg`):** `the operands of mul` (`14,694`), `the operands of mad` (`13,235`), `the operands of mov` (`6,661`), `the operands of add` (`6,315`), `the operands of cmp` (`4,427`), `the operands of dp3` (`4,008`), `mad where the original has mul` (`2,464`), `mul where the original has mad` (`2,041`), `the operands of rcp` (`1,842`), `the operands of dp4` (`1,710`), `missing mov` (`1,688`), `mul where the original has add` (`1,620`). `extra frc` (`2,322`), `extra add` (`2,058`), and `extra mad` (`1,987`) are completely eliminated from the top buckets.

### `--effect <DDOShaderPackage.mfx>` Comment Enrichment (`B2957`)
- Verified across all `3,104` `root.spkg` programs (`--program 4`, `--program 2856` with `fxc`: `hlsl.json` byte-for-byte identical with and without `--effect`; enriches `CB*__packedN` lanes, `SS*__t*` sampler/texture pairs, and `playout` `vN` input layouts with ASCII control-char sanitization).

---

## 8. Wave 3a Table-Proven `.mfx` -> `root.spkg` Baseline & Official HLSL Reference Notes (`B2958`, `B2963`)

### Official HLSL / DX9 Reference Corpus (`B2963`, `D:\research\hlsl-docs\`)
- Converted to searchable markdown via `pypdfium2`: `hlsl.md` (`60` pages, `2,599` lines), `windows-win32-direct3dhlsl.md` (`2,780` pages, `63,223` lines), `cpp-build-msvc-170.md` (`1,891` pages, `50,425` lines).
- Cloned/fetched `--depth 1`: `HLSLChanges.rst` (`253` lines), `hlsl-specs/`, and `DirectX-Specs/`.
- Distilled DX9/SM3/FXC rules in `research/hlsl-spec-notes.md`: D3D9 integer pixel-center `VPOS` vs D3D10+ `0.5` offset, `ps_3_0` unclamped `COLOR` semantics + component-grouping/no-`COLOR`-mixing signature rules, `pow(|src0|, src1)` vs HLSL `NaN` warnings, `mova` `RoundToNearest` vs `(int)` truncate-toward-zero, `[branch]`/`[loop]` gradient rules, and `//` trailing-`\` line-splice lexer behavior.

### Table-Proven Harness Baseline (`shader programs --proven`, `fxc` `10.0.26100.0`)

1. **`--proven --tier small` (`DDOShaderPackage.mfx` + `root.spkg`):**
   - `329 / 7,859` requests (`370` hits) -> `298` unique `(stage, program_index, hlsl_hash)` targets (`52` VS, `246` PS; `0` refused, `0` invalid program refs).
   - **VS (`52` targets):** `0` compile failed, `51` `abi-diff`, `1` `body-differs`, `0` L2 `semantic-equivalent`, `52` L2 `semantic-diverged`, `total_instr_delta = +8`.
   - **PS (`246` targets):** `0` compile failed, `224` `abi-diff`, `20` `body-differs`, `2` `instruction-identical`, `15` L2 `semantic-equivalent`, `231` L2 `semantic-diverged`, `total_instr_delta = -1,816`.
   - **Direct Transform Isolation:**
     - `abi-diff` (`275/298` targets): `missing dcl TEXCOORD0/1` (`222`/`200`), `extra dcl COLOR0` (`97`/`73`) -> confirms Transform #6 (VS->PS interpolator packer).
     - `by-encode-targets 0x5` (`250` targets: `41` VS, `209` PS, `630` stage hits) accounts for `missing rsq` (`613`) + `missing rcp` (`465`) -> confirms Transform #4 (`encode_targets` RT `sqrt` encoding).

2. **`--proven --tier tier1`:**
   - `21 / 7,859` requests (`21` hits) -> `19` unique targets (`16` VS, `3` PS; `0` refused).
   - **VS (`16` targets):** `16` `abi-diff`, `16` `semantic-diverged`, `total_instr_delta = -15`.
   - **PS (`3` targets):** `1` `instruction-identical`, `1` `abi-diff`, `1` `body-differs`, `1` L2 `semantic-equivalent`, `2` `semantic-diverged`, `total_instr_delta = +11`.

3. **`--proven --tier small --client D:\DDON_02030004\nativePC`:**
   - Adds `177` material-reached requests -> `398` unique targets (`117` VS, `281` PS; `547` VS + `547` PS = `1,094` stage hits; `100` reached by materials, `298` enumeration-only; `0` refused, `0` invalid program refs).
   - **VS (`117` targets):** `116` `abi-diff`, `1` `body-differs`, `117` `semantic-diverged`, `total_instr_delta = +716`.
   - **PS (`281` targets):** `2` `instruction-identical`, `255` `abi-diff`, `24` `body-differs`, `15` L2 `semantic-equivalent`, `266` `semantic-diverged`, `total_instr_delta = -2,174`.

---

## 9. Wave 3b Scorecard — Capcom's 6 DX9 Bridge Transforms (`T011` / `B2959`)

Derived empirically in `research/dx9-bridge-transforms.md` and implemented via `ProgramWriter::program_for_request` (`BridgeRequest { head, paired_entry }`) across all 6 transforms (`VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc` fetch decode, `encode_targets` `FOutputEncode*`, `playout` `IEF_*` vertex unpack, and PS-liveness-pruned VS→PS size-descending `TEXCOORD0..8` bin packing + `o1.xy : COLOR0 = o0.zw`), plus all 7 adversarial review fixes verified (`0` compile failures, `0` refused, `0` invalid program refs, Win10 `fxc.exe` `10.0.26100.0`).

### Wave 3a -> Wave 3b Proven Deltas
1. **`--proven --tier small` (`DDOShaderPackage.mfx` + `root.spkg`):**
   - `targets`: `298 -> 302` (`unique-hlsl`: `342 -> 651`)
   - **VS** (`52 -> 54` targets): L4 `instruction-identical` **`0 -> 6`**, L2 `semantic-equivalent` **`0 -> 7`**, L1 `abi-diff` `51 -> 41`, `instr-delta total` `8 -> 63` (`avg = +1.17`).
   - **PS** (`246 -> 248` targets): L4 `instruction-identical` **`2 -> 54` (`27.0x`)**, L2 `semantic-equivalent` **`15 -> 99` (`6.6x`)**, L1 `abi-diff` **`224 -> 47` (`-79.0%`)**, `instr-delta total` `-1,816 -> +365`.
   - `missing rsq` (`613`) and `missing rcp` (`465`) eliminated from top body buckets; `TGUI:2` (`48` PS) `encode_targets = 0x5` `sqrt` bug resolved (`ident 0 -> 2`, `l2_eq 0 -> 6`).
2. **`--proven --tier tier1`:**
   - **PS (`3` targets):** L4 `instruction-identical` **`1 -> 3` (`100.0%`)**, L2 `semantic-equivalent` **`3 / 3` (`100.0%`)**, `abi-diff` `1 -> 0`, `instr-delta total = 0` (`avg = 0.00`).
   - **VS (`16 -> 20` targets):** L1 `abi-diff` **`16 -> 5`** (`1500_vs` `encode_targets=0xa` `COLOR0` fixed).
3. **`--proven --tier small --client D:\DDON_02030004\nativePC`:**
   - `targets`: `398 -> 464` (`unique-hlsl`: `411 -> 864`)
   - **VS** (`117 -> 181` targets): L4 `instruction-identical` **`0 -> 6`**, L2 `semantic-equivalent` **`0 -> 7`**, L1 `abi-diff` `116 -> 168`, `instr-delta total` `+716 -> -724`.
   - **PS** (`281 -> 283` targets): L4 `instruction-identical` **`2 -> 56` (`28.0x`)**, L2 `semantic-equivalent` **`15 -> 101` (`6.7x`)**, L1 `abi-diff` **`255 -> 63` (`-75.3%`)**, `instr-delta total` `-2,174 -> 0`.

### Remaining Diagnosed Gaps (for Wave 3c / Future Refinement)
- `CTAB` cbuffer declaration ordering & `row_major` packing diffs (e.g., `0140_vs` `fView` vs `fSbNullWorldMatrix`, `1748_ps` `TGUI:1` `fGUIUVClamp` vs `CBROPTest`).
- `MaterialHit` in `ddon-client` does not yet carry `tex_choices` for material-reached PS targets under `--client`.
- Unobserved `PC_DECODE_MODES` (`0x1`, `0x8` linear, `0x9`, `0xa`, `0xf`, `0x14`, `0x18`) and `encode_targets` indices `{1, 2, 3, 7, 8, 11, 13}`.

---

## 10. Wave 3c Scorecard — Reverse-Mapping (`shader_reverse`), Recovered Reach Rules & `MaterialHit::tex_choices` (`T012` / `B2960`)

Implemented `ddon_client::shader_reverse`, `Effect::reference_functions` (`FLocalWindReference -> FLocalWind`, `FBruteForceLightingNullLightTexture -> FLighting`), deferred pass-17 / `tDSFBuffer` bindings, `MaterialHit::tex_choices` wiring into `shader programs --proven`, and `ddon-cli shader reverse`, plus all 3 adversarial review fixes verified.

- **`shader reverse` on `root.spkg` + `DDOShaderPackage.mfx` (`--validate-tier small --client`):**
  - `total shaders`: **`6,738 / 6,738`** (`top1 mapped: 6,738`, `unmatched: 0`)
  - `total programs`: **`3,104 / 3,104`** (`ctab parsed: 3,104`)
  - `resources resolved`: **`134,552 / 134,552`** (direct `Effect::objects` index lookup `raw >> 12 == 0`, with `SO_HANDLE` fallback)
  - Empirical recall across `527` hash-proven ground-truth hits (after compiler-injected CBuffer exemptions + MRT `desc_compatibility` fixes): **`Top-1 = 0.7989 (421 / 527)`**, **`Top-3 = 0.9374 (494 / 527)`**, **`MRR = 0.8650`**.
- **`shader_reach` on `02030004`:** `177 / 7,859` requests across `5` techniques (confirming PC runtime does not trigger `ReferenceFunction` or `tDSFBuffer` pass-17 hits via material files alone; `MaterialHit::tex_choices` now feeds active material texture decodes into `--proven`).
