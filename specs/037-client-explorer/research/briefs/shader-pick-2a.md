Slots: none.

# Brief: plan-SHADER-PICK-2a: the makeup's three candidate programs compared, and the request's known inputs built (037 B2066)

Role: implementer, plan-SHADER-PICK-2a. Backlog B2066 (037). Size M. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: Leo (n0005) must look right. EDIT-COLOR-APPLY-2 (B2031) waits for the program that draws his makeup layer (`mk120000`, material 0, id 10, technique `TDDMaterialStdEstObj`). SHADER-PICK-2-PREP (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-pick-2-prep/report.md`; read it whole) settled two of the request's three unknown inputs from the code:
- a texture state's `getCRC()` is the format's decode mode, through a fixed PC map: NM (31) gives 3, MM (25) gives 5, BM (24) gives 0, or 0x80 when the usage is not a render target, which is unsettled;
- the draw-time slots come from the mesh's weight count (FSkinning8WeightBranch and its PF variant), from FLinearColor SRGB, and from the draw pass for FDeferredLightingEncodeParameter;
- `encode_targets` is a run-time value from the bound targets.

Even so, 0 of about 1.1 billion ids hit for any of Leo's 19 character materials: the gap is systemic. The candidates for the makeup stay programs 1835, 2007 and 1879 (shaders 429, 3181 and 5293, input layout 17).

## Where you work

The core lane `D:/ddon-client-explorer-wt/core-1`. Your SHADER-PICK-1 branch is merged (explorer main 7050c64 or later). The lane's target was cleaned for disk, so the first build is cold. Start with `git -C D:/ddon-client-explorer-wt/core-1 switch -c shader-pick-2a main`, and build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/core-1`. Scratch goes under your agent worktree's `target/scratch/shader-pick-2a/`. The explorer's `AGENTS.md` binds you.

## Do

1. **The candidates compared** (read-only; this decides whether EDIT-COLOR-APPLY-2 must wait). Read the three programs' pixel shaders with the explorer's own shader tools (SHADER-EXTRACT-1 and SHADER-HLSL-1's commands), and say for each:
   - what it writes to the G-buffer's albedo target, and from which textures and constants (`fAlbedoColor`, the makeup's maps, `FAlbedoMap`'s squaring);
   - how alpha is formed;
   - whether the material's blend state (BSBlendAlpha over the face, MATERIAL-BLEND-1) is the program's or the pipeline's.

   If all three compute the albedo and alpha identically for the makeup's inputs, write that as the finding with the lines that show it. EDIT-COLOR-APPLY-2 can then bake the makeup without knowing the pick, marked as not proven. If they differ, name the difference and which input would choose between them.
2. **The known inputs, built** in `shader_package/key.rs`:
   - `texture_crc(format, usage) -> u32` with the PC map, plus the PS4 map as a separate table;
   - `DrawState`: FSkinning and FSkinningPF from the primitive's weight count and layout (1, 2, 3-4 and more weights, and the bridge layout 0x2f55c03d); FDeferredLightingEncodeParameter from the draw pass (15, 17, other); `encode_targets` as an explicit argument.

   Rows (rstest, through public entries):
   - the canary values: dummy_NM gives 3, dummy_MM gives 5, mk120000_000_BM gives 0 with a render-target usage;
   - the slot crcs recomputed from names (FSkinning8WeightBranch = 0x8A480511, FSkinningPF8WeightBranch = 0x8AE8B519, FLinearColorSRGB = 0x45EF7401);
   - PREP11's 9 system hits still found through `Package::shader`.

   No table-hit canary for a material until the run-time capture settles the systemic gap: say so in the handoff.

## Files

`crates/ddon-client/src/shader_package/key.rs`, its tests and the field table rows. Read-only use of the shader commands. Running beside you:
- STAGE-RESOLVE-1 (font-read-1; `deps/stage.rs`, `stage.rs`);
- CONFORMANCE-SPEED-2 (stage-readers-1; `conformance/**` walks, `conformance/shader.rs` among them; leave that file to it);
- MOTION-RELAYOUT-1 (model-vertex-1).

## Gates

The explorer's `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`; if the full release conformance runs past 45 minutes, run the ratchet, the shader families and the loose-file test, and say so. Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- step 1's finding, with its lines;
- `texture_crc` and `DrawState` with their rows;
- `cargo xtask check` green;
- the tip, with its `merge-tree` against main;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-pick-2a/handoff.md`.
