Slots: none.

# Brief: plan-GUI-EXPORT-RESEARCH-1: a GUI element and a whole GUI window reconstructed and exported, and the fonts to open formats and back (037 B66, B68)

Role: researcher, plan-GUI-EXPORT-RESEARCH-1. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-02: research "reconstructing and exporting a GUI element or a whole GUI window". The game's own interface is meant here: its layout files, sprites, fonts and messages. The explorer's GUI application is held until the CLI is a solid foundation (the user, the same night), so this is CLI work: export, render, edit, import. Exports resolve their own dependencies and warn when incomplete (B62).

## The question

What would it take to rebuild one of the game's GUI windows from its files and export it?
- **The export:** a picture of the window as the game lays it out, and an editable form for modders. The form could be the layout as JSON or YAML with its sprites cut from their atlases as PNGs, an SVG, or HTML. Say which, and why.
- **The way back:** an edited window written back so the client loads it, byte-identical when unchanged.

## Do

1. **The data model, from the files.** Pick one GUI element (a button or a gauge) and one whole window, a menu or the title screen, and say why you chose them. Trace each to every file it needs:
   - the layout (rGUI and its family; `D:/ddon-data-s2/docs/explanation/resources/gui-layouts.md` and the class pages);
   - the textures and atlases;
   - the fonts (rGUIFont);
   - the messages (GMD);
   - the animations, the states and the scripts or flags the game drives.

   Show it as one tree with counts. Mark what the explorer reads today and what it does not.
2. **A trial reconstruction.** Draw the element and the window into PNGs from the layout's own data (positions, anchors, sizes, UVs, colours, draw order, text) with a script under `specs/037-client-explorer/research/scripts/gui-export-research-1/`.
   - Use today's explorer commands where they exist: `export` (JSON) and `texture`.
   - Say what is right and what is guessed. In particular: anchoring and the reference resolution, the blend modes, the font rendering, and the states.
3. **The way back:** which of the layout's files round-trip today (`verify`), and what an edit needs.
3a. **Fonts to open formats and back** (the user, 2026-12-02: "We should also be able to export font files to common open formats and reimport them to the game specific format"; 037 B68).
   - The game's fonts are `rGUIFont` (`.gfd`: `GFD\0`, version 0x10c06 as a `u32` at 0x4; e.g. `rom/browser_font_win/ui/00_font/ddo_font_jpn_win.gfd`, `rom/launcher/ui/l_uGUITitle/ui/00_font/ddo_font_vivi.gfd`) and `rBrowserFont` (`.bft`). The schema reads neither. Find all of them, their glyph textures, and their structure: glyph table, code points, metrics, kerning, pages.
   - Choose the open target formats from what modders' tools take. Candidates:
     - AngelCode BMFont (`.fnt` text, XML or binary, plus PNG pages) for bitmap fonts;
     - a TTF or OTF only where the game holds outlines, or names a system font.
   - Export one font to the chosen format and open it in a tool that reads that format; name the tool.
   - Say what a re-import must keep to write the `.gfd` and its textures byte-identical when nothing changed, and what an edit can change: new glyphs, a new atlas page, changed metrics.
4. **The cut.** CLI packages in dependency order, each with its first measurable step and its acceptance:
   - the readers still missing;
   - `gui export` and `gui import`;
   - the renderer for the picture;
   - the fonts: `font export` and `font import`, with the readers for rGUIFont and rBrowserFont (B68).

   Say what is shared with B21, the unread classes.

## Where things stand

- **The explorer:** `D:/ddon-client-explorer` (main) and its binary `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`.
- **037 `tasks.md`:**
  - B21, the unread classes: about 95 of 290 classes with files have no reader;
  - B39, the GUI application, held;
  - GUI-RESEARCH-1's report `research/gui-research-1/report.md`, which is about the explorer's own GUI, not the game's.
- **The client:** `D:/DDON_02030004/nativePC` (read-only); its GUI archives are under `rom/`.

## Never

- Never change git state or any code in either repository.
- Never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client/`.
- No model call.
- Outputs go under `target/explorer-samples/gui-export/` and are written by your scripts. The Write tool works only under `specs/*/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/gui-export-research-1/report.md`. The report holds:
- the trees;
- the PNGs, with what is right and wrong in each;
- the round trips;
- the fonts: their structure, the chosen formats, the one exported font, and what a byte-identical re-import needs;
- the cut;
- what you are least sure of.
