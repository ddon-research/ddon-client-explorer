# Maps and markers

`ddon-client-explorer` stitches map tile grids from [`rGUIMapSetting`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rGUIMapSetting/) (`.gmp`), resolves floor bounds and spot filters from [`rMapSpotData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotData/) (`.msd`), `mapSpotStageList.msl` ([`rMapSpotStageList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotStageList/)) and [`rFieldMapData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rFieldMapData/) (`.fmd`), and exports composite PNG maps with optional marker overlays. In the window, it renders an interactive **2D** map viewer linked with **Objects -> Maps**, **Areas & Warps** and **Quests**.

## At a glance

| Capability | GUI mode (`ddon-client-explorer-gui`) | CLI mode (`ddon-client-explorer`) | Notes |
| --- | --- | --- | --- |
| Map PNG export | **Export Stitched Map PNG…** in **Objects -> Maps** & **Export** menu | `map export <target> [--markers] [--floor <n>] [--variant <n>] [--tile-side <px>] -o <png>` | Stitches `mTextureNumX × mTextureNumY` tiles into one RGBA PNG |
| Interactive map viewer | **Objects -> Maps** + **2D** pane | — | Auto-opens **2D**; floor picker, **1:1** / **Fit** zoom, pan, hover tooltips and click-to-pick |
| Spot & point markers | **Markers** checkbox (**Objects**) & **Show Markers** (**2D**) | `--markers` | Draws centred spot labels, field point dots and `SPOT_NAME_<mMessId>` names |
| Warp & area focus pins | **Show on 2D Map** in **Areas & Warps** **Details** | — | Projects 3D world coordinates onto the floor image and centres a target reticle |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rGUIMapSetting`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/ui/02_map/map/field000/field000_m00/ui/02_map/map/field000/field000_m00.gmp.json), [`rMapSpotData`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/scr/msd/st0200/scr/msd/st0200.msd.json), [`rMapSpotStageList`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/ui/gui_cmn/scr/msd/mapSpotStageList.msl.json), [`rFieldMapData`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/scr/lm/landMarkField01/scr/lm/landMarkField01.fmd.json), [`rStageInfo`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/stage/st0100/st0100/scr/st0100/etc/st0100.sti.json).

## Parsing, resolution and round-trip rules

The explorer resolves each stage map from its `rStageInfo` (`mAnotherMapName`, or the stem of `mprModel` mapped through canonical field aliases `fd000_m00` -> `field000_m00` and `sfd000_m00..02` -> `sfield000_m00`). Land maps cover `field000_m00`, `field003_m00` and `field004_m00` plus their `sfield*` wide-map counterparts.

The diagram below answers how map tiles and marker records combine into a stitched floor image. Arrows show lookup and coordinate projection into the final **2D** canvas or PNG; node colours mark client data (amber), floor hit-testing (purple), tile and coordinate lookup (blue) and rendered output (green).

```mermaid
flowchart LR
  GMP["rGUIMapSetting (.gmp)"]:::data --> TILES["Tile archives (RES_ID_MAP00_TEX)"]:::framework
  GMP --> HIT["AreaHitShape / OBB floor hit-test"]:::foundation
  MSD["rMapSpotData (.msd)"]:::data -->|filtered by mapSpotStageList.msl| HIT
  FMD["rFieldMapData (.fmd)"]:::data --> PROJ["World-to-pixel projection (uGUIMap scale + mCenter)"]:::framework
  HIT --> PROJ
  TILES --> OUT["Stitched floor canvas & 2D / PNG markers"]:::application
  PROJ --> OUT
```

- **Archive tag resolution:** The explorer hashes archive names with JAMCRC and locates them through the [client folder's](../../reference/glossary.md#client-folder) [archive](../../reference/glossary.md#archive) lists. The map's archive holds `RES_ID_<MAP>_GMP` (`rGUIMapSetting`). Each tile archive `<map>_<row:02><col:02>_<floor:02><variant:02>[_ID]` (using `_ID` when `mUseIdTex` is set) holds mip 0 tile imagery (`RES_ID_MAP00_TEX`) and tile field points (`RES_ID_MAP00_FMD`, `rFieldMapData`). Stage spots live in `st<NNNN>_msd` (`RES_ID_SPOT_NAME_MSD`, `rMapSpotData`).
- **`mapSpotStageList.msl` filtering:** When `ui/gui_cmn/scr/msd/mapSpotStageList.msl` (`rMapSpotStageList`) is present, stage spot loading only includes stages listed in that table.
- **`rAreaHitLayout` OBB floor hit-testing (`floor_no == -9999`):** A spot with `mFloorCheck` disabled applies to every floor. When `mFloorCheck` is enabled and `floor_no >= 0`, the explorer uses that floor index directly. When `floor_no < 0` (such as `floor_no == -9999`), it tests the spot's 3D world position against each floor's [`AreaHitShape`](https://ddon-research.github.io/ddon-data-s2/reference/data-classes/stage-and-map/AreaHitShape/) volume in `rGUIMapSetting::data`—evaluating oriented bounding box (OBB) axes and extents for `rAreaHitLayout` volumes as well as axis-aligned bounding box (AABB), sphere, cylinder, capsule, area polygon, cone and global shapes—and falls back to `mFloorBaseId` if no volume matches.
- **World-to-map projection:** 3D world `(x, y, z)` coordinates project onto composite pixel coordinates as `(x * scale + mCenter.x, z * scale + mCenter.y)` using `uGUIMap`'s exact screen scale for stage, field or wide land maps.
- **Partial-floor reporting:** Each floor expects `mTextureNumX * mTextureNumY` tile slots (512×512 pixels per tile by default). When the client ships only a subset of tiles for a floor grid, the viewer records a partial-floor note (`Floor <n>: <found>/<expected> client tiles present`) rather than failing.

## GUI mode

![`ddon-client-explorer-gui` with **Objects -> Maps** selecting The White Dragon Temple (`lb000_m00`, `stage 200`) and the **2D** pane showing `lb000_m00` at `36%` zoom with `8 marks on this floor`, **Show Markers** enabled, and 8 centred spot labels](../../images/features/maps-and-markers.png)

*`ddon-client-explorer-gui` inspecting The White Dragon Temple (`lb000_m00`) in **Objects -> Maps** and the **2D** pane with **Show Markers** enabled and 8 centred spot labels drawn on the stitched floor. Click the image to zoom and pan.*

Selecting any map in **Objects -> Maps** switches automatically to the **2D** pane ([The window](../reference/window.md#the-panes)) and renders decoded tiles lazily to GPU textures:

- **Objects -> Maps controls:** Selecting a map displays jump buttons for its linked stages (**Jump to Stage**), floor and mark counts, the **Markers** checkbox (synchronised with PNG export and the **2D** canvas), **Export Stitched Map PNG…**, and clickable resource chips for `rGUIMapSetting` and each tile texture.
- **Floor picker and zoom:** Maps with multiple floors or variants display a **Floor** selector alongside **1:1**, **Fit** and live zoom percentage readout; dragging pans and scrolling zooms.
- **Centred spot labels and point markers:** With **Show Markers** enabled, `rMapSpotData` spots render as centred text labels (`y + 24` offset, no dot) while `rFieldMapData` points render as dots whose labels appear on hover, selection or at zoom levels `>= 25%`. Clicking a marker shows `Picked: <name>`, its raw record fields and a clickable button to open the underlying `.msd` or `.fmd` file in **Tree**; partial-floor notes and missing-part details appear above the canvas.
- **World-projected warp focus pins:** From **Areas & Warps** in **Details** (via **Show on 2D Map**) or **Quests** cross-links, the explorer projects the target's world coordinates onto the matching map, switches to **2D**, zooms to at least `50%`, centres the viewport and draws a labelled orange target reticle (`MapFocusPin`).
- **Editing underlying map files:** Map PNG export is one-way for stitched images. To modify a map, export and re-import individual tile `.tex` textures via **2D** ([Export and import a texture](../how-to/export-a-texture.md)), or edit `rGUIMapSetting`, `rMapSpotData`, `rMapSpotStageList` and `rFieldMapData` records in **Text** or **Table** and stage them into **Changes** for **Build Modded Archives…**.

## CLI mode

```powershell
# Export floor 0 of stage 200 with spot and field point markers
ddon-client-explorer map export 200 --client "$env:DDON_CLIENT_DIR\rom" --markers -o work\st0200_floor0.png

# Export a specific floor and variant at 256 px per tile
ddon-client-explorer map export field000_m00 --floor 0 --variant 1 --tile-side 256 --markers -o work\field000_f0v1.png

# Pack and verify edited map tile textures or setting/spot documents in a mod
ddon-client-explorer mod build work\mod --client "$env:DDON_CLIENT_DIR\rom" -o work\built
ddon-client-explorer mod check work\mod work\built --client "$env:DDON_CLIENT_DIR\rom"
```

- `<target>` accepts a stage number (`200`, `st0200`) or map archive name (`lb000_m00`, `field000_m00`).
- `--floor <n>` selects `mFloorId` (defaulting to the first floor with tiles) and `--variant <n>` selects the variant suffix (defaulting to the first available variant in `0..=99`).
- `--markers` draws field point circles and readable backdrop labels for both `rMapSpotData` spots (offset downward by `y + 24` in 512 px tile units, without a point dot) and `rFieldMapData` points (excluding wide-map-hidden points on land maps when `mDispWideMap` is false).
- `--tile-side <px>` rescales each cell from the native 512 px tile size and scales marker positions proportionally; `-c`/`--client [<folder>]` selects the client folder, `--layout pc|ps4` selects the binary [layout](../../reference/glossary.md#layout) and `-o`/`--out` sets the PNG path (`<map>_floor<n>.png` by default).
- **Building and checking mods:** Because `map export` is read-only, tile texture edits (`texture export`/`texture import`) and edited `rGUIMapSetting`, `rMapSpotData`, `rMapSpotStageList` or `rFieldMapData` [documents](../../reference/glossary.md#document) go into a mod manifest and are compiled and verified into archives with `mod build` and `mod check`.

## Limits and further reading

- `map export` writes one floor and variant per invocation and requires a client folder (`-c`/`--client` or `DDON_CLIENT_DIR`) because tiles, settings and spot tables reside across indexed archives.
- Full CLI options and window controls: [Commands](../reference/commands.md#2d-gui-and-audio) and [The window](../reference/window.md#game-objects).
- Underlying client formats: [`rGUIMapSetting`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rGUIMapSetting/), [`rMapSpotData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotData/), [`rMapSpotStageList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotStageList/), [`rFieldMapData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rFieldMapData/), [`AreaHitShape`](https://ddon-research.github.io/ddon-data-s2/reference/data-classes/stage-and-map/AreaHitShape/) and [World features](https://ddon-research.github.io/ddon-data-s2/explanation/features/world/).
