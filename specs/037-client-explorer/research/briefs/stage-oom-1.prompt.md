# STAGE-OOM-1: a whole stage draws without running out of GPU memory

Backlog B2699. Next on MorphoServer, before OBJECTS-KINDS-2.

B2699 STAGE-OOM-1 [P0, a crash]: the window panics with 'wgpu error: Out of Memory' drawing stage 200 (White Dragon Temple: 520 places, 2,162,942 triangles) on MorphoServer's Vega 8: stage_scene::combine dedupes images per file, not across files, so a shared texture uploads once per file as full RGBA with mips, and Renderer::upload's write_texture is not in an OutOfMemory error scope. Dedupe the stage's images by texture path across files, cap a stage's texture size, catch the error so the 3D pane says Refused; Frame all should fit the playable area, not the far water ring (st0113). Moves no count. Done: stage 200 draws or refuses without a crash; screenshots.
