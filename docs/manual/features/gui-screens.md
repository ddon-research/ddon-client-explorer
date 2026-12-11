# GUI screens

The explorer inspects dependencies, rasterises animated frames, exports and recompiles editable [documents](../../reference/glossary.md#document), and provides an interactive 2D screen player and inline widget editor for `rGUI` (`.gui`) screens.

## At a glance

| Item | Value | Details | Reference |
| --- | --- | --- | --- |
| Class & extension | `rGUI` (`.gui`) | Magic `GUI\0`, version `0x21f13` | [rGUI](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUI/) |
| Layouts | `pc`, `ps4` | PC 32-bit pointer slots widened to 64-bit on PS4 | [Layout](../../reference/glossary.md#layout) |
| CLI commands | `gui deps`, `gui render`, `gui export`, `gui import` | Dependency tree, frame PNG rasteriser, JSON/YAML document [round-trip](../../reference/glossary.md#round-trip) | [Commands](../reference/commands.md#2d-gui-and-audio) |
| Window views | **Objects -> Screens**, **2D** pane | Sequence/language player, **Widget boxes** editor, **GUI Nodes** filter | [The window](../reference/window.md#the-panes) |
| Dependencies | `rTexture`, `rGUIFont`, `rGUIMessage`, `rGUI`, `rShader2` | Blend states loaded from `usershader/DDOShaderPackage.mfx` | [Inspect and render a GUI screen](../how-to/inspect-and-render-a-screen.md) |

## Parsing, resolution and round-trip rules

The diagram below answers how an `rGUI` screen resolves its external assets, compiles a frame draw list and supports document round-trips. Arrows show lookup and compilation flow; node colours mark client assets (amber), searched archives (grey), shader blend states (purple), the draw-list compiler (blue) and rendered or document outputs (green).

```mermaid
flowchart LR
  Gui["rGUI (.gui)"]:::data --> Own["Screen's Own Archive"]:::external
  Own --> Loaded["--loaded Archives (e.g. ui/gui_cmn.arc)"]:::external
  Loaded --> Rest["Remaining Archives & --language"]:::external
  Rest --> Assets["Textures, Fonts, Messages & Child Screens"]:::data
  Gui --> Mfx["DDOShaderPackage.mfx Blend States"]:::foundation
  Assets --> Scene["Draw List & Mask Stack"]:::framework
  Mfx --> Scene
  Scene --> Png["Rendered PNG & Report / 2D Player"]:::application
  Gui <--> Doc["Editable .gui.json / .gui.yaml"]:::application
```

- **Binary layout (`0x21f13`):** The header (`0xa0` bytes plus 33 pointer slots) precedes 16-byte-aligned record sections, font filters, three derived value pools, extend data, string pool and vertex buffer. The writer recomputes section offsets, pool references, counts and total file size, refusing non-zero padding bytes or trailing data.
- **Resource resolution order:** For textures (`TEXTURE`), fonts (`FONT`) and their texture pages, messages (`MESSAGE`), included screens (`GUIRESOURCE`) and general resources (`GENERALRESOURCE`), the resolver checks the screen's own [archive](../../reference/glossary.md#archive) first, then any `--loaded` archives in order (in the desktop window, `ui/gui_cmn.arc` is preloaded when present), then the remaining client archives. When `--language <xxx>` (such as `jpn` or `eng`) is set, language tokens in resource paths are substituted before lookup.
- **Draw order and masking:** Sibling instances and objects are sorted stably by `Priority` ascending and walked depth-first. Each node evaluates its initial parameters, sequence parameters and keyed Hermite or step parameters at the requested frame. Stencil mask types `1`, `2`, `4` and `5` clip child quads inside (`1`, `4`) or outside (`2`, `5`) the mask shape, while mask types `3` and `6` multiply child alpha by the mask's alpha channel.

## Exporting, importing and editing

### Dependency inspection and frame rendering (`gui deps`, `gui render`)

```powershell
ddon-client-explorer gui deps ui\01_hud\damage --language eng --json
ddon-client-explorer gui render ui\01_hud\damage --language eng --sequence DEFAULT --frame 0 --size 1280x720 -o work\damage.png
```

- **`gui deps <path>`:** Accepts `[--archive <arc>]`, `[--client <dir>]`, repeatable `[--loaded <arc>]`, `[--language <xxx>]`, `[--json]`, and `[--strict | --strict-applied]`. Lists `differing` archive copies, missing or unapplied nodes, and the [completeness](../../reference/glossary.md#completeness) line.
- **`gui render <path>`:** Renders `(sequence, frame)` (defaulting to `DEFAULT` and `0.0`) to a PNG and writes `<out>.report.json` beside it listing drawn nodes, blend states, bounds, skipped nodes, drawn strings and unread feature counts. Runtime overrides include:
  - `--size <W>x<H>` to override the screen's `viewSize`, and `--background <RRGGBBAA>` for the clear colour (default `00000000`);
  - `--hide <instance>` (repeatable) to hide named instances;
  - `--text <object>=<string>` (repeatable) to inject literal runtime strings onto text objects by name or node path;
  - `--message <object>=<package>:<key>` (repeatable) to look up a key from an `rGUIMessage` (`.gmd`) package (`--text` takes precedence when both target the same object).

### Document export and import (`gui export`, `gui import`)

```powershell
ddon-client-explorer gui export ui\01_hud\damage --sprites --yaml -o work\gui
ddon-client-explorer gui import work\files\damage.gui work\gui\damage.gui.yaml -o work\new\damage.gui
```

- **`gui export`:** Writes `<stem>.gui.json` (or `<stem>.gui.yaml` with `--yaml`), including view-only resolved archive paths and `need_counters`. Passing `--sprites` crops referenced `mTextureRect` atlas regions into view-only PNGs under `<out>/sprites/` alongside `sprites/sprites.json` (ignored by `gui import`).
- **`gui import <gui> <doc> -o <gui>`:** Compiles an edited `.gui.json` or `.gui.yaml` against the original `.gui` template. Reports `identical` (returning original bytes unchanged), `values-edited` (patching parameter values in place) or `rebuilt` (recomputing sequence pools, string offsets and `need` object/instance counters), and verifies that the output reads back cleanly.
- **Modding integration:** Register edited `.gui.json` and `.gui.yaml` documents directly with `mod add` and compile them with `mod build` and `mod check` ([Commands](../reference/commands.md#modding)).

### In the window

In the **2D** pane (`Alt+4`):

- **Widget boxes:** Ticking **Widget boxes** overlays selectable bounding rectangles on all drawn quads (`cGUIObjTexture`, `cGUIObjPolygon`, `cGUIObjText`, and other drawables). Clicking a box selects the widget and opens an inline editor with **PosX**, **PosY**, **W**, **H**, **Visible**, **Alpha** (`0.0–1.0`) and **Text** (when present), plus **Apply** and **Clear** buttons. Applying an edit compiles updated `rGUI` bytes via the document compiler and stages them into **Changes**; **Undo** (`Ctrl+Z`), **Redo** (`Ctrl+Y` / `Ctrl+Shift+Z`) and **Revert Entry** work as with any staged edit.
- **Document buttons:** **Export Screen PNG...**, **Export GUI JSON...**, **Export GUI YAML...** (with **Cut Sprites** checkbox), and **Import GUI Document...** export and stage edits without leaving the window.

## Visualisation, playback and inspection

- **Objects -> Screens:** Lists `rGUI` screens and automatically opens the rendered screen preview in **2D** alongside its dependency entries ([The window](../reference/window.md#game-objects)).
- **Interactive screen player (2D pane):**
  - **Sequence** and **Language** pickers switch active animation sequences (showing frame counts) and language variants (`default` or client language codes such as `jpn`, `eng`).
  - **Play** / **Pause** (`Space` when no text input is focused) animates sequences at 30 frames per second, paired with the **Loop** checkbox and **Frame** slider.
  - **GUI Nodes** collapsible section (`GUI Nodes (N total, M hidden)`) filters node names with **Filter nodes**, toggles individual instance visibility checkboxes and provides **Show all**.
  - **2D viewport controls:** **Nearest** / **Linear** texture filtering, **R** / **G** / **B** / **A** channel toggles, **1:1** / **Fit** zoom and drag-to-pan.

## Limits and further reading

- **Runtime-supplied text:** Many HUD text objects start empty and receive strings from game code at run time; supply `--text` or `--message` to `gui render` to preview populated labels.
- **Unread runtime features:** Included child screens (`GUIRESOURCE`), font filters and certain secondary blend configurations are recorded in `<out>.report.json` under `unread` rather than executed identically to the live game engine.
- **Sprite cuts are view-only:** PNG files written by `--sprites` or **Cut Sprites** are reference crops only and are not read back by `gui import`.
- **Further reading:** [Inspect and render a GUI screen](../how-to/inspect-and-render-a-screen.md), [Commands](../reference/commands.md#2d-gui-and-audio), [The window](../reference/window.md#the-panes), and [rGUI](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUI/) on the client data site.
