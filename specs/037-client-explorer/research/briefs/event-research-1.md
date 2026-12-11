Slots: none.

# Brief: plan-EVENT-RESEARCH-1: the client's events (cutscenes, scripted event data, quest events): which resources hold them, what the explorer reads of them, and the export route (037)

Role: researcher, plan-EVENT-RESEARCH-1, read-only. Backlog B1978. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: the user (2026-12-02) asked whether the explorer supports scenes, animations, fonts, GUIs and events; 037's backlog has no item for events at all. Map the area as SCENE-EXPORT-RESEARCH-1 did for stages (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scene-export-research-1/report.md`, read its shape).

## Questions

1. **The resources:** which resource classes carry events in the season 2 client (event and cutscene data, camera and actor timelines, event scripts, quest event tables, talk and message events): their DTI names and extensions, from the reconstructor's resource list (`C:/ddon-dwarf-reconstructor-rust/resources/season2-resources.txt`), the DWARF class names in gate 965's bundle (`C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge965`, `rg -l` naming the bundle), and the PC files (read-only, `D:/DDON_02030004/nativePC`, never written): counts per extension.
2. **What the explorer has:** for each class, whether `D:/ddon-client-explorer` (main 1b85930) reads it (its readers and the census of unread classes, B21/B93), and what its round trip covers.
3. **What an export would be:** for a cutscene or event, what a user can open (glTF animation with camera and actors, a timeline JSON, subtitles), which resources it must resolve (motions, models, stages, sounds), and what is out of reach.
4. **Packages:** draft package lines (reader first, then resolve, then export), each with files, size and a canary file, ranked.

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`; build nothing. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/event-research-1/`.

## Done

`report.md`: the four answers, the package lines, and your handback (first line `Report: …`).
