# Export and import a texture

This guide converts one of the game's textures (`rTexture`, `.tex`) to PNG or DDS for editing, writes it back in the game's form, and puts it into an [archive](../../reference/glossary.md#archive). What a texture file holds is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the `.tex` file (extracted with `extract` as in [your first edit](../tutorials/first-edit.md#2-take-the-files-out-of-an-archive), or named by its archive path with `--client`) and an image editor.

## 1. Export the texture

To edit a texture as PNG:

```powershell
ddon-client-explorer texture work\files\<archive>\<entry>.tex --to png -o work\tex
```

Given a folder, `texture` walks it for `.tex` files and keeps their relative paths under `-o`/`--out`; pass `--client` (and optionally `--archive <arc>`) to export an entry directly from the client's archives without extracting first. For each texture, `--to png` writes one PNG of mip level 0 (`<name>.png`, or `<name>.<layer>.png` for each layer of a cube map or texture array) and a [sidecar](../../reference/glossary.md#sidecar) `<png>.json` beside it that records the decoded pixels' SHA-256 hash. Pass `--mip <n>` to inspect another mip level.

To keep every mip level and stored block as the file holds it, export to DDS instead:

```powershell
ddon-client-explorer texture work\files\<archive>\<entry>.tex --to dds -o work\tex
```

### Formats, channels and mip levels

Each client texture format needs its own channel mapping and encoding rule when converted to PNG or DDS:

- **Channel transforms:** when writing PNGs, the explorer applies the channel transform that MT's own formats need (`BCX_YCCA` and `BCX_YCCA_SRGB` convert YCbCr to RGB, `BCX_NM2` rebuilds Z from X and Y, and `BCX_GRAYSCALE` expands green to RGB). DDS keeps the stored blocks unchanged.
- **Font coverage pages:** for a `BCX_YCCA` font page, pass `--coverage alpha` on both `--to png` and `--from png` to edit the page as white with its stored alpha rather than YCbCr colours; importing writes neutral chroma and full luma back.
- **Mip levels:** importing from PNG replaces mip level 0 at the original width, height and layer count, generates the remaining mip levels, and encodes every level to the original texture's format.
- **Formats without a PNG encoder:** `BC5_SNORM`, `BC7_UNORM` and `BC7_UNORM_SRGB` (as well as PS4 `BCX_GRAYSCALE` and `BCX_NM2` textures under `--layout ps4`) export to PNG for viewing, and must be imported from DDS (`--to dds` / `--from dds`).

## 2. Edit and write the texture back

Open `<name>.png` (or `<name>.dds`) in your editor, save your changes, and write the `.tex` file back using the original file as `--like`:

```powershell
ddon-client-explorer texture work\tex\<entry>.png --from png --like work\files\<archive>\<entry>.tex -o work\new\<entry>.tex
```

`--like` keeps the original texture's format, header fields, spherical-harmonic factors and version. For a cube map or texture array imported with `--from png`, pass every layer's PNG in layer order. When every PNG still decodes to the hash in `<png>.json` and matches the original texture's mip 0, the explorer prints `unchanged` and writes the original bytes back; otherwise it prints `encoded` (lossy) and builds new mip levels.

To import an edited DDS file instead:

```powershell
ddon-client-explorer texture work\tex\<entry>.dds --from dds --like work\files\<archive>\<entry>.tex -o work\new\<entry>.tex
```

A DDS import takes the width, height, depth and mip level count from the DDS file and copies its blocks directly (`stored`), provided its DXGI format, array layer count and cube-map flag match the `--like` texture.

## 3. Put it into an archive

For a PC-layout texture using default colour coverage (`--coverage colour`), you can name an edited PNG (single or multi-layer) or DDS directly as the file of a [mod's](../../reference/glossary.md#mod) [manifest](../../reference/glossary.md#manifest) (`mod init` / `mod add`) and run `mod build` and `mod check`, as [your first edit](../tutorials/first-edit.md#5-write-the-mods-manifest-and-build-the-archive) shows. `mod check` verifies that every texel of a PNG lies within 32 of 255 (`--texel-tolerance`) and checks DDS round-trip read-back.

For a `--coverage alpha` font page, put the `.tex` file written by `texture --from` into the archive with `replace` or `pack`, as [Replace a sound](replace-a-sound.md#4-put-it-into-the-archive) shows. In [the window](../../manual/reference/window.md#the-panes), the **2D** pane offers **Coverage** (`Colour` / `Alpha`), **Export PNG…**, **Export DDS…** and **Import PNG / DDS…** directly. [The commands](../reference/commands.md#2d-gui-and-audio) list all options of `texture`.
