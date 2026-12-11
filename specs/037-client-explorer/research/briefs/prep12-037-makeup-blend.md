Slots: none.

# Brief: plan-PREP12-037-MAKEUP-BLEND: how Leo's makeup layer composites over the face, from the material's blend state (037 B1969, for B55)

Role: researcher, plan-PREP12-037-MAKEUP-BLEND, read-only. Backlog B1969 (037). Time box: 40 minutes. At 35 minutes, write what you have and end.

IDA: none.

Usage: Leo (n0005) must look right. Your PREP11-037-SHADER-PICK report (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep11-037-shader-pick/report.md`, §3) found that the makeup's albedo is the same in every program that can draw `mk120000`, and that how it composites over the face is the material's `bsstate` handle (`MATERIAL_INFO`, remapped in `rMaterial::load`) with the pass's `blend:10` state, which the explorer does not read.

## Questions

1. **The handle:** where `bsstate` sits in the PC `.mrl` material record (offset, width) and how `rMaterial::load` remaps it (gate 965's `shared/rMaterial.cpp`, the DWARF of `MATERIAL_INFO`); its value in `mk120000`'s face materials and in the skin material beside it.
2. **The blend object:** which object in `DDOShaderPackage.mfx` (or the system `.mfx`) that handle names, and its fields (source and destination factors, op, alpha factors, write mask), from the PS4 DWARF of the blend-state class and the PC bytes (read-only under `D:/DDON_02030004/nativePC`, never written).
3. **The composite:** with that blend and the pass's `blend:10` state, the formula for the makeup over the skin, and what glTF can express of it (`alphaMode` BLEND with which factors; what is lost), compared with what the explorer's `model export` writes today for Leo (`target/explorer-samples/npc-n0005/`, its glTF's `alphaMode`s).
4. **A draft package line** for the explorer (files in `crates/ddon-client/src/` for the material's `bsstate` and the blend object, the export's material mapping, the canary on Leo's face materials).

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`; build nothing; the explorer's existing release binary may be run read-only. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep12-037-makeup-blend/`.

## Done

`report.md`: the four answers with their evidence, what you could not settle, and your handback (first line `Report: …`).
