Slots: none.

# Brief: plan-EQUIP-DISPLAY-EVIDENCE-1: the ELF's rules for which parts show and which colours apply (037 B62, B70)

Role: researcher (IDA variant), plan-EQUIP-DISPLAY-EVIDENCE-1, read-only. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: read-only, on a private copy of the 9.5 database under `target/ida/` (AGENTS.md, Oracles), opened without saving. Facts come from the ELF's code and DWARF; IDA and its decompiler corroborate. The PS4 02020005 ELF is the code; the PC client files are the data.

Usage: the user's NPC export (B62) must show what the game shows. Two research samples drew Leo by rules read from IDA 9.3's static decompiled text (`DDOORBIS.elf.c`) and from file values, which the evidence rules count as leads only:
- NPC-SAMPLE-2, `specs/037-client-explorer/research/npc-sample-2/report.md`, section "Rules for NPC-EXPORT-1's resolver";
- SHADER-APPLY-RESEARCH-1, `specs/037-client-explorer/research/shader-apply-research-1/report.md` §3 and §7.

Before they enter the explorer (rulings D4 in 037 B62 and B70), the ELF decides them.

## Do

For each rule, give: the function, its address range, the rule as the code reads it, and the instruction lines it rests on. Then say whether the samples' reading holds, holds with a correction, or fails.

1. **The montage's part selection** (`rDDOModelMontage::applyParts`/`applyCoreParts`, about 0x65e150 and 0x65e200; `uArmor::setParts`, `uArmor::createArmorModel`). The rules to check:
   - Is `kind` read as one byte per `PARTS.type`, against DWARF's `u32 kind[8]`?
   - Does 255 mean hide, and is a part drawn iff `(group >> k) & 1`?
   - Is `ModelParts` the montage id through `mindex[n % montage_max]`, falling back to `mindex[0]`?
2. **The hide word** (`rDDOModelMontage::getHideInfo`, a recorded body; its callers in `uArmor` and `cpEquip`). The rules to check:
   - Is it indexed by the raw `ModelParts`?
   - The masks by modelType: 0x3340, 0xf8000, 0x4600, 0x8340, 0x38000, 0x1880, 0x3877f.
   - Is bit i of the hide word pl_parts list i?
   - The slot-to-epi-list table at 0x1BF3070, which the sample reads as {4,5,0,1,3,2,6}.
3. **The body's default display:**
   - where `uModel::mPartsDisp` starts;
   - which code sets the scar parts 13 and 14 (`PARTS_ARISEN_SCAR`, `PARTS_PAWN_SCAR`);
   - whether an NPC (montage type 9, `np` models) takes the player's path (`cpEquip::applyPrimeFieldParts`) at all;
   - what mBeard 0 means.
4. **The colour sets:**
   - the code that copies a montage COLOR_INFO set into a material's constants (fColorMaskColor1..3, fSpecularColor, fReflectiveColor);
   - whether ColorNo is 0- or 1-based;
   - how a set's `index` maps to the material.
5. **The alpha test:** whether the material's `alphatest_func` 4 is GREATER, and where `alphatest_ref` reaches the shader's CBROPTest.

## Where things stand

- **The bundle:** `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (search with `rg PAT output_2026-12-01_024_merge900`). Its proven and recorded bodies are facts; stubs are not.
- **The data:** the client docs `D:/ddon-data-s2/docs/explanation/resources/equipment-parts.md` and its class pages, and the samples' scripts (`specs/037-client-explorer/research/scripts/npc-sample-2/read_parts.py`, `.../npc-export-prep-1/montage_probe.py`, `.../shader-apply-research-1/montage_colors.py`).

## Never

- Never change git state, the code or the IDA database: no rename, retype, comment, patch or save.
- No model call.
- Write only under `specs/037-client-explorer/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/equip-display-evidence-1/report.md`. The report holds:
- one table per rule: function, range, rule, lines, and the verdict on the samples' reading;
- the corrected rules section for the resolver;
- what stays unproven.
