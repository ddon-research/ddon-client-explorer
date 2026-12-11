Slots: none.

# Brief: plan-SHADER-APPLY-RESEARCH-1: exported models drawn with the game's own shaders (037 B65)

Role: researcher, plan-SHADER-APPLY-RESEARCH-1. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-02: "We should also perform research on applying the game's shaders." The standing rules for 037:
- The CLI comes before the GUI: the explorer's GUI waits until the CLI is a solid foundation.
- No ad-hoc scripts in the end product: exports resolve their own dependencies and warn when incomplete (B62).
- Every sample is checked in Blender headless before the user sees it.

## The question

How close can an exported model come to the game's look? The answer must come from the game's own shaders and material data, not hand-tuned materials. Two routes, and what each takes:

- **(A) Translated materials.** Each MT material (its technique, its parameters, its texture slots: BM, NM/NM_HQ, MM, CMM, NUKI and the rest, and the tints from the material controller and the palettes) maps to a Blender node graph and to glTF's PBR plus extensions. The mapping is derived from what the game's pixel shader does with each input, read from the decompiled HLSL. Which techniques cover how many of the 188,920 primitives?
- **(B) The game's shaders run as they are.**
  - SHADER-HLSL-1 decompiles all 3,104 root programs to HLSL, D3D9 SM3, from the June 2010 fxc.
  - Can a small reference renderer draw an exported model with the original programs? Options: wgpu or D3D11 through a translation (naga, DXBC to SPIR-V, D3D9 on 11), or D3D9 itself on Windows.
  - It needs the constant buffers the game fills: the camera, the lights and the material parameters.
  - Say which route is feasible, at what cost, and what it gives the user: ground-truth renders to judge route A against.

## Where things stand (read, don't redo)

- **037 `tasks.md`:**
  - done: plan-SHADER-1 (rShader2 `.mfx`, rShaderPackage), plan-SHADER-EXTRACT-1, plan-SHADER-HLSL-1 (`shader hlsl`), MODEL-SHADER-RESEARCH-1 (its report `research/model-shader-research-1/report.md`);
  - open: B55 SHADER-PASS-MAP-1 (`calcShaderID`'s inputs, the passes), B56, B57 and B60 HLSL-1, B63 MODEL-IBM-1 (the export's alpha modes and shadow proxies).

  Print one section with `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md '<heading>'`.
- **The explorer** at `D:/ddon-client-explorer` (main), and its release binary `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe` (`shader --help`, `model --help`).
- **The client docs** `D:/ddon-data-s2/docs/explanation/resources/models-and-materials.md`, `effects.md`, `erosion.md` and `equipment-parts.md` (the material controller, cDDMaterialCtrl), and their class pages.
- **The sample** `target/explorer-samples/npc-n0005/` (README; matrices fixed by hand until B63) and `n0005_00_combined_clean.gltf`. Use one armour piece and the face as test subjects.
- **Blender 5.3 runs headless:** `C:/Tools/blender-5.3/blender.exe -b --factory-startup --python <script> -- <args>`. The probes are in `specs/037-client-explorer/research/scripts/npc-sample-1/`:
  - `blender_parts.py` renders views;
  - `DDON_ENGINE=BLENDER_EEVEE` renders with transparency and lighting.

## Do

1. **The census.**
   - The materials' techniques and shader ids across the client's models: the top techniques by primitive count.
   - For the top 5: the pixel shader's use of each texture slot and parameter, from the decompiled HLSL, citing the program and the lines.
2. **Route A on one armour piece and the face.** Build the node graph from step 1's reading, through a script under `specs/037-client-explorer/research/scripts/shader-apply-research-1/`. Render it next to the current PBR export in EEVEE.
   - Say what each map does (for example, what MM's channels are).
   - Say what is still a guess.
3. **Route B's feasibility.**
   - Try the smallest proof that fits the time box: one vertex and pixel program pair compiled for a modern API, drawing one primitive with its textures.
   - Or, if no route fits, the reasons and the options with their costs.
   - New tools are fine to try in `target/scratch/`; name each crate or tool with its licence.
4. **The cut.** CLI packages in dependency order, each with its first measurable step and its acceptance. Candidates:
   - a material translator in `model export` (glTF extensions plus a Blender node-graph script, or a `.blend` writer);
   - a reference renderer (`render` command);
   - the tints and status modes from the material controller (erosion and corruption).

   Say what it shares with B55, B63 and the enemy and GUI research (B66, B67).

## Never

- Never change git state or any code in either repository.
- Never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client/`.
- No model call.
- Outputs go under `target/explorer-samples/shader-apply/` and are written by your scripts. The Write tool works only under `specs/*/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/shader-apply-research-1/report.md`. The report holds:
- the census;
- what each top technique's maps do, with their citations;
- route A's renders;
- route B's verdict;
- the cut;
- what you are least sure of.
