
1. I wrote SCHEDULER-VALUES-1's brief at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/events-prep-1/brief-scheduler-values-1.md`. It fits one 3.5-hour package with no -1/-2 split: the read accessor is already on explorer main ddaa08e, and placing the typed values back at their own offsets rebuilds 2,476 of 2,476 `.sdl` byte for byte.
2. **Bug on main:** the scheduler reader treats a TYPE_BOOL value as a 4-byte word, but in the files it is 1 byte. Of the 2,299 bool tracks with 2 or more keys, 2,182 read wrong values, in 161 files (158 of them event timelines).
3. The other gaps on main: the document still holds `data` as base64; nothing writes a file from typed values; a track name at meta offset 0 (`Root`) reads as none; and the explorer has no unit class names (`dti_table.rs` holds 292 resource classes and no `u*`/`s*` class).
4. **Quest to event:** no client file says which quest plays which event. The link is a server-sent command, `resultEventExec(stageNo, eventNo, …)`. B94's qmi, fmi and pqt readers do not help; the client-side lookup needs only rEventParam, rScenario and rAIFSM, and the explorer reads all three on main.
5. I tested the route on three quests (q00000002, q00000006, q00000023), using the community server's quest scripts as data. All 12 events they name resolve: each has a record in `event_list.evp` and an archive.

# EVENTS-PREP-1 (037 B1981 brief, B1985 research)

Read-only. Nothing built. I changed no git state, no `tasks.md` and no committed brief, and wrote nothing under `D:/ddon-data-s2/client` or `D:/DDON_02030004`. Explorer source was read through `git -C D:/ddon-client-explorer show main:<path>` at main ddaa08e.

## §1 SCHEDULER-VALUES-1: what main has, the measurements, and what the draft changed from B1981

### What main ddaa08e has
- `crates/ddon-client/src/scheduler.rs` (179 lines): `Schedule { crc, frame_max, floor_frame, reserved, base_track, meta_data: RelOffset, tracks: Vec<Track>, data: Rest }`.
- `scheduler/tracks.rs` (459 lines): `TrackType`; `Value` with Int, Int64, Vector([f32;4]), Float, Float64, Bool, Ref, Resource(Option<ResourcePath>), String(Option<Text>), Event, Matrix([f32;16]); `Key { frame: Option<u32> (24 bits), mode: Option<u8> }`; `Unit { track, dti_id, properties }`; `track_values()`, `units()`, and `warnings()` (Outside, Unended, UnknownClass).
- `pc32/scheduler.rs` (302 lines): the PS4 crossing.

So every value kind B1981 lists, the 24/8 frame word, and the resource as DTI id plus path (offset 0 is none) already exist on the read side.

### What main lacks
1. **The document.** `crates/ddon-cli/schemas/rScheduler.schema.json` holds `data` as base64 (`Rest`) and raw offsets per track. Nothing writes a file from typed values.
2. **The bool width.** A bool value is 1 byte, not a word.
   - Command: `python -X utf8 -I sdl_widths.py`. It measures the room from a track's `key_value` to the next region, per key, for tracks with at least 2 keys.
   - BOOL: 453 tracks at exactly 1.00 byte per key, and every other bool track between 1.01 and 1.1x, none at 4.
   - The other widths: FLOAT 4 (1,980 tracks), INT 4 (1,041), VECTOR 16 (1,760), RESOURCE 4 (312), REF 4 (87), EVENT 4 (78), MATRIX 64 (7).
   - Alignment: key_value is always 16-aligned (250,517 of 250,517); key_frame is 4-aligned.
   - `sdl_cover.py`: 2,299 bool tracks have 2 or more keys, and 2,182 of them read wrong as words. That touches 161 files: 158 event, 3 other.
   - Why the tests miss it: `tests/scheduler_tracks.rs` has only one-key bool rows. DWARF gives `key_value` as `u8*`, and `uScheduler::updateTrack` is a stub, so this rests on the files alone.
3. **The Root name.** All 2,476 files name exactly one track at meta offset 0 (`Root`), and `meta_string(0)` returns None. A resource at offset 0 is the null resource, so the two cases need different rules.
4. **Unit names.** The explorer has no unit class name list and no cited source for one. `rg` over ddon-data-s2's docs finds `uOfsMotionCamera` and `uBlinkPointLight` only in `rScheduler.md`'s prose and examples.

### Measurements (outputs in `scripts/`)
- **Scope:** `fd -u -e sdl . D:/DDON_02030004/nativePC` gives 2,476 files, 538 of them under `rom/event`.
  - The 538 split into 184 `_day`, 184 `_night`, 121 `_light1-4` and 49 main timelines (rg over `event_sdl_list.txt`).
  - The canary exists at `rom/event/st0120/st0120ev045/event/st0120/ev045/st0120ev045.sdl`. It has 193 tracks; mOffsetPos is VECTOR with 15 keys (×2), mFrame FLOAT 15 keys (×3), mCut INT 15, MessageIndex INT 18, and mpCameraList, MessageResource and mpMotionList are RESOURCE.
- **Overlay rebuild** (`sdl_cover.py`): start from zeros; write the key words, the values (bool 1 byte) and the meta entries at their own offsets. That rebuilds 2,476 of 2,476 files byte for byte (538 of 538 event). There are 0 uncovered non-zero bytes, and every file ends at the meta block's last NUL.
- **Canonical relayout** (`sdl_layout.py`) does not cover every file. The rule tried: key data in table order with key_frame at a 4-byte boundary and key_value at 16; the meta block at 4; names first, then values; shared first occurrences, whole or as a suffix. It reproduces 2,102 of 2,476 (429 of 538 event).
  - Names first-reference only, without suffix sharing, gave 2,049.
  - Interning is inconsistent: `st0100ev055.sdl` writes `mAdjWeight` at both 0x8b and 0x96.
  - So the document must keep the offsets.
- **Sources cited in the brief:**
  - `D:/ddon-data-s2/recompilation/src/XFramework/rScheduler.{h,cpp}`: `load` only relocates and checks magic and version, not the `crc` (the class page agrees: "not checked by `load`").
  - DWARF layouts `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/shared/rScheduler.h` and `uScheduler.h`.

### What the draft changed from B1981's text
- "int/bool/ref/event i32": bool is now 1 byte, and fixing it is part of the package.
- "back byte-identical": now a concrete design. The writer places typed values at the offsets the document keeps (measured 2,476/2,476). Edits with no place are appended at the meta block's end. Disagreeing entries on a shared byte are refused.
- "units named by DTI": names only from a source the explorer can cite. Otherwise keep the id, and the handoff files a follow-up for the name list.
- Added: the Root-name rule; and the canary edit check (one `mOffsetPos` key edited changes those 16 bytes only).
- Files:
  - added the regenerated schema, `tests/scheduler_document.rs`, and a new `conformance/scheduler.rs` family;
  - the conformance checks stay out of `stage.rs`, which NAV-READ-1 edits;
  - noted overlaps: ITEMLIST-1's `families!` and ratchet lines (a one-line merge); DTI-MOVIE-1 B2001 on `dti_table.rs` (wait for it or leave the table alone); GUI-READ-1 and FONT-READ-1 do not overlap.
- Canary path corrected to `rom/event/st0120/st0120ev045/event/st0120/ev045/st0120ev045.sdl`.
- Estimate: 3.5 h instead of the report's 5 h, since the accessor exists. No -1/-2 split.
- Done counts unchanged (2,476 and 538, re-measured), plus a bool line: 2,299 tracks, 0 misread.
- `sdl_probe.py` is flagged as reading bool as a word.

## §2 The quest-to-event index (B1985)

**Answer: no client file names which quest plays which event.** The quest's server-sent process states hold that link.

### Evidence
1. **The event register.** `rEventParam` (`base/event/event_list.evp`) holds 235 `cEventParam` records.
   - `rEventParam::loadData` reads mType, mStage, mEvNo, mFlag, mFname, mQuestId, and so on (class page `event-and-camera/rEventParam.md`).
   - The `st\d{4}ev\d{3}` names in its `mFname` strings: 235 distinct (`scripts/evp_names.txt`).
   - `sEventManager::getEventStage` and `reserveEventExec` (`DD_ONLINE/prog/sEventManager.cpp` ~214-300) map an id to `mStage` and `mEvNo`. The event is named `st%04dev%03d`.
   - mQuestId is 0 in all 235 according to the docs (`explanation/features/events.md` line 100); I did not re-measure this.
   - The explorer reads `evp` on main.
2. **The quest's commands.** These functions are in `DD_ONLINE/prog/cQuestTask.cpp`:
   - `cQuestTask::cQuestProcess::resultEventExec(stageNo, eventNo, jumpStageNo, jumpStartPosNo)` (line 4039) → `sEventManager::getEventID(stageNo, eventNo)` → `requestEvent`;
   - `resultEventExecCont` (4449), `resultExeEventAfterStageJump` (4581) and `…Continue` (4587);
   - they run from the result command list (`copyResultCommandList`, 1991), filled from `CDataQuestProcessState` (`setTaskParam`, 383-407), which comes from server packets.
3. **The quest files.** I searched the DWARF headers in merge974 (`shared/rQuestMarkerInfo.h`, `rFieldAreaMarkerInfo/…h`, `rPawnQuestTalk/…h`, `rQuestList/…h`, `shared/rQuestSequenceList.h`) for a member named `*Ev*`, `*Event*` or `*Demo*`: 0 matches.
   - `.qst` strings include `mCamEvNo`, which is `cSetInfoOm`'s object link parameter (`cSetInfoOm.cpp:1498`, `cSetInfoOm.h` offset 0x18 and 0x70), not a quest's event.
4. **The FSMs.**
   - The quest archives' 249 `.fsm` contain no `CallFsmEvent` process, and the event folders' `.fsm` none either (`rg -a`: 0 files).
   - 31 stage FSMs `stage/stNNNN/stNNNN/scr/stNNNN/fsm/exe_stNNNNevMMM.fsm` hold `cFSMOrder`/`CallFsmEvent`. Their parameter is `cFSMOrderParamCallEvent { mStageNo 0x8, mEventNo 0xc, mNpcArray 0x10 }` (`cFSMOrderParam.h:334`, members 401-403).
   - These are started by the stage's trigger areas (`_fsm.sce`, rScenario `cScenarioArg_BootFSM`). That is a stage-driven client route, not a quest route.

### Test on three quests
The quests' commands come from the community server's scripts (Arrowgene.DragonsDogmaOnline.Upstream, local clone at e2411fe8, `D:/GitHub/Sehkah/...`). These are external data and only a lead. Stage ids were mapped through its `Stage.cs` (from a captured stage-list response).

Command: `python -X utf8 -I scripts/quest_events.py`, output in `quest_events.txt`.

| Quest | Events |
|---|---|
| q00000002 | st0200ev000 (jump), st0201ev000 (jump), st0201ev003 |
| q00000006 | st0100ev020, st0401ev000 (jump), st0401ev010, st0401ev005, st0100ev025 |
| q00000023 | st0622ev000, st0418ev030, st0418ev000, st0622ev005 |

- All 12 have a record in `event_list.evp` and an archive `rom/event/stNNNN/stNNNNevMMM.arc`.
- st0622ev000/005 and st0418ev030 also have stage `exe_` FSMs, so FSM events are quest-requested too.
- Across all 831 scripts: 56 quests have PlayEvent; 166 blocks, 165 of them listed and with an archive. The one miss is q50400004 → st3300ev015. They name 165 distinct events, 164 of them among the evp's 235.

### Readers and the command
- **Readers:** rEventParam, rScenario and rAIFSM (XFS), all read on main. B1985's premise that it needs B94's readers is wrong.
- **`quest events <id>`:** from the client alone it would print nothing. A useful form takes the quest's commands from an input (a server quest script or captured process states) and prints one line per command. For example, for q00000006:
  - `resultEventExec stage 401 event 10 → st0401ev010, type <CUTIN|MOVIE|FSM from evp>, rom/event/st0401/st0401ev010.arc, jump —`.
- **Client-only commands that need no new reader:**
  - `event list` (evp: id, stNNNNevMMM, type, mFname, archive present);
  - `stage events <no>` (`_fsm.sce` area → exe FSM → CallFsmEvent's stage and event).
- **Decision for you:** whether the explorer may take the Arrowgene JSON format as an input, or this waits for the packet spec's captured process states.

## Not verified
- mQuestId = 0 in all 235 (the docs' measurement, not re-run).
- The CallFsmEvent parameter values in the 31 exe FSMs: only the process name string was found; their mStageNo and mEventNo were not decoded.
- What `mCamEvNo` means, and `cQuestEventManager`'s role (not read).
- Whether the community server's scripts are correct.
- The bool width rests on the file layout only (no DWARF or code statement), and the PS4 side of bool was not checked.
- Unit names in the docs: only two names were searched for.
- The 1 meta-interning rule behind the 374 relayout misses is unknown; the brief does not depend on it.

## Files
All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/events-prep-1/`:
- `brief-scheduler-values-1.md`
- `scripts/sdl_widths.py` and `.txt`
- `scripts/sdl_cover.py` and `.txt`
- `scripts/sdl_layout.py` and `.txt`
- `scripts/sdl_regions.py`, `scripts/sdl_meta_probe.py` (probes)
- `scripts/quest_events.py` and `.txt`
- `scripts/evp_names.txt`, `scripts/event_sdl_list.txt`

The coordinator commits.
