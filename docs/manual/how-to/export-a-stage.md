# Export and import a stage

This guide exports a whole stage from the client's [archives](../../reference/glossary.md#archive) as one glTF scene, moves placed objects or edits models in Blender, and imports the stage back as a [mod](../../reference/glossary.md#mod). What a stage and its [classes](../../reference/glossary.md#class) hold is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the [client folder](../../reference/glossary.md#client-folder) named in `DDON_CLIENT_DIR` (or passed with `--client <dir>`).

## 1. Export the stage

Find the stage's number (`mStageNo`) in [the window's Objects pane](../reference/window.md#game-objects) or inspect its dependencies with `stage deps <number>`. Then export the stage:

```powershell
ddon-client-explorer stage export <number> --out work\stage\st<NNNN>
```

The explorer writes `st<NNNN>.gltf`, a [sidecar](../../reference/glossary.md#sidecar) `st<NNNN>.ddon-stage.json`, and each model and collision file in its own subfolder under `--out` (each model with its `.ddon.json` sidecar and PNG textures). The scene places up to five layers under root nodes scaled from centimetres to metres (`0.01`): `st<NNNN> scenery`, `st<NNNN> objects`, `st<NNNN> object collision`, `st<NNNN> scroll collision` and `st<NNNN> effect collision`.

The output prints each `drawn` file, each `layer` count, any `not-applied` lines (including parts layouts whose run-time group offset is not applied in the scene), separate counts of auxiliary non-geometry entries (collision/sound/effect/physics records), and the [completeness](../../reference/glossary.md#completeness) line. Add `--strict` or `--strict-applied` to exit 1 when resources are missing or not applied. Multi-sector stages also discover sibling sector archives (`st<NNNN>_<XX>.arc`) and extract stage lights for 3D preview.

## 2. Edit placements or models in Blender

Open `work\stage\st<NNNN>\st<NNNN>.gltf` in Blender.

- **Move, turn or scale placed objects:** transform instance nodes under `st<NNNN> objects` and export the scene over `st<NNNN>.gltf` with **Custom Properties** turned on, so each node keeps its `extras.file` and `extras.id`. Adding or deleting object nodes, placing the same record twice, or moving objects in a parts layout (listed under `not-applied` on export) is refused on import.
- **Edit a scenery, object or collision file:** do not overwrite a model or collision mesh by exporting the whole scene. Instead, select that model's or collision's objects in Blender and export **Selected Objects** (for models, with **Attributes**, **Tangents** and **Include All Bone Influences**, as in [Export a model to glTF](export-a-model.md#2-edit-in-blender)) directly over that file's own `.gltf` in its subfolder under `--out`.

## 3. Import the stage as a mod

```powershell
ddon-client-explorer stage import work\stage\st<NNNN>\st<NNNN>.gltf --client "$env:DDON_CLIENT_DIR\rom" --client-build 02030004 -o work\mod
```

Pass your [client build](../../reference/glossary.md#client-build) with `--client-build` (shown in the window's status bar). `stage import` reads `st<NNNN>.ddon-stage.json` beside the scene, checks that the client's entries still match the hashes recorded at export, writes JSON [documents](../../reference/glossary.md#document) for layouts with moved, turned or scaled objects (leaving unchanged layouts out of the mod), copies any edited scenery, object or collision files with their sidecars, and writes `mod.json` into `work\mod`.

## 4. Build and check the archives

```powershell
ddon-client-explorer mod build work\mod --client "$env:DDON_CLIENT_DIR\rom" -o work\built
ddon-client-explorer mod check work\mod work\built --client "$env:DDON_CLIENT_DIR\rom"
```

`mod build` writes the changed archives into `work\built`, and `mod check` verifies every edited entry and confirms every unchanged entry matches the client's byte for byte. You can also inspect a stage, edit picked object placements live, export a stage scene, and stage edits with **Export Stage glTF…** and **Import Stage glTF…** in [the window's Objects pane](../reference/window.md#game-objects). [The commands](../reference/commands.md#3d-and-scenes) list all options of `stage deps`, `stage export`, `stage import` and `stage events`.
