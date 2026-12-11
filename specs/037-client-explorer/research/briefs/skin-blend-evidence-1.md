Slots: none.

# Brief: plan-SKIN-BLEND-EVIDENCE-1: how the skin and makeup shaders use the edit colours, so the export can bake or name them (037 B1931)

Role: researcher, plan-SKIN-BLEND-EVIDENCE-1, read-only. Backlog B1931 (037). Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none (the shader package is the PC client's data; the ELF facts are already in EDIT-COLOR-EVIDENCE-1's report).

Usage: the user wants Leo (NPC n0005) exported correctly. EDIT-COLOR-EVIDENCE-1 (report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/edit-color-evidence-1/report.md`, §2, §5, §6) found how the game applies the 7 edit colours: hair, beard, eyebrow and eyes set `$Globals.fAlbedoColor`, which the explorer's bake already applies (`albedo = a.rgb² * fAlbedoColor`, `crates/ddon-cli/src/model/colors.rs` on explorer main). Skin (material ids 3/4) sets `$Globals.fAlbedoBlendColor` (xyzw) and `CBBurnCommon.fBAlbedoBlendRate = 0.5 * (1 - (r+g+b)/3)`; makeup (id 10) sets `fAlbedoBlendColor` too, with `tAlbedoMap` ← makeup texture and `tAlbedoBlendMap` ← scar texture. How the skin's shader uses them is unread, so B1931 holds skin `NotApplied`.

## Never

Never change git state or a `tasks.md`; never write into `D:/ddon-client-explorer` or its worktrees, `D:/DDON_02030004` or `D:/ddon-data-s2`. Use the explorer's release build read-only (`C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`, explorer main 4b2c5c0; its commands: `--help`). Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/skin-blend-evidence-1/` (report, scripts, small outputs; delete regenerable game-data exports over 1 MB at the end).

## Do

1. **Which shader the skin materials run:** for Leo's body `pl000000_00` materials `OBJ_Skin__head00`, `OBJ_Skin__face00`, `OBJ_Skin__body` (ids 3 and 4), the technique and the pixel program each uses (the `.mrl`'s shader reference, MATERIAL-STATES-1's dti→technique mapping on main), and the functions it selects for albedo (`FAlbedo*`, `FUVAlbedoBlendMap*`, the burn/blend functions that read `CBBurnCommon`).
2. **The HLSL:** with the explorer's `shader hlsl` over `nativePC/rom/usershader/DDOShaderPackage.mfx` (or its decompiled output), the code that reads `fAlbedoBlendColor`, `fBAlbedoBlendRate`, `fBAlbedoBlendRate2` and `tAlbedoBlendMap` in those programs: write the albedo the pixel program computes as a formula of the textures and constants.
3. **Bakeable or not:** say whether the skin's albedo with the edit colour applied is a per-texel function of the textures and constants alone (then give the bake formula in the explorer's terms beside `colors.rs`'s), or depends on view, light or vertex data (then name what, and how a glTF could carry it: a second texture, `KHR_materials_variants`, an extra). The same for makeup id 10.
4. Leo's numbers: his skin row skin[1] = (1.09558, 1.047619, 0.986682, 1.0), so `fBAlbedoBlendRate` = 0.5·(1 − 1.04329) ≈ −0.0216; say what that does in the formula.

## Done

`report.md`: the programs and functions per material, the formula, the bakeable verdict with its formula or the reason, Leo's resulting skin tint, and your handback (first line `Report: …`).
