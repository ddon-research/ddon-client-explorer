Slots: none.

# Brief: plan-SHADER-SLOTS-0: the draw-time shader function slots' rules, from the PS4 ELF's draw code (037 B2186)

Role: researcher (IDA variant), plan-SHADER-SLOTS-0, read-only. Backlog B2186 (037). Time box: 45 minutes. At 40 minutes, write what you have and end.

Output under `specs/037-client-explorer/research/shader-slots-0/`: `report.md`, your scripts and their `*.out.txt`. Your handback's first line is `Report: specs/037-client-explorer/research/shader-slots-0/report.md`.

## Never, first

- **IDA is read-only:** open a private copy of the `.i64` under `C:/ddon-dwarf-reconstructor-rust/target/ida/` (the server's worker saves on exit), never the original. Never rename, retype, comment, patch or save the user's database.
- **The PS4 ELF only:** `D:/research/DDON-binaries/IDA9.5/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.i64`, built from AGENTS.md's ELF. Do no work on unpacking the PC executable: that topic is paused by the user.
- Never read Codex's auth file, the LLM key or its configuration, or `C:/Users/morph/crates-io-api-key.txt`. Never change git state.

## Why

037's shader lead is byte-identical programs, 10 of 3,104. SHADER-TREE-3b (handoff `specs/037-client-explorer/research/shader-tree-3b/handoff.md`; read it whole) harvested 50,270 materials and reached 0 of the 7,860 program requests. The reason: about 40 function slots in every material request (`FDynamicLight0`-`7`, `FLighting`, `FFog`, `FAlphaTest`, `FInstancingMultiply`, `FWorldMatrix`, `FMorph` and more) are set by the draw at runtime, and the explorer has no rule for them. The draw code is engine code (MT Framework's `nDraw`), the same logic on PS4 and PC, and the PS4 ELF carries its DWARF names.

## Do

1. **Find where a draw sets the slots:** `nDraw::MaterialStd` (and its `beginDraw` or the equivalent), `cDraw`, and the light, fog, alpha-test, instancing, world-matrix and morph setup. Use DWARF names and the decompiler as leads, and the reconstructor's own bundle, `output_2026-12-05_024_merge1089/`, for the classes' declarations and any rendered bodies.
2. **For each slot, write its rule:** which runtime fact chooses which function (light count, fog on or off, alpha test, instanced draw, skinning or morph), and the function names as the `.mfx` spells them.
3. **Say how the explorer gets each fact** for a static pairing: a material's own field, a model's vertex layout, a fixed default for a preview draw, or not knowable offline.

## Done

`report.md` gives:
- a table: slot, the function it picks, the rule, the source address and name, and the offline fact;
- what is not knowable offline;
- a ready-to-brief package that adds these as `DrawState` choices in the explorer's `shader_package::key` and reruns SHADER-TREE-3b's `harvest.sh`, with the expected change in requests reached.
