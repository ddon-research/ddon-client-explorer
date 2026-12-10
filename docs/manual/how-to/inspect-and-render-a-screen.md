# Inspect and render a GUI screen

This guide inspects a GUI screen (`rGUI`, `.gui`) and its dependencies (`gui deps`), and renders a frame of a sequence into a PNG image (`gui render`). What a screen and its [classes](../../reference/glossary.md#class) hold is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the [client folder](../../reference/glossary.md#client-folder) named in `DDON_CLIENT_DIR` (or passed with `--client <dir>`).

## 1. Check a screen's dependencies

```powershell
ddon-client-explorer gui deps ui\01_hud\damage --language eng
```

`gui deps` locates the `.gui` entry (in `--archive <arc>` if given, else the first matching [archive](../../reference/glossary.md#archive)), then resolves its textures, fonts and font pages, messages, included screens and general resources across the screen's own archive, any `--loaded <arc>` archives in order, and the remaining archives. `--language <xxx>` substitutes the language token in loaded variants (`jpn`, `eng`, …). Pass `--json` for the machine-readable tree, or `--strict` / `--strict-applied` to fail on missing or unapplied resources.

## 2. Render a frame to PNG

```powershell
ddon-client-explorer gui render ui\01_hud\damage --language eng --sequence DEFAULT --frame 0 -o work\damage.png
```

Useful options when rendering dynamic screens:

- `--size <W>x<H>` overrides the screen's `viewSize` and `--background <RRGGBBAA>` sets the clear colour;
- `--hide <instance>` hides named GUI instances;
- `--text <object>=<string>` or `--message <object>=<package>:<key>` fills text objects whose strings code sets at run time (`--text` takes precedence).

Beside `damage.png`, the explorer writes `damage.png.report.json` listing each drawn node, blend state, bounds, skipped nodes, drawn strings, and unsupported features.

## 3. Export and import a screen document

```powershell
ddon-client-explorer gui export ui\01_hud\damage --sprites -o work\gui
ddon-client-explorer gui import work\files\<archive>\damage.gui work\gui\damage.gui.json -o work\new\damage.gui
```

`gui export` writes an editable JSON (or `--yaml`) document with resolved paths and optional atlas sprite cuts under `sprites/`; `gui import` builds the `.gui` binary back, recalculating sequence pools and resource counters when entries are added or removed. You can also add an edited `.gui.json` or `.gui.yaml` document directly to a [mod's](../../reference/glossary.md#mod) manifest (`mod init` / `mod add`) and run `mod build` and `mod check`.

In [the window's 2D pane](../reference/window.md#the-panes), selecting any `rGUI` file lets you switch **Sequence** and **Language**, scrub or play frames (`Space`), click **Widget boxes** to inspect and edit widget properties, toggle **GUI Nodes**, export/import GUI documents, and click **Export Screen PNG…**. [The commands](../reference/commands.md#2d-gui-and-audio) lists all options.
