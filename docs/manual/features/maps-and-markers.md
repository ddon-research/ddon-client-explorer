# Maps and markers

`ddon-client-explorer` stitches tile grids from [`rGUIMapSetting`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rGUIMapSetting/) (`.gmp`), resolves floor bounds and spot filters from [`rMapSpotData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotData/) (`.msd`), `mapSpotStageList.msl` ([`rMapSpotStageList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotStageList/)) and [`rFieldMapData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rFieldMapData/) (`.fmd`), exports composite PNG maps with optional marker overlays, and renders an interactive **2D** map viewer integrated with **Objects -> Maps**, **Areas & Warps** and **Quests**.

## At a glance

| Capability | CLI command | Window surface | Notes |
| --- | --- | --- | --- |
| Map PNG export | `map export <target> [--markers] [--floor <n>] [--variant <n>] [--tile-side <px>] -o <png>` | **Export Stitched Map PNG…** in **Objects -> Maps** & **Export** menu | Stitches `mTextureNumX × mTextureNumY` tiles into one RGBA PNG |
| Interactive map viewer | — | **Objects -> Maps** + **2D** pane | Auto-opens **2D**; floor picker, **1:1** / **Fit** zoom, pan, hover tooltips and click-to-pick |
| Spot & point markers | `--markers` | **Markers** checkbox (Objects) & **Show Markers** (2D) | Draws centered spot labels, field point dots and `SPOT_NAME_<mMessId>` names |
| Warp & area focus pins | — | **Show on 2D Map** in **Areas & Warps** **Details** | Projects 3D world coordinates onto the floor image and centres a target reticle |

## Parsing, resolution and round-trip rules

A stage map resolves from its `rStageInfo` (`mAnotherMapName`, or the stem of `mprModel` mapped through canonical field aliases `fd000_m00` -> `field000_m00` and `sfd000_m00..02` -> `sfield000_m00`), while land maps cover `field000_m00`, `field003_m00` and `field004_m00` plus their `sfield*` wide-map counterparts.

```mermaid
flowchart LR
  GMP["rGUIMapSetting (.gmp)"]:::data --> TILES["Tile archives (RES_ID_MAP00_TEX)"]:::framework
  GMP --> HIT["AreaHitShape / OBB floor hit-test"]:::foundation
  MSD["rMapSpotData (.msd)"]:::data -->|filtered by mapSpotStageList.msl| HIT
  FMD["rFieldMapData (.fmd)"]:::data --> PROJ["World-to-pixel projection (uGUIMap scale + mCenter)"]:::framework
  HIT --> PROJ
  TILES --> OUT["Stitched floor canvas & 2D / PNG markers"]:::application
  PROJ --> OUT

  classDef foundation fill:#ede9fe,stroke:#6d28d9,color:#1e1b4b
  classDef framework fill:#dbeafe,stroke:#1d4ed8,color:#0c1a3d
  classDef application fill:#dcfce7,stroke:#15803d,color:#052e16
  classDef external fill:#f1f5f9,stroke:#64748b,color:#0f172a
  classDef data fill:#fef3c7,stroke:#b45309,color:#451a03
```

The diagram answers how map tiles and marker records combine into a stitched floor image; arrows show the lookup and coordinate projection path into the final 2D canvas or PNG.

- **Archive tag resolution:** Archive names are hashed with JAMCRC and located via the client's archive lists. The map's archive holds `RES_ID_<MAP>_GMP` (`rGUIMapSetting`). Each tile archive `<map>_<row:02><col:02>_<floor:02><variant:02>[_ID]` (using `_ID` when `mUseIdTex` is set) holds mip 0 tile imagery (`RES_ID_MAP00_TEX`) and tile field points (`RES_ID_MAP00_FMD`, `rFieldMapData`). Stage spots live in `st<NNNN>_msd` (`RES_ID_SPOT_NAME_MSD`, `rMapSpotData`).
- **`mapSpotStageList.msl` filtering:** When `ui/gui_cmn/scr/msd/mapSpotStageList.msl` (`rMapSpotStageList`) is present, stage spot loading is restricted to the stages listed in that table.
- **`rAreaHitLayout` OBB floor hit-testing (`floor_no == -9999`):** When a spot has `mFloorCheck` disabled, it applies to every floor. When `mFloorCheck` is enabled and `floor_no >= 0`, that explicit floor index is used directly; when `floor_no < 0` (such as `floor_no == -9999`), the spot's 3D world position is tested against each floor's [`AreaHitShape`](https://ddon-research.github.io/ddon-data-s2/reference/data-classes/stage-and-map/AreaHitShape/) volume in `rGUIMapSetting::data` (evaluating OBB axes and extents for `rAreaHitLayout` volumes, as well as AABB, sphere, cylinder, capsule, area polygon, cone and global shapes) and falls back to `mFloorBaseId` if no volume matches.
- **World-to-map projection:** 3D world `(x, y, z)` coordinates project onto composite pixel coordinates as `(x * scale + mCenter.x, z * scale + mCenter.y)` using `uGUIMap`'s exact screen scale for stage, field or wide land maps.
- **Partial-floor reporting:** Each floor expects `mTextureNumX * mTextureNumY` tile slots (512×512 pixels per tile by default). When the client ships only a subset of tiles for a floor grid, the viewer records a partial-floor note (`Floor <n>: <found>/<expected> client tiles present`) rather than failing.

## Exporting, importing and editing

### Command line

```powershell
# Export floor 0 of stage 200 with spot and field point markers
ddon-client-explorer map export 200 --client "$env:DDON_CLIENT_DIR\rom" --markers -o work\st0200_floor0.png

# Export a specific floor and variant at 256 px per tile
ddon-client-explorer map export field000_m00 --floor 0 --variant 1 --tile-side 256 --markers -o work\field000_f0v1.png
```

- `<target>` accepts a stage number (`200`, `st0200`) or map archive name (`lb000_m00`, `field000_m00`).
- `--floor <n>` selects `mFloorId` (defaulting to the first floor with tiles) and `--variant <n>` selects the variant suffix (defaulting to the first available variant in `0..=99`).
- `--markers` draws field point circles and readable backdrop labels for both `rMapSpotData` spots (offset downward by `y + 24` in 512 px tile units, without a point dot) and `rFieldMapData` points (excluding wide-map-hidden points on land maps when `mDispWideMap` is false).
- `--tile-side <px>` rescales each cell from the native 512 px tile size and scales marker positions proportionally; `--layout pc|ps4` selects binary layout and `-o`/`--out` sets the PNG path (`<map>_floor<n>.png` by default).

### In the window

- **Objects -> Maps:** Selecting any map lists jump buttons for its linked stages, floor and mark counts, **Show the map in 2D**, the **Markers** checkbox (synchronised with both the live **2D** canvas and PNG export) and **Export Stitched Map PNG…**. Choosing a map switches automatically to the **2D** pane.
- **Editing underlying map files:** Map PNG export is one-way for stitched images; individual tile `.tex` textures can be exported and re-imported via **2D** or `texture` ([Export and import a texture](../how-to/export-a-texture.md)), and `rGUIMapSetting`, `rMapSpotData`, `rMapSpotStageList` and `rFieldMapData` records can be edited in **Text** or **Table**.

## Visualisation, playback and inspection

The **2D** map viewer ([The window](../reference/window.md#the-panes)) renders decoded tiles lazily to GPU textures and provides interactive navigation:

- **Floor picker and zoom:** Maps with multiple floors or variants display a **Floor** selector alongside **1:1**, **Fit** and live zoom percentage readout; dragging pans and scrolling zooms.
- **Centered spot labels and point markers:** With **Show Markers** enabled, `rMapSpotData` spots render as centred text labels (`y + 24` offset, no dot) while `rFieldMapData` points render as dots whose labels appear on hover, selection or at zoom levels `>= 25%`. Clicking a marker shows `Picked: <name>`, its raw record fields and a clickable button to open the underlying `.msd` or `.fmd` file in **Tree**; partial-floor notes and missing-part details appear above the canvas.
- **World-projected warp focus pins:** From **Areas & Warps** in **Details** (via **Show on 2D Map**) or **Quests** cross-links, the explorer projects the target's world coordinates onto the matching map, switches to **2D**, zooms to at least `50%`, centres the viewport and draws a labelled orange target reticle (`MapFocusPin`).

## Limits and further reading

- `map export` writes one floor and variant per invocation and requires a [client folder](../../reference/glossary.md#client-folder) (`-c`/`--client` or `DDON_CLIENT_DIR`) because tiles, settings and spot tables reside across indexed archives.
- Full CLI options and window controls: [Commands](../reference/commands.md#2d-gui-and-audio) and [The window](../reference/window.md#game-objects).
- Underlying client formats: [`rGUIMapSetting`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rGUIMapSetting/), [`rMapSpotData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotData/), [`rMapSpotStageList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rMapSpotStageList/), [`rFieldMapData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rFieldMapData/), [`AreaHitShape`](https://ddon-research.github.io/ddon-data-s2/reference/data-classes/stage-and-map/AreaHitShape/) and [World features](https://ddon-research.github.io/ddon-data-s2/explanation/features/world/).
