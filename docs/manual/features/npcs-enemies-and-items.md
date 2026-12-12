# NPCs, enemies and items

`ddon-client-explorer` assembles multi-part 3D characters, monsters and equippable gear with [montage](../../reference/glossary.md#montage), colour-set, palette and erosion presets. You can play `.lmt` animations on NPCs and enemies, browse linked **Details** tables, and export server-ready [names tables](../../reference/glossary.md#names-table) (`names export`) and [catalogues](../../reference/glossary.md#catalogue) (`catalog export`).

## At a glance

| Domain | 3D assembly & presets | GUI mode (`ddon-client-explorer-gui`) | CLI mode (`ddon-client-explorer`) |
| --- | --- | --- | --- |
| **NPCs** | Humanoid `n<id>_<look>.ned` parts (`body`, `hair`, `beard`, equipment, weapons) or enemy-backed `mUnitType == 3` | **Look** selector, **Show NPC in 3D**, **Export NPC glTF…**, interactive `.lmt` **Motion pose** player | `npc export <id> [--look <n>] -o <dir>`, `model import`, `mod build`, `mod check` |
| **Enemies** | `EM%06X` archive list, spawn `rDDOModelMontageEm` visibility, colour sets, `.lmt` animations and `Idle`/`Active` erosion scale | **Spawn montage** & **Erosion** (`Idle` / `Active`) selectors, **Show enemy in 3D**, **Export Enemy glTF…**, **Motion pose** player | `enemy export <id> [--montage <n>] [--erosion idle\|active] -o <dir>`, `model import`, `mod build`, `mod check` |
| **Items** & **Equipment** | `rWeaponResTable` `.mod` lookup with `rDDOModelMontage` parts and `color_no` presets | 64×64 icons, **Show item in 3D** / **Show equipment in 3D**, **Model** variant picker, rich stats, craft & shop links in **Details** | `model export --montage <dmt> --color <n> --model-parts <n>`, `model import`, `mod build`, `mod check` |
| Gameplay **Details** & tables | — | Rich **Details** views for `Items`, `Equipment`, `Jobs & Skills`, `Shops & Craft`, `Quests`, `Areas & Warps`, `Awards & Guides` and `Dialogs`; **Export Names TSV…** / **Export Catalogue TSV…** | `names export`, `names compare`, `catalog export` |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rDDOModelMontageEm`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/obj/em/em010100/model/em010100.dme.json), [`rWeaponResTable`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/character_edit_select/etc/wepResTable.wrt.json), [`rDDOModelMontage`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/armor/aa200000_00/obj/aa/aa200000/model/aa200000_00.dmt.json), [`rNpcLedgerList`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/npc/npc_common/etc/npc/npc.nll.json), [`rNpcEditData`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/event/st0100/st0100ev105/obj/np/np400000/edit/n0020_00.ned.json), [`rBitTable`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/obj/em/em010100/params/collisionBit.btb.json), [`rEnemyStatusChange`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/obj/em/em010100/params/em010100.est.json), [`rErosionSmallInfoRes`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010160/obj/em/em010160/params/em010160.eroSmall_info.json), [`rItemList`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/base/etc/itemlist.ipa.json), [`rShopGoods`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/sg300000/etc/goods_general.spg_tbl.json), [`rQuestList`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/quest/q00000001/quest/00000001/q00000001_st0101.qst.json), [`rAchievement`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/ui/gui_cmn/ui/00_param/achievement.acv.json).

## Parsing, resolution and round-trip rules

Character and equipment assembly reconstructs the runtime hierarchy and material state the client builds in memory, rather than exporting isolated raw `.mod` files.

The diagram below answers how NPC, enemy and montage rules resolve into an assembled 3D scene. Arrows follow lookup from ledgers or item tables through part visibility, palette/colour and erosion presets into the final glTF or viewport scene; node colours mark client tables (amber), unit checks (blue), part assembly (green), palette/erosion presets (purple) and 3D output (grey).

```mermaid
flowchart TD
  LED["NPC ledger / Enemy tag / rItemList"]:::data --> BACK{"mUnitType == 3?"}:::framework
  BACK -->|no: humanoid .ned| PARTS["Body, hair, beard & equip models + hide words"]:::application
  BACK -->|yes: enemy EM tag| EM["rDDOModelMontageEm + colour set + .lmt motions"]:::application
  PARTS --> EDIT["Character-edit palettes & rDDOModelMontage colours"]:::foundation
  EM --> ERO["Erosion preset: Idle or Active (mScaleActiveRate / 1.14)"]:::foundation
  EDIT --> SCENE["Assembled glTF scene & live 3D preview"]:::external
  ERO --> SCENE
```

- **Humanoid NPCs (`n<id>_<look>.ned`) and enemy-backed NPCs (`mUnitType == 3`):** Looking up an NPC in [`rNpcLedgerList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-other/rNpcLedgerList/) (`etc\npc\npc`) checks `mUnitType`. Standard humanoid NPCs read [`rNpcEditData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-other/rNpcEditData/) (`n<id>_<look>.ned`), resolve body/face joint presets, apply `pl_parts` and `equip_parts` hide words, bake character-edit palettes (skin, hair, beard) and montage colour sets, and attach weapons at `weapon_offset` joints. When `mUnitType == 3`, the NPC uses the enemy [archive](../../reference/glossary.md#archive) `EM%06X` named by `mUnitTypeParam`.
- **Enemy spawn montages and `Idle`/`Active` erosion scaling:** Enemy lookup resolves the `EM%06X` tag in the archive lists for its `.mod`, material changes, [`rDDOModelMontageEm`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/model-and-mesh/rDDOModelMontageEm/), bit table (`rBitTable`), status changes ([`rEnemyStatusChange`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-tables/rEnemyStatusChange/)) and `.lmt` motion lists. Selecting `--erosion active` (or **Active** in **Enemies**) reads `mScaleActiveRate` from `rErosionSmallInfoRes` (`.eroSmall_info`, checking `.eroSuper_info` if present) and applies uniform root scaling, falling back to `1.14` when no positive table rate overrides it.
- **Equippable item and weapon/armour assembly:** For [`rItemList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-other/rItemList/) entries with weapon or protector records, the explorer resolves `rWeaponResTable` (`mp_model_res` / `mp_model_res2`) `.mod` paths and applies the item's `model_parts` mask and `color_no` preset from [`rDDOModelMontage`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/model-and-mesh/rDDOModelMontage/).

## GUI mode

![`ddon-client-explorer-gui` with **Objects -> NPCs** selecting Gerd (`7`) and `n0007_00.ned` in the **Look** selector, and the **3D** pane rendering `NPC n0007_00: 6 parts, 32 draws, 60 images` in **Shaded** mode with **Motion pose** controls](../../images/features/npcs-enemies-and-items.png)

*`ddon-client-explorer-gui` displaying Gerd (`7`) in **Objects -> NPCs** with the **Look** selector (`n0007_00.ned`) and the **3D** pane rendering the 6-part shaded character model alongside the **Motion pose** bar. Click the image to zoom and pan.*

- **Objects tabs and exports:** **NPCs** offers **Look**, **Show NPC in 3D** and **Export NPC glTF…**; **Enemies** offers **Spawn montage** (`Montage N`), **Erosion** (`Idle` / `Active`), **Show enemy in 3D** and **Export Enemy glTF…**; **Items** and **Equipment** offer **Show item in 3D**, **Show equipment in 3D** (plus **Show in 3D** inside **Details**) and a **Model** selector when multiple `.mod` variants exist. The **Objects** header also provides **Export Names TSV…** and **Export Catalogue TSV…**, and the **3D** toolbar provides **Export glTF + Sidecar…** and **Save 3D Screenshot PNG…**.
- **Interactive `.lmt` motion cycling in 3D:** In **3D** for both **NPCs** and **Enemies**, a live motion bar lets you tick **Motion pose**, pick any discovered `.lmt` archive entry and animation clip, toggle **Play** / **Pause** and **Loop**, scrub the **Frame** slider, switch **Travel** / **In-Place** root motion and **Mirror**, or click **Reset pose** to return to the default look pose.
- **Rich Details pane across gameplay domains:** Selecting records in these **Objects** tabs opens structured cross-linked views in **Details** ([The window](../reference/window.md#the-panes)):
  - **Items** & **Equipment:** 64×64 decoded item icons (`ii*.arc`), level/price/rank/grade/stack header, weapon/armour stat grids, general parameters, linked craft quality recipes (jumping to **Shops & Craft**), shop sources, and **Open in Equipment** / **Open in Items** / **Show in 3D** buttons.
  - **Jobs & Skills:** Job summaries with normal skills, custom skills, abilities and tutorial/master quest jumps; selecting a custom skill shows its icon and clickable **Lv 1**..**Lv Max** buttons displaying required job level, required JP and `msg_exp_index` descriptions per level.
  - **Shops & Craft:** Searchable [`rShopGoods`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-tables/rShopGoods/) catalogues with **All** and per-category filter pills, decoded item icons, prices and stock, plus craft quality and craft parameter tables with clickable item jumps.
  - **Quests:** [`rQuestList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-other/rQuestList/), cycle quest info, sequence lists, objective text entries, `.gmd` dialogue lines, marker counts and **Stage** / **Map** / **NPC** / **Dialog** jump buttons.
  - **Areas & Warps:** Area/spot/stage/field-map metadata, map coordinates, linked areas and stages, **Show on 2D Map** (opening **2D** centred on a projected reticle) and **Open in 3D Stage**.
  - **Awards & Guides:** Enriched [`rAchievement`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rAchievement/) cards (category, trophy tier, target count, description), emote cards with menu command strings, and paginated illustrated tutorial guides.

## CLI mode

```powershell
# Export an NPC look (plus per-part editable model folders) and an enemy with active erosion
ddon-client-explorer npc export 5 --look 0 -o work\npc\n0005
ddon-client-explorer enemy export 0x010100 --montage 0 --erosion active -o work\enemy\em010100

# Export static catalogue tables and unified names TSV for server or tooling use
ddon-client-explorer catalog export "$env:DDON_CLIENT_DIR" -o work\catalog --check
ddon-client-explorer names export "$env:DDON_CLIENT_DIR" -o work\names --check

# Re-import an edited part model and build/check modded client archives
ddon-client-explorer model import work\npc\n0005\body\body.gltf --sidecar work\npc\n0005\body\body.ddon.json -o work\new\body.mod
ddon-client-explorer mod build work\mod --client "$env:DDON_CLIENT_DIR\rom" -o work\built
ddon-client-explorer mod check work\mod work\built --client "$env:DDON_CLIENT_DIR\rom"
```

- `npc export <id>` accepts `--look <n>` (default `0`), `--client <folder>`, `--strict` / `--strict-applied` and `-o`/`--out`. It writes one editable folder per part (`<out>/<part>/<part>.gltf` with textures and `.ddon.json` [sidecar](../../reference/glossary.md#sidecar)) alongside the assembled `<out>/n<id>_<look>.gltf` scene and prints `part`, diagnostic and [completeness](../../reference/glossary.md#completeness) lines.
- `enemy export <id>` accepts `<id>` as `0x010100`, `em010100` or decimal, `--montage <n>`, `--erosion idle|active` (default `idle`), `--client <folder>`, `--strict` / `--strict-applied` and `-o`/`--out`. It writes the enemy's editable model folder plus `<out>/em<id>.gltf` and `<out>/em<id>.ddon-motion.json` with every motion list baked as glTF animations.
- **Re-importing edited models and packing mods:** Bring edited individual `.mod` parts from `npc export`, `enemy export` or `model export --montage <dmt> --color <n> --model-parts <n>` back with `model import` ([Export a model to glTF](../how-to/export-a-model.md)), then compile and verify modded archives using `mod build` and `mod check`.
- `catalog export <native> -o <dir>` and `names export <native> -o <dir>` share the same name and static-table resolution used across **Objects** and **Details**, supporting `--check`, `--no-cache` and `--rescan` and writing JSON tables (`manifest.json`) and `names.tsv` (compare exported TSVs with `names compare <expected> <found>`; see [Export the catalogue and names for a server](../../developers/how-to/server-catalogue.md)).

## Limits and further reading

- `npc export` notes that humanoid face shape deformation is not applied in the assembled glTF scene. Both `npc export` and `enemy export` are read-only assembly exporters; re-import edited part `.mod` files individually with `model import`.
- Step-by-step walkthrough: [Export an NPC or enemy to glTF](../how-to/export-an-npc-or-enemy.md).
- Full CLI and window reference: [Commands](../reference/commands.md#3d-and-scenes) and [The window](../reference/window.md#game-objects).
- Underlying client formats and mechanics: [`rNpcEditData`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-other/rNpcEditData/), [`rDDOModelMontage`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/model-and-mesh/rDDOModelMontage/), [`rDDOModelMontageEm`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/model-and-mesh/rDDOModelMontageEm/), [Erosion](https://ddon-research.github.io/ddon-data-s2/explanation/resources/erosion/), [Equipment parts](https://ddon-research.github.io/ddon-data-s2/explanation/resources/equipment-parts/), [Character edit palettes](https://ddon-research.github.io/ddon-data-s2/explanation/resources/character-edit-palettes/), [NPCs](https://ddon-research.github.io/ddon-data-s2/explanation/features/npcs/), [Enemies](https://ddon-research.github.io/ddon-data-s2/explanation/features/enemies/), [Items](https://ddon-research.github.io/ddon-data-s2/explanation/features/items/), [Jobs](https://ddon-research.github.io/ddon-data-s2/explanation/features/jobs/), [Shops](https://ddon-research.github.io/ddon-data-s2/explanation/features/shops/), [Quests](https://ddon-research.github.io/ddon-data-s2/explanation/features/quests/), [Achievements](https://ddon-research.github.io/ddon-data-s2/explanation/features/achievements/) and [Tutorials](https://ddon-research.github.io/ddon-data-s2/explanation/features/tutorials/).
