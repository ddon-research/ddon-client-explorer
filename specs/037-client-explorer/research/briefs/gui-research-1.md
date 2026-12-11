Slots: none.

# Brief: plan-GUI-RESEARCH-1: the explorer's GUI and rendering, researched ahead (037 B31)

Role: researcher, plan-GUI-RESEARCH-1, read-only. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-01: use the weekly quota; prepare upcoming specs and topics ahead with read-only agents.

## Never, first

Read-only research: never change git state, a `tasks.md` or any code; build nothing; no model call; never read Codex's auth, the LLM key or its configuration; never write `D:/ddon-data-s2/client/`. Web research is allowed for public sources (name each URL you rely on); never send the user's name, paths or project details to an outside service.

## Why

The user, 2026-11-28 and 2026-12-01: after the schema and the CLI, the explorer gets a GUI (2D maps, 3D objects, sound playback, export; events, scenes and text boxes, enemy and NPC animation states; schema beside values), and rendering once the client files are supported. Windows first; Rust; MIT; modelled on SaintCoinach/Godbert (FFXIV). Today: `D:/ddon-client-explorer` main 20e7ab2 (read-only: `git -C D:/ddon-client-explorer show main:<path>`), its design `specs/037-client-explorer/research/explorer-design-1/report.md`, ddon-extractor `D:/ddon-extractor` (Java) for prior art.

## Do

1. **The GUI toolkit:** egui/eframe, iced, Slint, Tauri (web front), and a game-engine route (Bevy): Windows quality, large tables and trees (a 300k-file archive browser), embedding a 3D viewport, licence, maintenance. A recommendation with the reasons.
2. **Rendering MT Framework assets:** what rModel, rMaterial, rTexture, rMotionList, rStage/rZone need to draw (vertex formats, the shader/material model, skinning, the texture formats the explorer decodes), in wgpu (or the chosen engine). Prior art: Noesis plugins, ddon-extractor, MHW/RE MT Framework viewers, SaintCoinach's Godbert. What can be drawn with only the formats the explorer already reads, and what each further class adds.
3. **Sound playback and 2D maps:** the crates (rodio/cpal/symphonia), the formats (MSADPCM banks, the obfuscated .sngw, B15), and map rendering from the stage/zone data.
4. **A package cut** (as explorer-design-1 §5 did): GUI-0 shell and file browser, viewers by class family, the 3D viewport, sound, maps; their order after CRATES-1; the crates they need; what the domain crate must expose first. A scope draft for the user, not a spec.

## Done

Report `specs/037-client-explorer/research/gui-research-1/report.md` (your handback's first line `Report: …`): the toolkit ruling, the rendering requirements per class, the package cut, the risks, and the open questions for the user.
