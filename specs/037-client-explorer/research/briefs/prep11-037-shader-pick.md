Slots: none.

# Brief: plan-PREP11-037-SHADER-PICK: how the PC client picks a model material's shader program, from DWARF (037 B55, B1958)

Role: researcher, plan-PREP11-037-SHADER-PICK, read-only. Backlog B1958 (for 037 B55). Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: Leo (n0005) must look right. SKIN-BLEND-EVIDENCE-1's report (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/skin-blend-evidence-1/`, its "Not verified" list) says the makeup layer's program is picked by the shader's shape, which the explorer (`D:/ddon-client-explorer`, main 1b85930; `crates/*/src/**/shader_package.rs`) does not read. 037 B55 asks for the PC `nDraw::SHADER` layout and the pick (`calcShaderID`).

## Questions

1. **The layout:** `nDraw::SHADER` (and what holds it in `rShaderPackage`/`rShader2`) from DWARF: members, offsets, sizes, bitfields. The PS4 ELF's DWARF (`D:/research/DDON-binaries/IDA9.3/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf`; the dump set `D:/ddon-data/binaries/PS4_02020005/elf-dumps/README.adoc`) is this season's client; say where the PC 2.3 build may differ and how the explorer's PC files show it (field widths in a sample `.sdf`/shader package under `D:/ddon-data-s2/client/`, read-only).
2. **The pick:** what `calcShaderID` (and its callers in the model draw path) computes from a material's fields to select a technique/program, as far as DWARF names and the reconstructed bodies in gate 965's bundle (`C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge965`, `rg -n calcShaderID` naming the bundle) show it; the disassembly only as a lead.
3. **The makeup case:** for Leo's face materials (the explorer's `model export` of n0005; its material JSON names the shader), which program the rule selects and whether it explains the blend SKIN-BLEND-EVIDENCE-1 saw.
4. **B121** if time remains: the unnamed class `dti 0x17ebebb4` (3,581 primitives, 775 models): its name from the DTI table in DWARF or the ELF's strings.

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`; build nothing but read-only runs of the explorer's existing release binary if one exists. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep11-037-shader-pick/` (report, scripts `python -X utf8 -I`, outputs).

## Done

`report.md`: the layout table, the pick rule with its evidence, the makeup case, B121 if reached, a draft package line for the explorer (files, size, canary), and your handback (first line `Report: …`).
