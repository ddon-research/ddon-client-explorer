# Models and materials

The explorer reads, inspects, previews and edits the client's 3D meshes (`rModel`, `.mod`), their material tables (`rMaterial`, `.mrl`), and their colour-set and part [montages](../../reference/glossary.md#montage) (`rDDOModelMontage`, `.dmt`). You can inspect models and edit `.mrl` materials live in `ddon-client-explorer-gui`, or export models with skeletons, materials, textures and presets to glTF 2.0 or GLB, edit them in Blender, and build binary `.mod` and `.mrl` files back for a [mod](../../reference/glossary.md#mod).

## At a glance

| Item | Details |
| --- | --- |
| Classes and extensions | [`rModel`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/model-and-mesh/rModel/) (`.mod`), [`rMaterial`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/texture-and-material/rMaterial/) (`.mrl`), [`rDDOModelMontage`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/model-and-mesh/rDDOModelMontage/) (`.dmt`) |
| Supported versions and layouts | `.mod` version `210` (`MOD\0`), `.mrl` version `34` (`MRL\0`), `.dmt` version `10` (`DMT\0`); `pc` (32-bit) and `ps4` (64-bit) [layouts](../../reference/glossary.md#layout) |
| Interchange format | glTF 2.0 (`.gltf` + `.bin`) or `.glb` with PNG textures and `<name>.ddon.json` [sidecar](../../reference/glossary.md#sidecar) |
| GUI mode | **3D** viewport (shading, wireframe, skeleton bones, parts, variants, status presets, glTF/GLB export and import into **Changes**), **Inspector** (live `.mrl` editing), and **Objects** (**Items**, **Equipment**, **NPCs**, **Enemies**) ([The window](../reference/window.md#the-panes)) |
| CLI mode | `model export`, `model import`, `render`, plus `mod build` and `mod check` ([Commands](../reference/commands.md#3d-and-scenes)) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rModel`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/mod/cm/m_cm01_00/m_cm01_00_00.mod.json), [`rMaterial`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/mod/cm/m_cm01_00/m_cm01_00_00.mrl.json), [`rDDOModelMontage`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/armor/aa200000_00/obj/aa/aa200000/model/aa200000_00.dmt.json).

## Parsing, resolution and round-trip rules

What assets feed into a glTF model export, and how do edited files return to the game? Solid arrows show inputs read during `model export` and `model import`; the dashed arrow shows the tolerance check run by `mod check`; node colours mark binary model, material and montage data (amber), `.mfx` shader input layouts (purple), explorer export and import steps (green), and glTF/Blender interchange files and tools (teal).

```mermaid
flowchart LR
  MOD[".mod mesh & skeleton"]:::data --> EXP["model export"]:::application
  MRL[".mrl materials"]:::data --> EXP
  DMT[".dmt montages"]:::data --> EXP
  MFX[".mfx input layouts"]:::foundation --> EXP
  EXP --> GLTF["glTF / GLB + PNGs + .ddon.json"]:::external
  GLTF --> BLD["Blender"]:::external
  BLD --> IMP["model import"]:::application
  MFX --> IMP
  IMP --> OUT["Rebuilt .mod"]:::data
  OUT -.->|"mod check (0.01 cm)"| GLTF
```

Every model stores a skeleton (`JOINT_INFO`, local and inverse matrices, and the 256-entry `mJointTable` mapping joint numbers to joint indices), parts (`PARTS_INFO`), material name table (`MATERIAL_NAME`), primitive headers (`PRIMITIVE_INFO`), bounding volumes, a raw vertex buffer, a `u16` index buffer, and optional recalculated-normal data (`rcn_data`).

- **Vertex streams and `index_base`:** A primitive's `inputlayout` handle indexes into the shader effect file (`.mfx`, by default `usershader/DDOShaderPackage.mfx` in the [client folder](../../reference/glossary.md#client-folder)) through its low 12 bits (`0xfff`). Its vertices begin `vertex_base` bytes and `vertex_ofs + index_base` vertices into the vertex buffer, reading `vertex_num` vertices of `vertex_stride` bytes; indices in the index buffer are offset by `vertex_ofs` when mapped per primitive.
- **Bones and quantised skinning:** Skinned models quantise stored positions inside `bounding_box` using `mQuantPosOffset` and `mQuantPosScale` (`offset + value * scale`). On export, the skin's inverse bind matrices divide out that scale so standard glTF viewers and Blender open the rig at true scale; on import, the quantisation scale is multiplied back. Skinning `Joint` indices map through `mJointTable` (two-weight `IASkinBridge2wt` layouts set bit `0x8000` on `IEF_U16` joint entries), and the final weighted joint takes the remainder of `1.0`.
- **Hidden primitives and buffer layout:** Primitives outside the default render pass (`nDraw::MODE_DEFAULT`), outside the first level of detail (`lod` bit 0), or marked `disp = false` keep their mesh in glTF without a scene node so viewers do not draw them, while `model import` restores them from the `.ddon.json` sidecar. When vertex and index counts are unchanged, buffers write back in place at their original offsets (`vertex_ofs`, `index_base`, gaps) for a byte-identical [round trip](../../reference/glossary.md#round-trip). When geometry counts change, `model import` lays buffers out sequentially (`vertex_ofs` 0, `index_base` 0) and recomputes bounding boxes and bounding spheres, unless `rcn_data` is present on the model.
- **Material and montage resolution:** With `--client`, `model export` resolves `.mod`, `.mrl`, `.dmt`, `.tex` and `.mfx` files from loose native files and [archives](../../reference/glossary.md#archive), searching `--arc` first and then the archive index in sorted path order. Render-target textures generated at run time are listed in the sidecar and skipped during missing-resource checks.

For binary format definitions, see [models, materials and textures](https://ddon-research.github.io/ddon-data-s2/explanation/resources/models-and-materials/), [character-edit palettes](https://ddon-research.github.io/ddon-data-s2/explanation/resources/character-edit-palettes/), and [erosion](https://ddon-research.github.io/ddon-data-s2/explanation/resources/erosion/) on the client data site.

## GUI mode

![3D pane showing wp300014.mod in Shaded mode with skeleton, camera, Material status, and glTF/GLB buttons](../../images/features/models-and-materials.png)

*The **3D** pane displaying `obj/wp/wp300/wp300014/model/wp300014.mod` (`2 primitives, 1914 triangles, 2 materials, 5 images`) in **Shaded** mode, with **Export glTF + Sidecar…**, **Export GLB + Sidecar…**, **Import glTF + Sidecar…**, **Save 3D Screenshot PNG…**, **Material status** (`Own`), **Show skeleton bones**, **Bone Hierarchy (2)**, shading/wireframe/axis-view toggles, **FOV** (`40°`), **Sensitivity**, and **Fly speed**. Click the image to zoom and pan in the lightbox (double-click to reset).*

### Opening and locating models and materials

In `ddon-client-explorer-gui`, locate an `rModel` (`.mod`) or `rMaterial` (`.mrl`) entry in the **Tree** (narrowing by **Class**, **Archive**, **Glob**, or **Search**), or assemble equipment, items, NPCs and enemies directly from the **Objects** tabs (**Items**, **Equipment**, **NPCs**, **Enemies**). Selecting a `.mod` entry opens the **3D** viewport; selecting a `.mrl` entry opens the material editor in **Inspector**.

### Visualisation and 3D viewport controls

- **Shading and visibility:** Switch between **Unlit**, **Lit**, **Shaded** and **Normals**, toggle **Wireframe**, toggle **Interior 2-sided** when single-sided materials are present, toggle **Show helper proxies** (revealing `TMaterialNull`, near-zero alpha and non-RGB write-mask primitives), and pick **Day** or **Night** lighting when lights exist under **Lit** or **Shaded**. Under **Shaded**, select the shading tier: **Standard** (baseline Blinn-Phong shading honouring blend, depth and cull states), **Technique-Mapped** (dedicated per-technique shaders with blend/depth/cull states, secondary UVs, terrain vertex-alpha blends, skin subsurface wrap lighting, foliage, water, sky and additive VFX), or **Native SPKG** (cached Naga-WGSL `.spkg` vertex and pixel programs resolved via `sShader2::calcShaderID`, falling back to **Technique-Mapped** on deferred or multi-target passes).
- **Skeleton, parts and presets:** Toggle **Show skeleton bones** and expand **Bone Hierarchy** to highlight individual joints (`#index`, `no`, parent, length and offset); toggle individual **Parts** when multiple part IDs exist; switch glTF `KHR_materials_variants` presets with **Variant**; and preview runtime presets via **Material status** (`Own`, `Erosion`, `Stone`, `Freeze`, `FireDamage`, `BloodStain`).
- **Camera and navigation:** Orbit with left-drag, fly-look with right-drag, pan with middle-drag, `Shift+middle-drag` or `Alt+left-drag`, zoom or adjust fly speed with the scroll wheel, and fly with `W A S D / Q E` (`Shift` 4× faster, `Ctrl` 0.25× slower). Use **Frame all** (`F` or double-click), **Orthographic** (`5`), axis views (**Top** `7`, **Front** `1`, **Right** `3`, with `Ctrl+` for **Back**, **Left** and **Bottom**), **FOV** (`20°–90°`), **Sensitivity**, **Invert Y** and **Fly speed** (`0.01x–100x` with **1x** reset).

### Live `.mrl` editing in Inspector

Selecting an `rMaterial` (`.mrl`), `rModel` (`.mod`), or stage preview opens shader diagnostics in the **Inspector** pane (`Alt+I` on models and stages shows each material's MFX technique, family, draw pass, blend/depth/cull state, resolved `.spkg` VS/PS indices and shader ID, active shading tier, and any fallback reason):

- **Material selector:** Pick any material entry (`#index class (hash)`) in the `.mrl` to view its pass, layer ID and flags.
- **Texture Table:** Edit non-`LUT` texture paths inline and press `Enter` or **Apply** to update the path and stage the `.mrl` edit; click **Jump ->** to open a referenced `.tex` directly.
- **Render States:** Inspect **Blend**, **Rasterizer / Cull** and **Depth / Stencil** summaries, and adjust **Blend Factor** with the colour picker or `0.0..=1.0` channel drag fields.
- **Texture Slots:** Reassign bound texture slots to entries from the **Texture Table** via drop-downs.
- **Scalar & Vector Parameters:** Adjust shader constant buffer floats, integer flags and RGBA colours live; changes push immediate patches to the **3D** viewport and commit to the [edit buffer](../../reference/glossary.md#edit-buffer) on release or **Apply**.
- **Function Switches** and **Samplers:** Expand read-only lists of shader switch and sampler states.

### Interactive export, import and Changes

Use **Export glTF + Sidecar…**, **Export GLB + Sidecar…**, **Import glTF + Sidecar…** and **Save 3D Screenshot PNG…** straight from the **3D** toolbar (or the **Export** menu). Importing an edited `.gltf` or `.glb` beside its `.ddon.json` sidecar—or applying `.mrl` edits in **Inspector**—stages the rebuilt binary in the in-memory [edit buffer](../../reference/glossary.md#edit-buffer) (marked `*` in **Tree**). Open **Changes** to inspect diffs, run **Validate**, **Undo** or **Redo**, and write output with **Save Mod…**, **Build Modded Archives…**, or the guarded **Replace in Archive…** modal.

## CLI mode

### Exporting and rendering (`model export` and `render`)

Export a model to glTF or GLB with full client resolution, optional montage colours, character-edit palettes, or runtime status overlays:

```powershell
ddon-client-explorer model export obj\pl\pl000\pl000.mod --client -o work\pl000.gltf
```

`model export` accepts these options:

| Flag | Purpose |
| --- | --- |
| `--effect <mfx>` | Override the shader effect file used for vertex input layouts (`DDOShaderPackage.mfx` by default) |
| `--mrl <mrl>` / `--tex-root <dir>` | Supply a specific material file or root directory for loose `.tex` lookups |
| `--client [<folder>]` / `--arc <archive>` | Resolve `.mod`, `.mrl`, `.dmt`, `.tex` and `.mfx` from the client folder (`DDON_CLIENT_DIR` when bare), checking `--arc` first |
| `--layout pc\|ps4` | Select the binary layout of the input `.mod` |
| `--montage <dmt>` / `--color <n>` / `--model-parts <n>` | Apply a `.dmt` montage's colour set (`--color` wraps past available sets, negative for none) and select a montage by `ModelParts` for `modelType` 9 |
| `--edit <edt>` / `--edit-part <part>` / `--palettes <arc>` / `--palette-variants` | Bake character-edit (`.edt`) colours onto `body` (default) or another part using `rom/character_edit_common.arc` (or `--palettes`), optionally writing every palette row as a glTF material variant |
| `--status <preset>` | Apply a `cDDMaterialCtrl` status preset (`own`, `erosion`, `stone`, `freeze`, `fire-damage`, `blood-stain`) over material constants |
| `--strict` / `--strict-applied` | Exit `1` on missing resources (excluding runtime render targets), or also on read resources not applied |
| `-o, --out <gltf\|glb>` | Write `.gltf` (with `.bin`) or single-file `.glb`, PNG textures, `<name>.ddon.json` sidecar, and a [completeness](../../reference/glossary.md#completeness) line |

To render a quick offscreen preview PNG of a `.mod`, `.gltf`, or `.glb` under a fitted camera and fixed key light:

```powershell
ddon-client-explorer render obj\pl\pl000\pl000.mod --client --size 1024 -o work\pl000.png
```

### Blender options and importing (`model import`)

When exporting from Blender back to `.gltf` or `.glb`, enable the three glTF exporter options that are off by default; otherwise `model import` refuses the document and names the missing attribute:

- **Attributes** (`export_attributes`) for custom vertex channels such as `_OCCLUSION` and `_TANGENT_W`
- **Tangents** (`export_tangents`) for `TANGENT` vectors
- **Include All Bone Influences** (`export_all_influences`) when vertices weight more than four joints (`JOINTS_1`, `WEIGHTS_1`)

Rebuild the binary `.mod` beside its sidecar:

```powershell
ddon-client-explorer model import work\pl000.gltf --sidecar work\pl000.ddon.json -o work\new\pl000.mod
```

The import prints `note` lines for any differences handled outside the document's values, such as hidden primitives preserved from the sidecar or buffers laid out afresh.

### Packaging and checking a mod (`mod build` and `mod check`)

Place the `.gltf` or `.glb` directly in a `mod.json` [manifest](../../reference/glossary.md#manifest) alongside its `--sidecar` via `mod add`, then run `mod build` and `mod check` (which verifies rebuilt model vertices within 0.01 cm of the source glTF).

## Limits and further reading

- **Vertex limit per primitive:** `model import` refuses any primitive with more than `65,535` vertices because `.mod` index buffers store `u16` indices.
- **Recalculated-normal models:** Models containing `rcn_data` refuse edits that alter vertex, index or primitive counts because `rcn_data` indexes triangles directly.
- **Further reading:** Follow [Export a model to glTF](../how-to/export-a-model.md) for a step-by-step Blender workflow, [Export an NPC or enemy to glTF](../how-to/export-an-npc-or-enemy.md) for multi-part character assembly, [Commands](../reference/commands.md#3d-and-scenes) for every CLI flag, and [The window](../reference/window.md#the-panes) for all mouse and keyboard shortcuts.
