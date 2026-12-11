Slots: none.

# Brief: plan-MOTION-RELAYOUT-PREP: the layout rules for writing an edited motion back, and MOTION-RELAYOUT-1's brief (037 B1944)

Role: researcher, plan-MOTION-RELAYOUT-PREP, read-only. Backlog B1944. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: the user asked whether animations are fully supported. `motion export` writes a model's motions as named glTF animations a user cycles in Blender, and `motion import` takes them back byte for byte (MOTION-GLTF-1, explorer main 1b85930). But an edit that changes a track's layout comes back `not-applied`: a key added, a gap split past 15 or 255 frames, an edited constant track, an edit in a motion that shares records (`D_MOTION`, `D_SEQUENCE`, `D_KEYFRAME`), keys or a range another track shares, and (untested) key times moved in Blender. B1944's text in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md` (`rg -n '^- \[ \] B1944 '`).

## Questions

1. **The layout rules:** from MOTION-CODEC-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-codec-research-1/report.md` §4) and the explorer's `.lmt` reader and writer (`D:/ddon-client-explorer`, `crates/ddon-client/src/motion_list/`, the `motion/import.rs` module comment; source only): what a writer must lay out again for each case (key-frame infos, records, EX spans, a shared record split), and what order and alignment the game's files use (measure over the PC `.lmt` files, read-only: `D:/DDON_02030004/nativePC`, a Python probe following the codec).
2. **Sharing:** how often records are shared across tracks and motions in the real files (counts per kind), and whether a relayout that unshares an edited record keeps every unchanged track's bytes.
3. **The disproof table:** one row per case (one key added, a gap past 15, past 255, a constant track edited, a D_MOTION motion edited, key times moved), each with its expected outcome after the package (applied, with the bytes that change), on a named canary motion (Leo, n0005, first: the user wants Leo correct).
4. **The draft:** `brief-draft-motion-relayout-1.md` in the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/stage-readers-1.md`: where it works (a new explorer worktree), the rule, the table as tests, the Blender headless round trip (EEVEE, `C:/Tools/blender-5.3`) of an edited Leo motion, files, and the Done.

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; build nothing; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-relayout-prep/`.

## Done

`report.md` with the four answers and the draft, and your handback (first line `Report: …`).
