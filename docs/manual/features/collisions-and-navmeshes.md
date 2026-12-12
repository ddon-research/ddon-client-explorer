# Collisions and navigation meshes

`ddon-client-explorer` reads, exports, edits, rebuilds and visualises the client's three spatial boundary formats: collision meshes ([`rCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rCollision/), `.sbc`), object collisions ([`rObjCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rObjCollision/), `.col`) and [navigation meshes](../../reference/glossary.md#navmesh) ([`rNavigationMesh`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rNavigationMesh/), `.nav`). Unedited files [round-trip](../../reference/glossary.md#round-trip) byte for byte, while edited glTF or GLB geometry automatically updates part bounds, surface normals and spatial trees on import.

## At a glance

| Format | Extension | glTF representation | Round-trip & rebuild | GUI mode (`ddon-client-explorer-gui`) | CLI mode (`ddon-client-explorer`) |
| --- | --- | --- | --- | --- | --- |
| `rCollision` | `.sbc` | One mesh per part (`part_<N>`), flat-coloured primitive per material, `_MATERIAL` and `_ATTRIBUTE` corner attributes | Byte-identical if unedited; rebuilds vertex welding, triangle normals, bounds and [`NodeQuad`](https://ddon-research.github.io/ddon-data-s2/reference/data-classes/collision-and-physics/cBVHCollision.NodeQuad/) BVH trees on change | **3D** triangle picking, **Parts**, **Material Legend**, **Export glTF + Sidecar…**, **Export GLB + Sidecar…**, **Import glTF / GLB…** | `collision export`, `collision import`, `mod build`, `mod check` |
| `rObjCollision` | `.col` | Empty node per shape record (`node_<N>_geometry_<M>`) with shape kind, radius, offsets, extent and joints in `extras` | Updates shape parameters and node transforms back into `.col` records | **3D** tessellated spheres/capsules/boxes, `rObjCollision` node toggles, **Export glTF + Sidecar…**, **Import glTF / GLB…** | `collision export`, `collision import`, `mod build`, `mod check` |
| `rNavigationMesh` | `.nav` | Shared-vertex mesh split into walkable (`mConnect == true`) and disconnected primitives, area nodes, plus `.ddon-navmesh.json` [sidecar](../../reference/glossary.md#sidecar) | Byte-identical on fast path; welds edited triangles into polygon nodes and updates AABBs and quad-tree bounds | **3D** polygon preview, **Walkable** / **Disconnected** toggles, **Export Navmesh glTF + Sidecar…**, **Import Navmesh glTF / GLB…** | `navmesh export`, `navmesh import`, `mod build`, `mod check` |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rCollision`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/game_common/obj/om/om522540/collision/om522540_h00.sbc.json), [`rObjCollision`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/obj/em/em010100/collision/em010100.col.json), [`rNavigationMesh`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/stage/pd000/pd000_00/scr/pd/pd000/etc/pd000_00_nav.nav.json).

## Parsing, resolution and round-trip rules

Each reader and writer accepts both `pc` (32-bit) and `ps4` (64-bit) [layouts](../../reference/glossary.md#layout) and checks structural limits before writing binary buffers back.

How does edited collision and navigation geometry return to binary format? Arrows show the conversion path from client files through glTF editing to import verification.

```mermaid
flowchart LR
  SRC["Client .sbc / .col / .nav"]:::data -->|export| GLTF["glTF 2.0 / GLB + extras or sidecar"]:::external
  GLTF -->|edit geometry| EDIT["3D editor (Blender)"]:::application
  EDIT -->|import unchanged| KEEP["Byte-identical original"]:::foundation
  EDIT -->|import modified| REBUILD["Rebuilt bounds, normals & BVH / quad tree"]:::framework
```

### `rCollision` (`.sbc`)

- **Per-material primitives and corner attributes:** Export creates one glTF mesh per collision part (`part_<N>`) in centimetres (`y` up) and splits each part's triangles into one primitive per collision material index. Each material gets a flat-coloured PBR material (`collision_material_<index>`) whose hues are spaced around the colour wheel by the golden ratio so adjacent material indices stay visually distinct, with its `MaterialInfo` fields (`attribute`, `attr`) stored in material `extras`. Triangle corners are unshared vertices carrying `_MATERIAL` (scalar `u16` float) and `_ATTRIBUTE` (two `u16` halves as `vec2` floats), while primitive `extras` preserve triangle order and `adjustParam` codes.
- **Stage layer tagging:** File stems ending in `_h<digits>` are tagged in root `extras` as `scroll collision` (movement and camera), and stems ending in `_e<digits>` as `effect collision` (projectiles, aiming, effects and surface material).
- **Automatic bounds and BVH rebuild on import:** `collision import` compares each part's triangles and material table against the original `.sbc` template. Unedited parts copy their original vertex and triangle slices unchanged; edited parts weld coincident vertex positions, recompute triangle normals where corners moved, update `vertex_index` / `triangle_index` offsets and rebuild the `NodeQuad` BVH tree and bounding volumes, reporting `<N> of <M> parts updated, BVH rebuilt`.

### `rObjCollision` (`.col`)

- **Shape-node mapping:** Object collisions store parametric collision primitives (`mShape` `0..=5`) attached to skeleton joints rather than triangle meshes. Export writes one empty glTF node (`node_<N>_geometry_<M>`) per geometry record with `node`, `node_id`, `geometry`, `shape`, `radius`, `offset0`, `offset1`, `extent` and `joints` in `extras`.
- **Transform baking on import:** Moving, rotating or scaling a shape node in a 3D editor transforms `offset0` and `offset1` by the node's world matrix and scales `extent` (per-axis) and `radius` (by the largest axis scale), validating that no mesh was attached and that every shape node from the template remains present.

### `rNavigationMesh` (`.nav`)

- **Walkable vs disconnected split:** Export validates every polygon vertex index, triangulates polygon fans and separates triangles by `mConnect` into two primitives (`nav_walkable` in green-teal and `nav_disconnected` in warm terracotta) sharing a position and smooth vertex-normal buffer. Hierarchy areas (`rAIPathBase`) become child nodes (`area_<id>_<name>`) with their attributes, parent/child links and index bounds in `extras`.
- **Sidecar and fast-path vs topology rebuild:** Beside the `.gltf` or `.glb`, export writes `<name>.ddon-navmesh.json` holding the SHA-256 hash, source path, layout and the full parsed `Mesh` (including wall proximity records, neighbour/off-mesh links, attributes and quad-tree metadata). On import:
  - When vertex counts and triangle index lists still match the template (or the sidecar), the fast path updates moved vertex positions in place, refreshes `node_infos` AABBs and updates `quad_tree.region` bounds while keeping original polygons, links and wall records intact.
  - When triangles are added, removed or re-indexed, import collects shared vertices or welds positions across primitives, regenerates `Node` records with normalised face normals and `mConnect` flags, resizes `walls`, rebuilds `node_infos` AABBs, clamps `rAIPathBase` node index ranges and trims stale node references from `quad_tree`.

## GUI mode

![`ddon-client-explorer-gui` displaying `scr/lb/lb000/collision/lb000_00_e00.sbc` in the **3D** pane with colour-coded collision geometry, `147 parts, 22021 triangles`, and collapsed **Parts (147)** and **Material Legend (7)** panels](../../images/features/collisions-and-navmeshes.png)

*`ddon-client-explorer-gui` inspecting `scr/lb/lb000/collision/lb000_00_e00.sbc` in **3D** **Shaded** mode with colour-coded collision parts, **Parts (147)** and **Material Legend (7)**. Click the image to zoom and pan.*

Selecting any `rCollision`, `rObjCollision` or `rNavigationMesh` entry in **Tree** switches focus to the **3D** pane ([The window](../reference/window.md#the-panes)):

- **`rCollision` (`.sbc`) in 3D:** Each part renders in a colour of its own. Clicking any triangle on the 3D mesh performs ray-triangle picking and displays `Picked: part #<P>, tri #<T>, mat #<M>, normal=(x,y,z)` above the viewport. When a mesh has multiple parts, the collapsible **Parts (<N>)** checklist provides **All** and **None** buttons plus colour-swatched **Part <N>** checkboxes to isolate individual parts. When collision materials exist, **Material Legend (<N>)** lists each material's colour swatch, `attr` hex code, `extra` `[u32; 4]` flags and triangle count.
- **`rObjCollision` (`.col`) in 3D:** Renders tessellated spheres, capsules and boxes for each shape record, with a collapsible **rObjCollision shapes (<S> across <N> nodes)** list providing per-node visibility checkboxes (**Node #<N> (<M> shapes)**).
- **`rNavigationMesh` (`.nav`) in 3D:** Displays the mesh summary (`rNavigationMesh '<name>': <V> vertices, <N> nodes, <A> areas`) alongside live **Walkable** and **Disconnected** checkboxes that filter the two polygon layers in real time.
- **Exporting, importing and staging edits:** The **3D** toolbar provides **Export glTF + Sidecar…**, **Export GLB + Sidecar…**, **Import glTF / GLB…** and **Save 3D Screenshot PNG…**. The right-click context menu on **Tree**, the **Export** menu and the command palette (`Ctrl+Shift+P`) also expose **Export glTF…** / **Export GLB…** / **Import glTF / GLB…** for collisions and **Export Navmesh glTF + Sidecar…** / **Export Navmesh GLB + Sidecar…** / **Import Navmesh glTF / GLB…** for navmeshes. Importing an edited glTF or GLB compiles the `.sbc`, `.col` or `.nav` bytes immediately and stages them in **Changes**, ready for **Save Mod…**, **Build Modded Archives…** or **Replace in Archive…** via the [edit buffer](../../reference/glossary.md#edit-buffer).

## CLI mode

```powershell
# Export and import an rCollision (.sbc) or rObjCollision (.col)
ddon-client-explorer collision export work\files\<archive>\<file>.sbc -o work\col\<name>.gltf
ddon-client-explorer collision import work\files\<archive>\<file>.sbc work\col\<name>.gltf -o work\new\<file>.sbc

# Export and import an rNavigationMesh (.nav) from disk or directly from client archives
ddon-client-explorer navmesh export scr\st0100\nav\st0100_00.nav --client "$env:DDON_CLIENT_DIR\rom" --glb -o work\nav\st0100_00.glb
ddon-client-explorer navmesh import work\nav\st0100_00.glb --sidecar work\nav\st0100_00.ddon-navmesh.json -o work\new\st0100_00.nav

# Pack and verify edited collision or navmesh files in a mod
ddon-client-explorer mod build work\mod --client "$env:DDON_CLIENT_DIR\rom" -o work\built
ddon-client-explorer mod check work\mod work\built --client "$env:DDON_CLIENT_DIR\rom"
```

- `collision export <file>` and `collision import <source> <document>` accept `--layout pc|ps4` and detect `.glb` vs `.gltf` from `-o`/`--out`.
- `navmesh export <input>` accepts `-c`/`--client [<folder>]`, `--archive`/`--arc <arc>`, `--layout pc|ps4`, `--glb` and `-o`/`--out`. Passing an archive entry path without a local file reads the `.nav` entry directly from the [client folder](../../reference/glossary.md#client-folder).
- `navmesh import <document>` reads `<document>.ddon-navmesh.json` automatically if present, or accepts `--sidecar <file>` and/or `--like <nav>` (also resolvable via `--client` and `--archive`), `--layout pc|ps4` and `-o`/`--out` (defaulting to `<document>.nav`), reporting `identical` or `changed`.
- **Building and checking mods:** When building a [mod](../../reference/glossary.md#mod), `mod build` and `mod check` accept edited collision glTF/GLB files (alongside their original template `base_sha256` in `mod.json`) or compiled `.sbc`, `.col` and `.nav` files, packing modified archives and verifying that built entries read back cleanly against the client.

## Limits and further reading

- `collision import` refuses `rCollision` meshes whose space-division mode uses `cGridCollision` (`space_division_type_parts == 2` or `space_division_type_triangle == 2`) and rejects glTF documents that omit or duplicate template parts, mix `extras.part` against `part_<N>` node names, or exceed `u16` per-part vertex/triangle limits (`65535`).
- `navmesh import` requires at least one of `--sidecar` or `--like`, rejects non-triangle primitives or out-of-range indices, and clears per-polygon neighbour links when topology is rebuilt rather than fast-path updated.
- Step-by-step walkthrough: [Export a camera, collision or navmesh to glTF](../how-to/export-camera-and-collision.md).
- Full flag list and GUI pane reference: [Commands](../reference/commands.md#3d-and-scenes) and [The window](../reference/window.md#the-panes).
- Format fields and binary structures: [`rCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rCollision/), [`rObjCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rObjCollision/) and [`rNavigationMesh`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rNavigationMesh/).
