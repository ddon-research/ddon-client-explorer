Slots: none.

# Brief: plan-SHADER-SOURCE-0: a deterministic route to the shaders' full source (037 B2180)

Role: researcher (IDA variant), plan-SHADER-SOURCE-0. Backlog B2180. Read-only. Time box: 60 minutes.

## Why

**The user (2026-12-04):** "We should have a clean deterministic way to fully reconstruct the shader source. What has our approach been so far?" They added links on DXC, SPIR-V, shaderc, Clang's HLSL support, D3DDisassemble, DXVK and five HLSL decompilers. The B2180 item in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md` lists them all; print it with `rg -n '^- \[ \] B2180 '`.

**So far:**
- `shader hlsl` decompiles the bytecode of all 3,104 SM3 programs. With the June 2010 fxc 9.29.952.3111 `/Zpr`, 5 recompile byte-identical and 128 instruction-identical.
- MODEL-SHADER-RESEARCH-1 (`research/model-shader-research-1/report.md`) found the `.mfx` files keep 1,815 functions as statement trees, and the engine's `sShader2::convertToHLSL` with about 30 `write*` methods turns them into HLSL.
- LLM-SPEND-32 found that the PS4 02020005 ELF has **no code** for that writer: the linker removed it. Only a 72-byte static table survives.

**The count:** moves none now. It decides the route whose count is "programs recompiled byte-identical, of 3,104".

## Do

1. **Is the writer in a PC executable?**
   - Search the PC 2.3 client's executable(s) under `D:/DDON_02030004` (read-only) for the writer's text: `CB__packed`, `SS__t`, and the HLSL keywords and format strings a writer would emit (`float4`, `tex2D`, `register(`, `: COLOR`, and so on). Use `rg -a -c` / `rg -a -o -m`, and say which binary and how many hits.
   - If it's there, open the PC season 3 database `PC_DDON_03040008` (a lead only; the ida-tooling skill names it) or a private copy, find the functions that use those strings, and say whether they form the writer.
   - The DWARF names come from the PS4 declarations (`sShader2.h:338-408`).
   - Read-only: never rename, retype, comment or save.
2. **If the writer exists on PC:** estimate porting it to Rust in the explorer (functions, sizes, what it reads from the trees), and the proof: regenerate each program's HLSL, compile with fxc 9.29 `/Zpr`, compare bytes.
3. **If not:** check whether the tree-to-HLSL rules can be derived from the trees and the 3,104 compiled programs, with each rule proven by fxc byte equality. Name the first rules and the programs that pin them.
4. **The GUI's route** (short; the user's links, read the pages): which of DXC `-spirv`, Clang HLSL, shaderc, or our own SM3-bytecode-to-WGSL translation can give wgpu all 3,104 programs deterministically. Clang's targets per its HLSLSupport page. Whether DXVK's D3D9 path can take a replacement SPIR-V per shader. D3DDisassemble as an in-process disassembly oracle.
5. **The decompilers:** for each of the five the user named, its target (SM3 DXSO, DXBC SM4/5, DXIL), licence, and anything we should learn from it.

## Rules

- Read-only: write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-source-0/`, and make no git change.
- Never write into `D:/DDON_02030004`, `D:/ddon-client-explorer`, `D:/research` or `D:/ddon-data-s2`. Never delete files by hand.
- Never commit or print game data beyond short identifiers and counts.

## Done

- Your final message is the report, saved as `report.md` by the hook, at most 700 words, with tables as `.tsv` files beside it.
- It holds: the writer's presence, with its evidence; the recommended source route and its first package; the GUI's shader route; the decompilers' table; and the questions only the user can answer.
