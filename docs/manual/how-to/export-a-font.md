# Export and import a font

This guide converts a game font to AngelCode BMFont descriptors and PNG pages for editing, builds the font back, and puts the files into an [archive](../../reference/glossary.md#archive). The game uses GUI fonts (`rGUIFont`, `.gfd`) whose glyphs sit on separate `.tex` pages beside the `.gfd`, and launcher browser fonts (`rBrowserFont`, `.bft`) whose pages sit inside `fontjpn00.bft` and `fontjpn01.bft`. What each [class](../../reference/glossary.md#class) holds is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the font's files (extracted with `extract` as in [your first edit](../tutorials/first-edit.md#2-take-the-files-out-of-an-archive), or named by archive path with `--client`) and an image or BMFont editor.

## 1. Export the font

For a GUI font, keep the `.gfd` file and its `.tex` page files in the same folder (or pass `--client` to read them from the client's archives) and run:

```powershell
ddon-client-explorer font export work\files\<archive>\<entry>.gfd -o work\font
```

The explorer writes into `work\font`:

- `<name>.fnt` (BMFont text descriptor) and `<name>.xml.fnt` (BMFont XML descriptor);
- `<name>.ddon.json`, the [sidecar](../../reference/glossary.md#sidecar) holding what BMFont has no place for;
- one PNG per texture page, showing glyph coverage in alpha over white.

For a browser font, pass one or both `.bft` files (local files or archive paths with `--client`):

```powershell
ddon-client-explorer font export work\files\<archive>\fontjpn00.bft work\files\<archive>\fontjpn01.bft -o work\font
```

If a single `.bft` file is not named `fontjpn00` or `fontjpn01`, pass `--file 0` or `--file 1` to name its slot half. Add `--pages` to write only the coverage PNGs without descriptors or a sidecar.

## 2. Edit the descriptor and pages

Edit the glyph images in the PNG pages, or update `<name>.fnt` or `<name>.xml.fnt` with a BMFont tool while keeping `<name>.ddon.json` beside them.

- **GUI fonts:** you can edit either `<name>.fnt` or `<name>.xml.fnt`. An unchanged PNG page keeps its original `.tex` bytes; a changed or added page is encoded to the page format. If a page uses a texture format without a PNG encoder (`BC5_SNORM`, `BC7_UNORM` or `BC7_UNORM_SRGB`), unchanged pages keep their `.tex` bytes while changing that page's PNG is refused.
- **Browser fonts:** each character stays at its Shift-JIS code's cell, and every pixel's alpha must be a 4-bit coverage multiple of 17 (`0`, `17`, `34`, …, `255`).

## 3. Build the font again

For a GUI font, pass the descriptor (text or XML) and its sidecar:

```powershell
ddon-client-explorer font import work\font\<name>.fnt --sidecar work\font\<name>.ddon.json -o work\new\<entry>.gfd
```

`font import` reads the PNG pages from the descriptor's folder and looks for the original `.tex` pages in `--pages <dir>` (by default `--out`'s folder, `work\new`). It writes the new `.gfd` and its `.tex` pages into `work\new`, and prints any `warning` lines, each `page` with how it was written, and `characters`.

For a browser font, `--out` is a folder where `fontjpn00.bft` and/or `fontjpn01.bft` are written:

```powershell
ddon-client-explorer font import work\font\fontjpn.fnt --sidecar work\font\fontjpn.ddon.json -o work\new
```

## 4. Put the files into an archive

You can add an edited `.fnt` descriptor with its `--sidecar <name>.ddon.json` directly to a [mod](../../reference/glossary.md#mod) (`mod init` / `mod add`) and run `mod build` and `mod check`, or put the `.gfd`/`.tex` or `.bft` files back with `replace` or `pack`, as [Replace a sound](replace-a-sound.md#4-put-it-into-the-archive) shows. In [the window](../../manual/reference/window.md#the-panes), the **2D** pane offers **Export BMFont + PNG Pages…** and **Import BMFont…** directly. [The commands](../reference/commands.md#2d-gui-and-audio) list all options of `font export` and `font import`.
