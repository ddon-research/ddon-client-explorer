Slots: none.

# Brief: plan-PREP14-037-READY: briefs for round 036-8c's ready 037 items, and the makeup question (037 B2052)

Role: planner, plan-PREP14-037-READY, read-only. Backlog B2052 (037). Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: round 036-8c (`C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/backlog-revalidate-036-8/report-c.md`, "Ready items, ranked") ranked 037's ready items for the focus (Leo complete, then the stage 200 export, motions and enemies). Explorer main is now 408745f (`D:/ddon-client-explorer`, pushed; unread ratchet 34): since your round it merged CONFORMANCE-SPEED-1 (188c7e5) and FONT-EXPORT-2 (408745f). RESOLVE-1 (B107, core-1 lane, `model*`, `deps.rs`, `ddon-client-fs/src/resolve.rs`) and EVENT-LIST-1 (B2009, nav-read-1) are still running.

## The five, in this order

1. **B55 SHADER-PICK-1** (M): its brief `research/briefs/shader-pick-1.md` predates MATERIAL-BLEND-1 (fa7a8fb). Refresh it onto 408745f: what MATERIAL-BLEND-1 and EDIT-COLOR-APPLY-1 (e7cfacc, the FAlbedoMap census over 3,104 programs) already settled, what is left, and the overlap with RESOLVE-1.
2. **B2031 EDIT-COLOR-APPLY-2** (research, then a brief): which `mk` model `mMakeup` picks and its makeup and scar textures, which program draws material id 10 (with B55's answer), and the eyebrow texture `pl000000_eyebrow_NN_BM` at its UV offset. Sources: EDIT-COLOR-APPLY-1's handoff items 1-7 (B2031's text in 037's tasks.md), `research/prep12-037-makeup-blend/`, `crates/ddon-cli/src/model/edit_colors.rs` and `crates/ddon-client/src/character_edit/colors.rs` on main. Draft the brief for after RESOLVE-1.
3. **B47 COLLISION-GLTF-1's export half** (M): a brief for the collision export B81 needs.
4. **B100 SCENERY-READ-1** (M): its brief dates from 1b85930; refresh it onto 408745f (stage 200's sky and `ddstar.stc`).
5. **B1944 MOTION-RELAYOUT-1** (M): refresh its brief past 4d4f828 (CAMERA-LIST-1 moved the motion reader into shared code).

## Each brief

In the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/font-export-2.md`:
- `Slots: none.` first;
- `Role: implementer, plan-<ID>. Backlog B<n> (037).` with a size and a time box (S 1.5 h, M 3 h), and `IDA: none.` on its own line;
- Usage, with the evidence measured on main 408745f;
- a measure-first step;
- rstest tables through public entries;
- Files, with the overlap with RESOLVE-1 and EVENT-LIST-1;
- Done, with the counts.

Check each package id is free (`rg -n '^### plan-<ID>\b'` in both specs' tasks.md).

## Never

Never change git state or a `tasks.md`; build nothing; run no conformance. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep14-037-ready/`: the drafts `brief-draft-<id>.md` and `report.md`.

## Done

- The drafts.
- `report.md`: per item, what you measured on main, what the draft assumes, its overlap with the running packages, and a suggested order.
- B2031's answers, each with its source.
- Your handback, first line `Report: …`.
