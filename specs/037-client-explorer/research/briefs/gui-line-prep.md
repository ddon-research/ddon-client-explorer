Slots: none.

# Brief: plan-GUI-LINE-PREP: the GUI and font line's later packages briefed: GUI-RESOLVE-1, GUI-RENDER-1, GUI-EXPORT-1, FONT-EXPORT-1 (037 B66)

Role: researcher, plan-GUI-LINE-PREP, read-only. Backlog B66. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: the user asked whether the explorer supports fonts and GUIs, and asked (2026-12-02) for a GUI element and a whole window reconstructed and exported, and for fonts exported to open formats and imported back. The readers are briefed and queued: FONT-READ-1 (B86, `research/briefs/font-read-1.md`) and GUI-READ-1 (B87, `research/briefs/gui-read-1.md`). The packages after them have no brief: GUI-RESOLVE-1 (B88), GUI-RENDER-1 (B89), GUI-EXPORT-1 (B66) and FONT-EXPORT-1 (B68). Their items in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md` (`rg -n '^- \[ \] B(66|68|88|89) '`) quote the evidence: GUI-EXPORT-RESEARCH-1 (`research/gui-export-research-1/report.md` §3-§4, its `gfd.py`, `gui.py`, `render.py` as the reference only) and GUI-ELF-EVIDENCE-1 (`research/gui-elf-evidence-1/report.md`: the draw order, mask types, BlendState mapping, Alignment, ResolutionAdjust, and rBrowserFont's block reader).

## Do

1. For each of the four, check its item's premise against the explorer at main 1b85930 (`D:/ddon-client-explorer`, source only) and the two briefed readers: what each reader will hand it, what it must add, and whether anything already exists (B62's resolver for GUI-RESOLVE-1, TEXTURE-IMPORT-1 B45's encoders for FONT-EXPORT-1's pages).
2. Name each one's canary from the research (gauge_exp and its `ui/gui_cmn` references; a whole window; a bitmap font and an rBrowserFont), with paths under `D:/DDON_02030004/nativePC` (read-only).
3. Write one draft per package, `brief-draft-<package>.md`, in the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/font-read-1.md`: where it works (an explorer worktree), its order after the others, the rule, the tests as rstest tables per equivalence class, the picture check (a rendered PNG compared with the research's reference render; an exported font read back by a BMFont consumer), files, the Done, and a time box (at most 3.5 hours; split a larger one).

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; build nothing; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-line-prep/`.

## Done

`report.md` with each package's premise check, canary and order, the four drafts, and your handback (first line `Report: …`).
