# GUI screens

The explorer inspects dependencies, rasterises animated frames, exports and recompiles editable [documents](../../reference/glossary.md#document), and provides an interactive 2D screen player and inline widget editor for `rGUI` (`.gui`) screens through both the desktop window's **2D** pane (**GUI mode**) and the command line (**CLI mode**).

## At a glance

| Item | Value | Details | Reference |
| --- | --- | --- | --- |
| Class & extension | `rGUI` (`.gui`) | Magic `GUI\0`, version `0x21f13` | [rGUI](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUI/) |
| Layouts | `pc`, `ps4` | PC 32-bit pointer slots widened to 64-bit on PS4 | [Layout](../../reference/glossary.md#layout) |
| Dependencies | `rTexture`, `rGUIFont`, `rGUIMessage`, `rGUI`, `rShader2` | Blend states loaded from `usershader/DDOShaderPackage.mfx` | [Inspect and render a GUI screen](../how-to/inspect-and-render-a-screen.md) |
| **GUI mode** (`ddon-client-explorer-gui`) | **Objects -> Screens**, **2D** pane (`Alt+4`) | **Sequence**/**Language** player, **Widget boxes** inline editor, **GUI Nodes** filter, and PNG/JSON/YAML export & import | [The window](../reference/window.md#the-panes) |
| **CLI mode** (`ddon-client-explorer`) | `gui deps`, `gui render`, `gui export`, `gui import`, `mod build`, `mod check` | Dependency tree, frame PNG rasteriser, JSON/YAML document [round-trip](../../reference/glossary.md#round-trip), and mod archive compilation | [Commands](../reference/commands.md#2d-gui-and-audio) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rGUI`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/event/st0110/st0110ev000/ui/04_event/event_title.gui.json), [`rTexture`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/mod/cm/m_cm01_00/m_cm01_00_00_BM.tex.json), [`rGUIFont`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/browser_font_win/ui/00_font/ddo_font_jpn_win.gfd.json), [`rGUIMessage`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/MyRoom/ui/00_message/common/furniture_group_name.gmd.json).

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

## GUI mode

![2D pane on gpshop02.gui fitted at 63% showing the shop UI layout, Sequence and Language pickers, GUI Nodes (121 total, 0 hidden), and Export and Import buttons](../../images/features/gui-screens.png)

*The **2D** pane displaying `ui/02_gpshop/gpshop02.gui` fitted at 63% (`DEFAULT 1280×720, frames 0 to 101`), showing **Sequence** and **Language** pickers, **GUI Nodes (121 total, 0 hidden)**, and the PNG, JSON, YAML and import buttons. Click any image to zoom and pan.*

In `ddon-client-explorer-gui`, selecting an `rGUI` record or screen entry opens the interactive screen player and editor in the **2D** pane (`Alt+4`; [The window](../reference/window.md#the-panes)):

- **Objects -> Screens:** Lists `rGUI` screens and opens the rendered screen preview automatically in **2D** alongside its dependency entries ([The window](../reference/window.md#game-objects)).
- **Interactive screen player:**
  - **Sequence** and **Language** pickers switch active animation sequences (showing frame counts) and language variants (`default` or client language codes such as `jpn`, `eng`).
  - **Play** / **Pause** (`Space` when no text input is focused) animates sequences at 30 frames per second, paired with the **Loop** checkbox and **Frame** slider.
  - **GUI Nodes** collapsible section (`GUI Nodes (N total, M hidden)`) filters node names with **Filter nodes**, toggles individual instance visibility checkboxes and provides **Show all**.
  - **2D viewport controls:** **Nearest** / **Linear** texture filtering, **R** / **G** / **B** / **A** channel toggles, **1:1** / **Fit** zoom and drag-to-pan.
- **Widget boxes inline editor:** Ticking **Widget boxes** overlays selectable bounding rectangles on all drawn quads (`cGUIObjTexture`, `cGUIObjPolygon`, `cGUIObjText`, and other drawables). Clicking a box selects the widget and opens an inline editor with **PosX**, **PosY**, **W**, **H**, **Visible**, **Alpha** (`0.0–1.0`) and **Text** (when present), plus **Apply** and **Clear** buttons. Applying an edit compiles updated `rGUI` bytes through the document compiler and stages them into **Changes**; **Undo** (`Ctrl+Z`), **Redo** (`Ctrl+Y` / `Ctrl+Shift+Z`) and **Revert Entry** work as with any staged edit.
- **Document buttons:** **Export Screen PNG...**, **Export GUI JSON...**, **Export GUI YAML...** (with **Cut Sprites** checkbox), and **Import GUI Document...** export screens or stage document edits without leaving the window.

## CLI mode

In `ddon-client-explorer`, use `gui deps`, `gui render`, `gui export` and `gui import` to inspect, rasterise, export and rebuild `rGUI` screens from the terminal ([Inspect and render a GUI screen](../how-to/inspect-and-render-a-screen.md)):

```powershell
ddon-client-explorer gui deps ui\01_hud\damage --language eng --json
ddon-client-explorer gui render ui\01_hud\damage --language eng --sequence DEFAULT --frame 0 --size 1280x720 -o work\damage.png
ddon-client-explorer gui export ui\01_hud\damage --sprites --yaml -o work\gui
ddon-client-explorer gui import work\files\damage.gui work\gui\damage.gui.yaml -o work\new\damage.gui
```

### `gui` subcommand flags

| Command | Flag | Purpose |
| --- | --- | --- |
| `gui deps` / `render` / `export` | `--archive <arc>` | Archive under `rom` holding the screen (defaults to the first matching archive) |
| `gui deps` / `render` / `export` | `--client <folder>` | Client folder (`nativePC` or `rom`); defaults to `DDON_CLIENT_DIR` |
| `gui deps` / `render` / `export` | `--loaded <arc>` | Repeatable archive searched in order after the screen's own archive |
| `gui deps` / `render` / `export` | `--language <xxx>` | Language short name (`jpn`, `eng`, etc.) replacing path language tokens |
| `gui deps <path>` | `--json` | Emit the dependency tree as JSON |
| `gui deps <path>` | `--strict` / `--strict-applied` | Exit `1` on missing nodes (excluding runtime-drawn nodes), or also on unapplied nodes |
| `gui render <path>` | `--sequence <name>` / `--frame <n>` | Animation sequence name (default `DEFAULT`) and frame number (default `0.0`) |
| `gui render <path>` | `--size <W>x<H>` / `--background <RRGGBBAA>` | Override `viewSize` and clear colour (default `00000000`) |
| `gui render <path>` | `--hide <instance>` | Repeatable instance name hidden at render time |
| `gui render <path>` | `--text <object>=<string>` | Repeatable literal runtime text override by object name or node path |
| `gui render <path>` | `--message <object>=<package>:<key>` | Repeatable `rGUIMessage` (`.gmd`) key lookup (`--text` wins if both target the same object) |
| `gui render <path>` | `-o, --out <png>` | Output PNG path; writes `<out>.report.json` beside it |
| `gui export <path>` | `-o, --out <dir>` | Destination folder for `<stem>.gui.json` (or `.gui.yaml`) |
| `gui export <path>` | `--yaml` / `--sprites` | Write YAML instead of JSON; cut `mTextureRect` regions into view-only PNGs under `<out>/sprites/` |
| `gui import <gui> <doc>` | `-o, --out <gui>` | Compile edited `.gui.json` or `.gui.yaml` against `<gui>` template and verify read-back |

- **`gui deps`:** Lists `differing` archive copies, missing or unapplied nodes, and the [completeness](../../reference/glossary.md#completeness) line.
- **`gui render`:** Writes `<out>.report.json` beside the PNG listing drawn nodes, blend states, bounds, skipped nodes, drawn strings and unread feature counts.
- **`gui export` and `gui import`:** `gui export` includes view-only resolved archive paths and `need_counters` (plus `sprites/sprites.json` when `--sprites` is passed, ignored on import). `gui import` reports `identical` (returning original bytes unchanged), `values-edited` (patching parameter values in place) or `rebuilt` (recomputing sequence pools, string offsets and `need` object/instance counters), and verifies that the output reads back cleanly.
- **Modding workflow (`mod build`, `mod check`):** Register edited `.gui.json` and `.gui.yaml` documents in `mod.json` with `mod add`, then compile patched archives with `mod build` and verify read-back with `mod check` ([Commands](../reference/commands.md#modding)).

## Limits and further reading

- **Runtime-supplied text:** Many HUD text objects start empty and receive strings from game code at run time; supply `--text` or `--message` to `gui render` to preview populated labels.
- **Unread runtime features:** Included child screens (`GUIRESOURCE`), font filters and certain secondary blend configurations are recorded in `<out>.report.json` under `unread` rather than executed identically to the live game engine.
- **Sprite cuts are view-only:** PNG files written by `--sprites` or **Cut Sprites** are reference crops only and are not read back by `gui import`.
- **Further reading:** [Inspect and render a GUI screen](../how-to/inspect-and-render-a-screen.md), [Commands](../reference/commands.md#2d-gui-and-audio), [The window](../reference/window.md#the-panes), and [rGUI](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUI/) on the client data site.
