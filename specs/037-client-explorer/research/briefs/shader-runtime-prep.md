Slots: none.

# Brief: plan-SHADER-RUNTIME-PREP: how to read the shader requests from the running PC client, and whether the hash can be solved offline (037 B2465)

Role: researcher (IDA), read-only. Budget: 45 min. Write only `specs/037-client-explorer/research/shader-runtime-prep/report.md` and scripts beside it. Do not start the game client, attach a debugger, or install anything: this package designs; the user decides the run.

IDA: the PC 02030004 database, `D:\research\DDON-binaries\IDA9.5\PC_DDON_02030004_2017_03_16\DDO_v2.3.0_unpacked.exe.i64`, on a private copy under `target/ida/`, read-only through idalib, closed without saving.

## Lead

037's lead is shader requests reached, of 7,860 (the user, 2026-12-06). It stands at 177, found by static rules one package at a time (SHADER-SLOTS-1 to -5). This package moves none itself; it decides the route that moves the rest.

## Why

The user, 2026-12-06: "If we understand this problem so well, what is slowing it down? … What are we permuting? Are there smarter ways? Are we lacking some runtime data? Should we look for more debugging tooling? DirectX PDBs exist and there are debugging tools as well like PIX which I have installed here and maybe checking something specifically at runtime could help?"

Today's method (`specs/037-client-explorer/research/shader-slots-5/handoff.md`; the explorer's `crates/ddon-schema/src/shader_package/key.rs` and `key/draw.rs` in `D:/ddon-client-explorer`): for each material, the effect defaults, the material's states and the product of the draw-time `DrawState` choices are turned into the request's words, hashed (CRC-32 high half, FNV-1 low half) and looked up in root.spkg's table. `research/shader-pick-2-prep/report.md` §5 named a run-time capture of `calcShaderID` (`sub_1571560`) as the decisive route on 2026-12-03, and it was never run.

## Answer, with evidence

1. **The capture by hook.**
   - Where to hook in 02030004, so the full word list (`a2..a5`) and the id are read at once: `sub_1571560`, or `rShaderPackage::getShader`.
   - The hook's log line, and how to tie each request to its draw: the material, the model, and the pass.
   - Whether the packed retail exe keeps that address at run time: its image base and ASLR, and whether the unpacked dump's addresses match the running image.
   - Which tool fits, for a 32-bit D3D9 client: x32dbg logging breakpoints, Frida, or a small injected hook DLL. For each one, say what is already installed on this PC (check, don't install) and what it would cost.
2. **The graphics tools.** What each would add, read from its documentation:
   - PIX for Windows from the June 2010 DirectX SDK, which supports D3D9: the per-draw bound VS and PS and their constants.
   - apitrace, if present.
   - The modern PIX, which is D3D12 only: say so if it can't open D3D9.
   - Microsoft's public d3d9 PDBs (the symbol server): say whether they add anything beyond the runtime's own frames.

   These tools see the bound programs, not the request words. Say what each mapping is worth for the lead: material to program, but not the states.
3. **What the client needs to draw scenes.** Read it from the code and `docs/`, without running anything: does it reach the title screen or character creation without a server? The repository's server-side notes may say whether a private server reaches the world. List which of the 7,860 requests a title or creation screen could plausibly reach, by technique.
4. **The hash offline.** CRC-32 is affine over GF(2) for a fixed word count. For SHADER-SLOTS-5's reached templates (the same technique, pass and layout), work out whether unknown slot values can be solved from a table id's high half by linear algebra, with FNV-1 to confirm, instead of enumerating them. Run a small script on one template: hide one or two known slots of a reached request and recover them from its id. Report the pass or fail, the seconds, and how many of the 7,683 unreached ids share a template with a reached one.
5. **Recommend one route,** naming the count it would move and the first package's brief in outline.

## Done

The report answers 1–5 with evidence (addresses, tool documentation, the script's output), states what the user must decide (running the client, and under which tool), and says what lead change the recommended route could bring.
