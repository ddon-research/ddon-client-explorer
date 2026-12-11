# VIEWPORT-CONTROLS-1: the 3D viewport's pan, fly and framing controls

Sent to the MorphoServer session by message on 2026-12-07 (the user's GUI requests). Backlog B2666.

B2666 VIEWPORT-CONTROLS-1 (the user, 2026-12-07: move the 3D viewport via WASD, shift/control, right-drag, whatever is common, within a limit box): pan by right, middle or Shift+left drag, WASD/QE fly with Shift faster and Ctrl slower, wheel zoom toward the cursor, F or double-click frames, the target kept inside the model's bounds grown by a margin; tooltip and window.md row. Files: crates/ddon-gui view3d and the camera. Moves no count. Done: tests drive the camera with input frames; merged.

