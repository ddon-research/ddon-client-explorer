Slots: none.

# Brief: plan-ENEMY-EVIDENCE-1: how an enemy's montage and model are chosen, from the ELF (037 B118)

Role: researcher (IDA variant), plan-ENEMY-EVIDENCE-1, read-only. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: the Season 2 database through the MCP server, on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/`, never the original; never rename, retype, comment, patch or save.

## Why

The user, 2026-12-02: exports resolve their own dependency trees and warn when they are incomplete; no name heuristics. ENEMY-MONTAGE-1 (B74) and ENEMY-EXPORT-1 (B75) are drafted (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep5-enemy-motion/brief-draft-enemy-montage-1.md`, `brief-draft-enemy-export-1.md`). Two rules in them are still inferred:

- which parts a montage shows;
- which model an enemy id loads. The Fighter 0x010161's folder holds its own `obj/em/em010161/model/em010161.dme` and `params/montageBit.btb`, but its model is `em010160.mod` (ENEMY-RENDER-RESEARCH-1 §1, `research/enemy-render-research-1/report.md`).

A model picked from the digits in a path is the kind of heuristic the evidence rules forbid.

## Do

**G2, the montage.** Give each answer with its addresses and the instructions or decompiled lines that show it:

1. `rDDOModelMontageEm::applyCore` (0x65f210-0x65f671): the per-part test (which byte of the montage, compared how, against which part field), `PARTS_DISP`, and `setColor`.
2. `applyMontage` (0x65f1b0): does it take `mindex[no % montage_max]`, and is there a fallback?
3. `applyMontageFirstSet` (0x65f680): its `max`.
4. `cpEmMontageCtrl::setEmMontage` (0x180860), and the callers of `cpStatusChange::applyMontageFirstSet` (0x53bc70): which montage a spawn passes, and where that number comes from (a spawn record's field, a parameter file, a constant).
5. Which `cBitTable` record `cBitCtrl::getBitData` returns for `montageBit.btb`.
6. `cpStatusChange::applyMontagePartsDisp` (0x53ba50). Confirm or refute both of these:
   - it clears all 512 part bits, then applies each montage of the 64-bit bit data with `PARTS_ON`;
   - it adds montage 70 when the eyelids flag is set.
7. **The decision.** Two rules compete for a montage group's parts: the research's "group = byte + 1" (inferred on 3 files) and the `.dmt` rule (bit `k & 31` of `group`). They differ wherever a group has more than one bit. Say which one the code runs.

**G3, the model.**

8. Find which data or code names an enemy's rModel path from its id. Places to look:
   - the uEnemy and sEnemyManager load path;
   - a format string such as `em%06x`;
   - a parameter file such as `.est`;
   - the archive list (`.ala`, through `jamcrc`).
9. Trace 0x010161 to `em010160.mod` and 0x010160 to its model. Say where the variant's model id lives.

## Never

- Never change git state, nor any code; no exports.
- Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-evidence-1/` and `research/scripts/enemy-evidence-1/`.
- The decompiled `.elf.c` dump is not evidence. Use the database through the MCP server, and cite DWARF names where they exist.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/enemy-evidence-1/report.md`. The report has three parts:

- the answers 1-9, each with its addresses;
- the montage rule and the model rule, written as rules ENEMY-MONTAGE-1 and ENEMY-EXPORT-1 can implement;
- what stays unread, each item a warning the export must print.
