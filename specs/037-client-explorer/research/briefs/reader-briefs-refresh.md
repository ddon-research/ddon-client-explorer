Slots: none.

# Brief: plan-READER-BRIEFS-REFRESH: the drafted reader briefs checked against explorer main and made ready to start (037 B21)

Role: researcher, plan-READER-BRIEFS-REFRESH, read-only, in two halves (a and b) run by two researchers side by side. Backlog B21. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: the user (2026-12-02) gave 037 two of the four implementer places to read the 93 unread resource classes (197 of 290 read; `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep4-readers/census.md`). The reader packages after the queued ones (VERIFY-UNREAD-1, EDIT-DATA-1, FONT-READ-1, GUI-READ-1, NAV-READ-1) exist only as drafts written against explorer main f121e24 (`research/prep4-readers/brief-draft-*.md`, `research/prep4-npc-export/brief-draft-itemlist-1.md`, `research/prep5-enemy-motion/brief-draft-enemy-montage-1.md`). Main is now 1b85930: CRATES-1 renamed `ddon_schema` to `ddon-client`, the registry is `catalog.rs`'s `resources!` table, PARTS-DISPLAY-1 read `.psi`/`.epi`, and `.lcm` moved from PC32-TABLES-1 to CAMERA-LIST-1 (B1982), `.dme` to ENEMY-MONTAGE-1 (B74).

## Your half

- **Half a:** FRAMED-1 (B94, 21 classes), LAYOUT-GROUP-1 (B95), PC32-TABLES-1 (B96, now without `.lcm`, `.psi`, `.epi`, `.dme`), DECLARED-1 (B97), TABLES-REST-1 (B98, after FRAMED-1; rLinkageEnemy stays unread until its load is located), GAME-DATA-1 (B102).
- **Half b:** STAGE-STREAM-1 (B99), SCENERY-READ-1 (B100), FX-SOUND-1 (B101), SCENERY-IMAGE-1 (B103), ITEMLIST-1 (B106, after EDIT-DATA-1), ENEMY-MONTAGE-1 (B74).

## Do

For each draft in your half:
1. Check every path, module, trait, macro and registry line it names against main 1b85930 (`D:/ddon-client-explorer`, source only; `git -C D:/ddon-client-explorer show main:<path>`), and its class list against the census (each class's files and bytes, still unread on main).
2. Check its canary files exist under `D:/DDON_02030004/nativePC` (read-only) and its layout sources (`D:/ddon-data-s2/recompilation/src` `load`/`save`, the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/shared/`) still say what it quotes.
3. Note what overlaps another reader package's files (registry lines are append-only and fine) and the order it must keep.
4. Write the refreshed brief, `brief-<package>.md`, in the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/stage-readers-1.md` (where it works: a new explorer worktree from main, `CARGO_TARGET_DIR` on C; how a class is added; Do with a measure-first step; tests as rstest tables per equivalence class; Done with each class's files byte for byte and the unread ratchet lowered; time box at most 3.5 hours, split a larger one into -1 and -2 sections).

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; build nothing; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/<a|b>/`.

## Done

The refreshed briefs, `report-<a|b>.md` with per package what changed from the draft (stale paths, class list, order, split), and your handback (first line `Report: …`).
