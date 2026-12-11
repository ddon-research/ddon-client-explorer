Slots: none.

# Brief: plan-PREP13-037-READY: briefs for the five ready 037 items without one (037 B2029; B1931, B2007, B2009, B121, B1999)

Role: planner, plan-PREP13-037-READY, read-only. Backlog B2029. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: revalidation round 036-7c (`C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/backlog-revalidate-036-7/report-c.md`, "Ready items, ranked") found these 037 items ready with no brief. Explorer main is 827796e (`D:/ddon-client-explorer`, pushed; the unread ratchet 60). Read each item's text in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md` (`rg -n '^- \[ \] B1931 ' …`), the reports it cites, and the explorer's code on main (`git -C D:/ddon-client-explorer show main:<path>`, `git -C D:/ddon-client-explorer grep -n <pat> main`).

## The five, in this order

1. **B1931 EDIT-COLOR-APPLY-1** (M, Leo first): `model export` applies a character's edit colours by the game's rule (`research/edit-color-evidence-1/report.md` §5). Slice c: EDIT-DATA-1 (0b5c500) gives the edit data; `CharacterEditColorDef` is a generated rTbl2 class (`crates/ddon-client/src/tbl2/classes.rs`); `material.rs` has `#[field(skip)] pub id` (about line 341); `model/materials.rs` applies none of it. Canary Leo n0005. Check what EDIT-DATA-1's accessors expose (row indices, the palettes in `character_edit_common.arc`) before writing the steps.
2. **B2007 VERIFY-DTI-EXT-1** (S): `verify`'s read loop (`verify.rs` about line 203) uses `by_extension` alone, while the count (about line 159) resolves a spelled extension through `type_id_of`/`class_of`; 84 `.5362A636` and 1 `.2EA55F30` files.
3. **B2009 EVENT-LIST-1** (S): `event list` over `event_list.evp` (SCHEDULER-VALUES-1 merged ca93b8d; `research/event-research-1/report.md`, `research/events-prep-1/report.md`).
4. **B121 CLASS-ALPBLD-1** (S): name dti 0x17ebebb4 in `material/named.rs` from PREP11's cited `MyDTI::newInstance` link (`research/prep11-037-shader-pick/`), and update `conformance/material.rs`'s row.
5. **B1999 FONT-EXPORT-2** (M): `.bft` (rBrowserFont) export and import, after FONT-EXPORT-1 (47d8151, rGUIFont only) and FONT-READ-1 (23c47cb, reads `.bft`).

## Each brief

In the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/material-blend-1.md`: `Slots: none.` first; the title with its id; `Role: implementer, plan-<ID>. Backlog B<n> (037).` with a size and time box (S 1.5 h, M 3 h); `IDA: none.` on its own line; Usage with the evidence (files, lines, counts measured on main 827796e); Where you work ("an explorer lane the coordinator names; a new branch from main"); Do with a measure-first step; tests as rstest tables per input class and boundary through public entries; Files (and overlap with the running TEXTURE-RESOLVE-1, `crates/ddon-cli/src/model.rs`, `model/{textures,sidecar}.rs`, the archive index; MATERIAL-BLEND-1, `model/materials.rs`, `shader*`; LAYOUT-GROUP-1; TABLES-REST-1 `xtask/src/tbl2/**`); Done with the counts. Check each package id is free (`rg -n '^### plan-<ID>\b'` in both specs' tasks.md, and no `research/briefs/<id>.md`).

## Never

Never change git state or a `tasks.md`; build nothing; run no conformance. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep13-037-ready/`: the five drafts `brief-draft-<id>.md` and `report.md`.

## Done

The five drafts, and `report.md`: per item, what you measured on main, what the draft assumes, its overlap with the running packages, and a suggested order; your handback (first line `Report: …`).
