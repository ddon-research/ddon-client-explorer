Slots: none.

# Brief: plan-GUI-SHOWCASE-1: screenshots of the explorer's window, one per tab, on real client files (037 B2271)

Role: researcher, plan-GUI-SHOWCASE-1. Time box: 45 minutes. At 40 minutes, write what you have and end.

Output under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-showcase-1/`: the PNG screenshots (each under 250 KB; downscale or crop if needed), `shots.md` (one line per PNG: the tab, the file shown, what it shows), and your scripts. Your handback's first line is `Report: specs/037-client-explorer/research/gui-showcase-1/shots.md`.

IDA: none.

## Never, first

- Never write to `D:/ddon-data-s2/client/` or `D:/DDON_02030004`: open client files read-only.
- Never change git state in either repository; no commits, no pushes.
- Never read the Codex auth, the LLM key, its configuration, or `C:/Users/morph/crates-io-api-key.txt`.

## Why

The user asked to see the explorer's GUI. Explorer main (`D:/ddon-client-explorer`, at 746da6b) has a window (`crates/ddon-gui`) with these tabs: text, fields, hex, Dependencies, 2D (textures and GUI screens), 3D (models) and sound. The merged handoffs say what each shows: `specs/037-client-explorer/research/gui-0/`, `gui-0b/`, `gui-2d-1/`, `gui-3d-1/`, `gui-sound-1/` and `gui-resolve-1/handoff.md`. They also name the canary files: gauge_exp with `--loaded ui/gui_cmn.arc`, and title_00. The window tests in `crates/ddon-gui/tests/window/` use egui_kittest.

## Do

1. **Build the window** from explorer main in release, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/showcase` and `CARGO_BUILD_JOBS=8` (D: is nearly full). The handoffs say how to start it on the client (`D:/ddon-data-s2/client` or the path the handoffs give).
2. **Capture each tab on a file that shows it well:** the archive tree with a texture selected (2D), a model (3D), a `.gui` screen and its Dependencies, a sound with its waveform, the fields view of a typed resource, and hex. Take the screenshots of the window only. Either:
   - capture the running window with PowerShell (`System.Drawing`, CopyFromScreen over the window's rectangle from `GetWindowRect`), driving it with its command-line arguments where it has them; or
   - render frames through egui_kittest's wgpu renderer in a scratch test **outside the repository** (a copy, never a commit).

   Capture 6 to 8 shots.
3. Close every window and process you started. Delete the showcase target afterwards (`cargo clean` with the same `CARGO_TARGET_DIR`), and say its size.

## Done

`shots.md` and the PNGs; the handback lists each PNG's absolute path, with one line on what it shows, and anything a tab could not show.
