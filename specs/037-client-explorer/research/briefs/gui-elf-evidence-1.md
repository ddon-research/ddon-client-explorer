Slots: none.

# Brief: plan-GUI-ELF-EVIDENCE-1: the ELF's GUI draw rules and the browser font's reader (037 B89, B86)

Role: researcher (IDA variant), plan-GUI-ELF-EVIDENCE-1, read-only. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: read-only, on a private copy of the 9.5 database under `target/ida/` (`bash tools/ida/private_copy.sh <name>`), opened without saving. Facts come from the ELF's code and DWARF; IDA corroborates.

## Why

GUI-EXPORT-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-export-research-1/report.md` §2, §5) drew the title screen and the EXP gauge from their `.gui` files, but needed guesses the ELF decides before GUI-RENDER-1 (B89) is built:
- the draw order: siblings by `Priority`, which the trial needed opposite for instances (higher behind) and objects (higher in front); `cGUIObject::setPriority` is a stub in the reconstruction;
- the mask types: `Mask` 1 taken as "clip children to my rectangle", types 2-6 unread;
- the BlendState to blend mapping (1 BlendAlpha, 5 AddAlpha, and 0, 3, 10, 15, 18);
- instance `Alignment` (nGUI::ALIGNMENT LT..RB) and `ResolutionAdjust`;
- and, for FONT-READ-1 (B86): `rBrowserFont`'s 2 MiB `mpFontData` block decodes to nothing tried (not 1/4-bpp cells, not an image, not TTF/OTF): who reads it, and its layout.

## Do

For each, give the function, its address range, the rule as the code computes it, and the instruction lines it rests on; then say whether the trial's guess holds.

1. **Draw order:** the sort or list insertion that orders a GUI's instances and objects (start from `cGUIObject::setPriority`, `cGUIInstance`'s draw, `rGUI`'s draw lists, `sGUI` or `cGUI` draw), its key and direction, and whether instances and objects differ.
2. **Masks:** what each `MASK_TYPE` (DWARF enum) does: the stencil or scissor state set per type.
3. **Blend:** the BlendState value to the blend state set when drawing an object.
4. **Anchoring:** `Alignment` and `ResolutionAdjust`: how an instance's position is computed from the screen size and the file's `viewSize`.
5. **rBrowserFont:** the readers of `mpFontData` (or `rBrowserFont`'s getters), what they index and how, enough to describe the block's layout (glyph cells, a code table, a bitmap format).

## Where things stand

- The bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`) has the DWARF layouts and enums (nGUI, rGUI, cGUIObj*, cGUIInst*); proven bodies are facts, stubs are not.
- The trial's scripts: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/gui-export-research-1/` (`render.py`'s flags name each guess; `bft_probe.py` the font tries).

## Never

- Never change git state, the code or the IDA database: no rename, retype, comment, patch or save.
- No model call.
- Write only under `specs/037-client-explorer/research/gui-elf-evidence-1/` and `research/scripts/gui-elf-evidence-1/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/gui-elf-evidence-1/report.md`. The report holds the five rules with their evidence, the verdict on each trial guess, the corrected rules as a spec for GUI-RENDER-1, the `.bft` layout (or what stays unknown), and what stays unproven.
