Slots: none.

# Brief: plan-MODEL-SHADER-RESEARCH-1: models, textures, animations and shaders to common formats and back; the original shaders' recovery (037 B32)

Role: researcher, plan-MODEL-SHADER-RESEARCH-1. Time box: 90 minutes. At 85 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-01: "If we want to be able to adapt / modify model files and shaders we need to also be able to support exporting all necessary files to commonly supported shader and 3d model formats back and forth. I have blender installed and other 3d graphics tools. We should also check back if the original shader code can be recovered and compiled - I think it's HLSL based?"

## Never, first

Never change git state in any repository or the explorer's sources; you may build the explorer in your own scratch target (`CARGO_TARGET_DIR` under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-shader/`) and run tools on copies of client files in a scratch folder; never write into `D:/DDON_02030004` or `D:/ddon-data-s2/client/`. No model call; never read Codex's auth or the LLM key. Web research is allowed for public sources (name each URL); send no user details to outside services. Find Blender and the other 3D tools installed on this machine (Program Files, `where`), and use them only headless on scratch files.

## Do

1. **Models both ways:** what the explorer reads of rModel, rMaterial, rTexture, rMotionList/motions, skeletons and collision today (`D:/ddon-client-explorer` main, read with `git -C … show main:<path>`; design `specs/037-client-explorer/research/explorer-design-1/report.md`), and the mapping to glTF 2.0 (first), FBX, and Blender (via glTF or a Blender add-on): meshes and vertex formats, skinning and bone limits, materials and texture slots, animations, LODs, collision. Prior art: Noesis plugins, MT Framework tools (MHW/RE/DD:DA modding: `mod3`/`MrlTool`/blender add-ons), ddon-extractor. What a round trip needs (the fields a game file has that glTF cannot hold, kept in extras or a sidecar) so an edited model writes back a valid rModel.
2. **Textures:** DDS and PNG both ways, the formats and swizzles per layout (PC, PS4), mips, and what import must re-encode.
3. **Shaders:** what the client ships (rShaderPackage, `.mfx`/effect files, the PC build's compiled bytecode: DXBC (HLSL, shader model 4/5) on PC, PSSL/GNM on PS4), whether any source or reflection data is in the files, and what can be recovered: disassembly (`fxc /dumpbin`, D3DDisassemble), decompilation to HLSL (e.g. 3DMigoto's HLSL decompiler, HLSLDecompiler, Shader Playground tools), and whether recompiled HLSL can match or replace the original bytecode (bit-exact or functionally). The PS4 side only as evidence. A probe on one shader package: extract its bytecode, disassemble or decompile one shader, report what comes out.
4. **A package cut** for the explorer (export glTF, import glTF, texture convert, shader extract/decompile/recompile, a Blender workflow), after the category packages and MOD-WRITE-RESEARCH-1's write path, with the tests that prove each, and the questions for the user.

## Done

Report `specs/037-client-explorer/research/model-shader-research-1/report.md` (your handback's first line `Report: …`): the per-format mapping tables, the probe results (Blender found or not, the shader probe), the shader-recovery verdict, the package cut and the questions.
