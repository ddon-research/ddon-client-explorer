Slots: none.

# Brief: plan-CAMERA-LIST-PREP: CAMERA-LIST-1's open facts settled and its brief drafted (037 B1982)

Role: researcher, plan-CAMERA-LIST-PREP, read-only. Backlog B1982. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: the user asked for events and cutscenes. EVENT-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/event-research-1/report.md`) cut CAMERA-LIST-1 (B1982): rCameraList's CAMERA_INFO curves through the motion codec, exported as a glTF camera animation and imported byte for byte. Its report left open: whether the explorer's lmt codec decodes `.lcm`'s `nMotion::MOTION_PARAM` unchanged; the timeline and camera frame rate; and B96 PC32-TABLES-1's draft, which reads rCameraList as a table image with the rest as bytes.

## Questions

1. **The codec:** read the explorer's motion codec (`D:/ddon-client-explorer`, main 1b85930, `crates/ddon-client/src/motion_list/codec.rs` and its neighbours, source only) and decode the canary `st0120ev045`'s `list/camera/camera.lcm` (the PC tree `D:/DDON_02030004/nativePC/rom/event/st0120/`, read-only) with a Python probe that follows that codec: do the 37 `.lcm` files' MOTION_PARAM and CURVE_PARAM blocks decode with it unchanged (each key's frame and value in range, the curve types the codec knows)? Use DWARF (`C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/shared/rCameraList.h` and the motion headers) for the layout.
2. **The frame rate:** what DWARF or the load code says of the frame unit for `.sdl` and `.lcm` (uOfsMotionCamera's `mFrame`/`mSpeed`, rCameraList's `frame_num`), against the motion export's `FRAMES_PER_SECOND` (`ddon_client::pose`).
3. **B96's overlap:** whether CAMERA-LIST-1 should fold into B96 PC32-TABLES-1 or follow it (B96's draft in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/`: `rg -l PC32-TABLES-1`).
4. **The draft:** `brief-draft-camera-list-1.md` in the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/stage-readers-1.md`: the reader, the glTF camera export (with the Blender headless EEVEE check of the sample), the import, the canary, files, tests, and the Done.

## Never

Never change git state in either repository, a `tasks.md` or a committed brief; build nothing; never write under `D:/ddon-data-s2/client/` or `D:/DDON_02030004`. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/camera-list-prep/`.

## Done

`report.md` with the four answers and the draft, and your handback (first line `Report: …`).
