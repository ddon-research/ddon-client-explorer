# plan-NEXT-037-PREP (037 B2434): 037's next packages, each placed on a machine

Planner's report. Its Write was refused, so the coordinator saved it from the hand-back (2026-12-06), shortened. Explorer main a14f63b.

## The lead

The classes count is at its maximum: 293 of 293 on 02030004 and 292 of 292 on 02030010 (MorphoServer, `verify --entries`).

The planner proposes **shader requests reached, of 7,860** (root.spkg's request table) as 037's next lead. It stands at 177 at a14f63b. Byte-identical programs (10 of 3,104) and programs compiled (141 of 299) are reported beside it. This is the user's to rule on (D1).

## Packages

| Package | Machine | Lead | Other count |
| :--- | :--- | :--- | :--- |
| P1 SHADER-REACH-DEFERRED-1 | this PC (IDA, extracted files) | 177 -> N, if a rule from the code is found | |
| P2 SHADER-PROGRAMS-1 (B2374, B2417) | MorphoServer (Windows, fxc 9.29) | 0 | compiled 141 of 299, byte-identical 10 of 3,104 |
| P3 GUI-SHADER-NAGA-1 (B2187) | NanoPi (CPU only) | 0 | naga-validated 0 -> 3,104 |
| P4 TEXTURE-DECODE-1 (B2274, B10) | this PC (IDA, GUI) | 0 | BCX_YCCA_SRGB drawn pink; inferred BCX transforms cited |

**Globs are disjoint:**

| Package | Owns |
| :--- | :--- |
| P1 | `shader_package/key/**` |
| P2 | `shader/source/**`, ddon-cli `shader/source.rs` |
| P3 | `shader_package/hlsl*` decode, ddon-export `src/shader/**`, ddon-cli `shader.rs` and `shader/naga.rs`, the manifests, Cargo.lock, `externals.tsv` |
| P4 | ddon-export `texture/format.rs` |

- `xtask/public-api/ddon-schema.txt` is shared: whichever package merges second regenerates it.
- Conformance (shader, texture) is a milestone run, never per merge (the user, 2026-12-06).

**Gate seconds on this PC:**

| Gate | Seconds |
| :--- | ---: |
| shader_pick | 83 |
| lane `cargo xtask check` | 957 |
| `conformance shader` | 372 |

## The coordinator's rulings (2026-12-06)

- **D2, the naga route:** yes. A GUI route that translates the game's own SM3 bytecode into naga IR without HLSL is acceptable for drawing, and P3 goes ahead. It is counted as "validated", never "correct"; a draw check proves meaning later (B2337, or MorphoServer's iGPU).
- **fxc on MorphoServer:** this PC's June 2010 DX SDK fxc 9.29.952.3111 is copied, with `D3DCompiler_43.dll`, `d3dx9_43.dll` and `d3dx9_31.dll`, to `F:/tools/fxc/`. It is a portable copy, with no system install. `fxc /?` reports 9.29.952.3111.
- **Inference kinds:** P1 may use the kind SHADER-SLOTS-5 landed, marked `// inferred:`. A new kind stops and asks.
- **D1, the lead:** the user's.

## Deferred

- SHADER-REACH-CMD-1: `shader reach <client>` over the archives, so the lead can be measured on every machine. Lead 0.
- SHADER-WRITER-PC23-0: does the PC 2.3 exe hold the DX9 writer's output packing? 1,692 of the 3,104 are vertex programs. Lead 0.
- Not cut: B2337, B2333, B2161, B2398, B60, B38, B85.
