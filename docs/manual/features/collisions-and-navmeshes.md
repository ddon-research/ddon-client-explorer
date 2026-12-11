# Collisions and navigation meshes

`ddon-client-explorer` reads, exports, edits, rebuilds and visualises the client's three spatial boundary formats: collision meshes ([`rCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rCollision/), `.sbc`), object collisions ([`rObjCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rObjCollision/), `.col`) and navigation meshes ([`rNavigationMesh`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rNavigationMesh/), `.nav`). Unedited files round-trip byte for byte, while edited glTF or GLB geometry automatically updates part bounds, surface normals and spatial trees on import.

## At a glance

| Format | Extension | glTF representation | Round-trip & rebuild | Window controls |
| --- | --- | --- | --- | --- |
| `rCollision` | `.sbc` | One mesh per part (`part_<N>`), flat-coloured primitive per material, `_MATERIAL` and `_ATTRIBUTE` corner attributes | Byte-identical if unedited; rebuilds vertex welding, triangle normals, bounds and [`NodeQuad`](https://ddon-research.github.io/ddon-data-s2/reference/data-classes/collision-and-physics/cBVHCollision.NodeQuad/) BVH trees on change | **3D** triangle picking, **Parts**, **Material Legend**, **Export glTF/GLB…**, **Import glTF / GLB…** |
| `rObjCollision` | `.col` | Empty node per shape record (`node_<N>_geometry_<M>`) with shape kind, radius, offsets, extent and joints in `extras` | Updates shape parameters and node transforms back into `.col` records | **3D** tessellated spheres/capsules/boxes, `rObjCollision` node toggles, **Export glTF/GLB…**, **Import glTF / GLB…** |
| `rNavigationMesh` | `.nav` | Shared-vertex mesh split into walkable (`mConnect == true`) and disconnected primitives, area nodes, plus `.ddon-navmesh.json` [sidecar](../../reference/glossary.md#sidecar) | Byte-identical on fast path; welds edited triangles into polygon nodes and updates AABBs and quad-tree bounds | **3D** polygon preview, **Walkable** / **Disconnected** toggles, **Export Navmesh glTF/GLB…**, **Import Navmesh glTF / GLB…** |

## Parsing, resolution and round-trip rules

Each reader and writer accepts both `pc` (32-bit) and `ps4` (64-bit) [layouts](../../reference/glossary.md#layout) and checks structural limits before writing binary buffers back.

```mermaid
flowchart LR
  SRC["Client .sbc / .col / .nav"]:::data -->|export| GLTF["glTF 2.0 / GLB + extras or sidecar"]:::external
  GLTF -->|edit geometry| EDIT["3D editor (Blender)"]:::application
  EDIT -->|import unchanged| KEEP["Byte-identical original"]:::foundation
  EDIT -->|import modified| REBUILD["Rebuilt bounds, normals & BVH / quad tree"]:::framework

  classDef foundation fill:#ede9fe,stroke:#6d28d9,color:#1e1b4b
  classDef framework fill:#dbeafe,stroke:#1d4ed8,color:#0c1a3d
  classDef application fill:#dcfce7,stroke:#15803d,color:#052e16
  classDef external fill:#f1f5f9,stroke:#64748b,color:#0f172a
  classDef data fill:#fef3c7,stroke:#b45309,color:#451a03
```

The diagram answers how edited collision and navigation geometry returns to binary format; arrows show the conversion path from client files through glTF editing to import verification.

### `rCollision` (`.sbc`)

- **Per-material primitives and corner attributes:** Export creates one glTF mesh per collision part (`part_<N>`) in centimetres (`y` up) and splits each part's triangles into one primitive per collision material index. Each material gets a flat-coloured PBR material (`collision_material_<index>`) whose hues are spaced around the colour wheel by the golden ratio so adjacent material indices stay visually distinct, with its `MaterialInfo` fields (`attribute`, `attr`) stored in material `extras`. Triangle corners are unshared vertices carrying `_MATERIAL` (scalar `u16` float) and `_ATTRIBUTE` (two `u16` halves as `vec2` floats), while primitive `extras` preserve triangle order and `adjustParam` codes.
- **Stage layer tagging:** File stems ending in `_h<digits>` are tagged in root `extras` as `scroll collision` (movement and camera), and stems ending in `_e<digits>` as `effect collision` (projectiles, aiming, effects and surface material).
- **Automatic bounds and BVH rebuild on import:** `collision import` compares each part's triangles and material table against the original `.sbc` template. Unedited parts copy their original vertex and triangle slices unchanged; edited parts weld coincident vertex positions, recompute triangle normals where corners moved, update `vertex_index` / `triangle_index` offsets and rebuild the `NodeQuad` BVH tree and bounding volumes via `rebuild_bvh`, reporting `<N> of <M> parts updated, BVH rebuilt`.

### `rObjCollision` (`.col`)

- **Shape-node mapping:** Object collisions store parametric collision primitives (`mShape` `0..=5`) attached to skeleton joints rather than triangle meshes. Export writes one empty glTF node (`node_<N>_geometry_<M>`) per geometry record with `node`, `node_id`, `geometry`, `shape`, `radius`, `offset0`, `offset1`, `extent` and `joints` in `extras`.
- **Transform baking on import:** Moving, rotating or scaling a shape node in a 3D editor transforms `offset0` and `offset1` by the node's world matrix and scales `extent` (per-axis) and `radius` (by the largest axis scale), validating that no mesh was attached and that every shape node from the template remains present.

### `rNavigationMesh` (`.nav`)

- **Walkable vs disconnected split:** Export validates every polygon vertex index, triangulates polygon fans and separates triangles by `mConnect` into two primitives (`nav_walkable` in green-teal and `nav_disconnected` in warm terracotta) sharing a position and smooth vertex-normal buffer. Hierarchy areas (`rAIPathBase`) become child nodes (`area_<id>_<name>`) with their attributes, parent/child links and index bounds in `extras`.
- **Sidecar and fast-path vs topology rebuild:** Beside the `.gltf` or `.glb`, export writes `<name>.ddon-navmesh.json` holding the SHA-256 hash, source path, layout and the full parsed `Mesh` (including wall proximity records, neighbour/off-mesh links, attributes and quad-tree metadata). On import:
  - When vertex counts and triangle index lists still match the template (or the sidecar), the fast path updates moved vertex positions in place, refreshes `node_infos` AABBs and updates `quad_tree.region` bounds while keeping original polygons, links and wall records intact.
  - When triangles are added, removed or re-indexed, import collects shared vertices or welds positions across primitives, regenerates `Node` records with normalised face normals and `mConnect` flags, resizes `walls`, rebuilds `node_infos` AABBs, clamps `rAIPathBase` node index ranges and trims stale node references from `quad_tree`.

## Exporting, importing and editing

### Command line

```powershell
# Export and import an rCollision (.sbc) or rObjCollision (.col)
ddon-client-explorer collision export work\files\<archive>\<file>.sbc -o work\col\<name>.gltf
ddon-client-explorer collision import work\files\<archive>\<file>.sbc work\col\<name>.gltf -o work\new\<file>.sbc

# Export and import an rNavigationMesh (.nav) from disk or directly from client archives
ddon-client-explorer navmesh export scr\st0100\nav\st0100_00.nav --client "$env:DDON_CLIENT_DIR\rom" --glb -o work\nav\st0100_00.glb
ddon-client-explorer navmesh import work\nav\st0100_00.glb --sidecar work\nav\st0100_00.ddon-navmesh.json -o work\new\st0100_00.nav
```

- `collision export <sbc|col>` and `collision import <sbc|col> <gltf|glb>` accept `--layout pc|ps4` and detect `.glb` vs `.gltf` from `-o`/`--out`. When building a [mod](../../reference/glossary.md#mod), `mod build` and `mod check` accept collision glTF/GLB files directly alongside their original template hash.
- `navmesh export <nav>` accepts `-c`/`--client [<folder>]`, `--archive`/`--arc <arc>`, `--layout pc|ps4`, `--glb` and `-o`/`--out`. Passing an archive path without a local file reads the `.nav` entry directly from the [client folder](../../reference/glossary.md#client-folder).
- `navmesh import <gltf|glb>` reads `<document>.ddon-navmesh.json` automatically if present, or accepts `--sidecar <file>` and/or `--like <nav>` (also resolvable via `--client` and `--archive`). Output defaults to `<document>.nav` and reports `identical` or `changed`.

### In the window

- **Tree context menu and Export/Import menus:** Selecting an `rCollision`, `rObjCollision` or `rNavigationMesh` entry enables **Export glTF…** / **Export GLB…** / **Import glTF / GLB…** (for collisions) and **Export Navmesh glTF + Sidecar…** / **Export Navmesh GLB + Sidecar…** / **Import Navmesh glTF / GLB…** (for navmeshes) in the right-click context menu, the **Export** menu, the command palette (`Ctrl+Shift+P`) and the **3D** pane toolbar.
- **Staging into the edit buffer:** Importing an edited glTF/GLB in the window compiles the `.sbc`, `.col` or `.nav` bytes immediately and stages them in **Changes**, ready for **Save Mod…**, **Build Modded Archives…** or **Replace in Archive…**.

## Visualisation, playback and inspection

Selecting any of the three classes in **Tree** switches focus to the **3D** pane ([The window](../reference/window.md#the-panes)):

- **`rCollision` (`.sbc`) in 3D:** Clicking any triangle on the 3D mesh performs ray-triangle picking and displays `Picked: part #<P>, tri #<T>, mat #<M>, normal=(x,y,z)` above the viewport. When a mesh has multiple parts, a collapsible **Parts (<N>)** checklist provides **All** and **None** buttons plus colour-swatched **Part <N>** checkboxes to isolate individual parts. When collision materials exist, **Material Legend (<N>)** lists each material's colour swatch, `attr` hex code, `extra` `[u32; 4]` flags and triangle count.
- **`rObjCollision` (`.col`) in 3D:** Renders tessellated spheres, capsules and boxes for each shape record, with a collapsible **rObjCollision shapes (<S> across <N> nodes)** list providing per-node visibility checkboxes (**Node #<N> (<M> shapes)**).
- **`rNavigationMesh` (`.nav`) in 3D:** Displays the mesh summary (`rNavigationMesh '<name>': <V> vertices, <N> nodes, <A> areas`) alongside live **Walkable** and **Disconnected** checkboxes that filter the two polygon layers in real time.

## Limits and further reading

- `collision import` refuses `rCollision` meshes whose space-division mode uses `cGridCollision` (`space_division_type_parts == 2` or `space_division_type_triangle == 2`) and rejects glTF documents that omit or duplicate template parts, mix `extras.part` against `part_<N>` node names, or exceed `u16` per-part vertex/triangle limits (`65535`).
- `navmesh import` requires at least one of `--sidecar` or `--like`, rejects non-triangle primitives or out-of-range indices, and clears per-polygon neighbour links when topology is rebuilt rather than fast-path updated.
- Step-by-step walkthrough: [Export a camera, collision or navmesh to glTF](../how-to/export-camera-and-collision.md).
- Full flag list and GUI pane reference: [Commands](../reference/commands.md#3d-and-scenes) and [The window](../reference/window.md#the-panes).
- Format fields and binary structures: [`rCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rCollision/), [`rObjCollision`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/collision-and-physics/rObjCollision/) and [`rNavigationMesh`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rNavigationMesh/).
