# Textures and icons

The explorer decodes, previews, converts and rebuilds MT Framework textures (`rTexture`, `.tex`) across uncompressed, block-compressed (`BC1-7`) and MT channel-packed formats (`BCX_YCCA`, `BCX_NM2`, `BCX_GRAYSCALE`, `BCX_NH`), including mipmaps, 2D texture arrays, cube maps and 64×64 item, equipment and skill icons.

## At a glance

| Item | Details |
| --- | --- |
| Class and extension | [`rTexture`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/texture-and-material/rTexture/) (`.tex`) |
| Supported versions and layouts | `0x209d` (sRGB) and `0xa09d` (linear), `TEX\0`; `pc` (32-bit offsets) and `ps4` (64-bit offsets) [layouts](../../reference/glossary.md#layout) |
| Interchange formats | DDS (all stored blocks and mip levels) or RGBA PNG (one mip level per layer) with `<png>.json` pixel-hash [sidecar](../../reference/glossary.md#sidecar) |
| CLI commands | `texture` (`--to dds\|png`, `--from dds\|png --like`) ([Commands](../reference/commands.md#2d-gui-and-audio)) |
| Window panes | **2D** canvas, **Objects** (**Items**, **Equipment**, **Jobs & Skills**, **Shops & Craft**) ([The window](../reference/window.md#the-panes)) |

How does a `.tex` file move between stored blocks, DDS containers, and editable PNG layers with byte-identical fallback? Arrows show the conversion paths and hash checks run by `texture`.

```mermaid
flowchart LR
  TEX[".tex subresources"]:::data -->|"--to dds"| DDS["DXGI DDS (all mips)"]:::external
  TEX -->|"--to png"| PNG["PNG per layer + .json hash"]:::external
  DDS -->|"--from dds --like"| REBUILD["Rebuilt .tex"]:::data
  PNG -->|"--from png --like"| CHECK{"Hash matches mip 0?"}:::framework
  CHECK -->|"Yes: unchanged"| ORIG["Original .tex bytes"]:::data
  CHECK -->|"No: encoded"| REBUILD
```

## Parsing, resolution and round-trip rules

A `.tex` file begins with a 16-byte `HEADER` (`TEX\0`, version `0x209d` or `0xa09d`, `level_count`, `width`, `height`, `array_count`, `format`, `depth`, and flags), followed on cube maps (`type == 6`) by 27 `f32` spherical-harmonic factors (`SHFACTOR`), an offset table of `level_count × array_count` subresource offsets (`u32` on PC, `u64` on PS4), and the subresource pixel blocks stored layer by layer and mip level by mip level.

### Supported formats and channel transforms

| Format group | Formats | Channel and storage behaviour |
| --- | --- | --- |
| Block-compressed | `BC1_UNORM`, `BC1_UNORM_SRGB`, `BC2_UNORM`, `BC2_UNORM_SRGB`, `BC3_UNORM`, `BC3_UNORM_SRGB`, `BC5_SNORM`, `BC7_UNORM`, `BC7_UNORM_SRGB` | Standard DXGI block layouts; `BC5_SNORM` and `BC7_UNORM` / `BC7_UNORM_SRGB` export to PNG for viewing and import back via DDS |
| Uncompressed | `R8G8B8A8_UNORM`, `R8G8B8A8_UNORM_SRGB`, `B8G8R8A8_UNORM`, `B8G8R8A8_UNORM_SRGB`, `B4G4R4A4_UNORM`, `R8_UNORM`, `R32_FLOAT` | Pixel widths of 8, 16 or 32 bits, each row padded to 4 bytes |
| `BCX_GRAYSCALE` | Code `25` | PC `BC1_UNORM` (PS4 `BC4`); PNG export expands the 6-bit green channel into RGB |
| `BCX_NM2` | Code `31` | PC `BC3_UNORM` (PS4 `BC5`); unpacks `(X, Y)` from alpha and green and reconstructs normal Z into RGB |
| `BCX_NH` | Code `37` | `BC3_UNORM`; preserves XYZ normal channels in RGB and height in alpha |
| `BCX_YCCA` / `BCX_YCCA_SRGB` | Codes `42` and `43` | `BC3_UNORM` storing `(Cr, Alpha, Cb, Y)` with chroma centred at `123`; converts YCbCr to RGBA under `--coverage colour`, or renders white with stored alpha under `--coverage alpha` |

### Pixel-hash sidecar and fidelity

Every PNG written by `texture --to png` writes a `<png>.json` sidecar holding the SHA-256 hash of the decoded image's little-endian width, height and RGBA bytes. When importing back with `texture --from png --like <tex>`, the explorer checks every layer's PNG against its `<png>.json` hash and against the `--like` texture's mip 0 output. If all layers match, it prints `unchanged` and returns the original `.tex` bytes identically; if any pixel changed, it prints `encoded`, inverts the channel transform, regenerates every mip level with a triangle filter, and encodes new blocks. Importing with `--from dds` prints `stored` and copies the DDS block levels directly, taking width, height, depth and mip level count from the DDS file while validating matching DXGI format, array layer count and cube-map flags.

### Item, equipment and skill icon decoding

In the window's **Objects** pane, **Items**, **Equipment**, **Shops & Craft** and **Jobs & Skills** decode 64×64 icons on background worker threads and cache the RGBA thumbnails in memory:

- **Item and equipment icons:** Resolved first from `ui/00_common/Item/icon_item<NNNNNN>_ID.tex`, falling back to `ui/00_common/item/ii<NNNNNN>.arc` (or loose `ui/00_common/item/ii<NNNNNN>/*.tex`) when no standalone texture path matches.
- **Skill and ability icons:** Resolved in **Jobs & Skills** from `ui/uGUISkill/ui/00_common/skill/skill_<NNNN>_ID.tex` and `ability_<NNNN>_ID.tex` (or matching `rTexture` archive entries).

For format layouts, see the [rTexture](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/texture-and-material/rTexture/) reference on the client data site.

## Exporting, importing and editing

Convert `.tex` files (or walk a directory recursively while preserving relative paths) to PNG or DDS:

```powershell
ddon-client-explorer texture work\files\rom\ui\00_common\Item\icon_item000001_ID.tex --to png -o work\tex
ddon-client-explorer texture ui/00_common/Item/icon_item000001_ID.tex --client --to dds -o work\tex
```

For multi-layer 2D texture arrays or 6-face cube maps, `--to png` writes `<name>.<layer>.png` (and `<name>.<layer>.png.json`) in layer order, whereas `--to dds` writes a single `<name>.dds` holding all layers, faces and mip levels. Pass `--mip <n>` to inspect a lower mip level as PNG, or `--coverage alpha` on `BCX_YCCA` font pages to view and edit alpha over white.

Import an edited DDS or one PNG per layer back into `.tex`, taking header metadata, `SHFACTOR` values and version from `--like`:

```powershell
ddon-client-explorer texture work\tex\icon_item000001_ID.png --from png --like work\files\rom\ui\00_common\Item\icon_item000001_ID.tex -o work\new\icon_item000001_ID.tex
```

When importing a multi-layer cube map or texture array from PNG, pass every layer's PNG path in layer order before `--from png --like <tex>`. For PC textures using default `--coverage colour`, PNGs and DDS files can also be added straight to `mod.json` for `mod build` and `mod check` (which verifies decoded texels within `32` of `255` for PNGs and exact read-back for DDS).

## Visualisation and inspection

Selecting any `rTexture` entry in the **Tree** opens it in the **2D** pane:

- **Channel toggles:** Toggle **R**, **G**, **B** and **A** individually to isolate packed masks, normal channels, height maps or alpha coverage.
- **Filtering and zoom:** Switch between **Nearest** (crisp texel inspection) and **Linear** filtering, reset zoom with **1:1** or fit the canvas with **Fit**, pan by dragging, and zoom with the scroll wheel.
- **Multi-layer and mip navigation:** Choose individual array layers or cube faces with **Layer** and inspect mip levels with **Level**.
- **YCCA coverage mode:** For `BCX_YCCA` and `BCX_YCCA_SRGB` textures, switch **Coverage** between **Colour** and **Alpha**; **Export PNG…** and **Import PNG / DDS…** honour the active **Coverage** selection.
- **Interactive export and import:** Use **Export PNG…** (writing `<png>.json` beside single-layer PNGs, or a folder for array/cube layers), **Export DDS…**, and **Import PNG / DDS…** (supporting multi-layer cube/array PNG selections) directly from the **2D** toolbar.

## Limits and further reading

- **Formats without a PNG encoder:** `BC5_SNORM`, `BC7_UNORM` and `BC7_UNORM_SRGB`—as well as PS4 `BCX_GRAYSCALE` and `BCX_NM2` textures under `--layout ps4`—decode to PNG for inspection only; use `--to dds` and `--from dds` to edit and re-import them.
- **Volume textures and dimensions:** PNG import requires `depth == 1` and exact mip 0 width, height and layer count matching the `--like` texture; DDS import can supply a new width, height, depth and mip count as long as DXGI format, array layer count and cube-map status match.
- **Further reading:** Follow [Export and import a texture](../how-to/export-a-texture.md) for a complete round-trip walkthrough, [Commands](../reference/commands.md#2d-gui-and-audio) for all `texture` options, and [The window](../reference/window.md#the-panes) for **2D** pane controls.
