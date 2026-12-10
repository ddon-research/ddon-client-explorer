# Export a model to glTF

This guide writes one of the game's models as a glTF document that Blender and other 3D programs open, with its skeleton, materials and textures, and brings an edited model back. What a model file holds is explained on the client data site's [models, materials and textures](https://ddon-research.github.io/ddon-data-s2/explanation/resources/models-and-materials/) page.

You need the model's `.mod` file taken out of its archive (`extract`, as in [your first edit](../tutorials/first-edit.md#2-take-the-files-out-of-an-archive)), and the client folder named in `DDON_CLIENT_DIR`.

## 1. Export the model

```powershell
ddon-client-explorer model export work\files\<archive>\<entry>.mod --client --out work\model\<name>.gltf
```

With `--client`, the explorer finds what the model needs through the client's own archives: its materials, its textures, its effect file and its colour sets. It prints each resource it could not find or apply, then a [completeness](../../reference/glossary.md#completeness) line. Add `--strict` to stop when a resource is missing.

Beside the `.gltf` (or single-file `.glb` when `--out` ends with `.glb`) the export writes its textures as PNG and a [sidecar](../../reference/glossary.md#sidecar), `<name>.ddon.json`, with what glTF has no place for. Keep the sidecar: the import needs it. Pass `--color <n>` and `--model-parts <n>` to select a montage colour set, `--edit <edt>` (with `--edit-part <part>`, `--palettes <arc>` and `--palette-variants`) to bake character-edit palette colours onto body, hair or beard materials, or `--status <preset>` (`erosion`, `stone`, `freeze`, `fire-damage`, `blood-stain`) to apply status overlay constants and maps.

A whole character or enemy as the game draws it is one command: `npc export <id>` and `enemy export <id>` write each of its models in a folder of its own and one scene that puts them together ([Export an NPC or enemy to glTF](export-an-npc-or-enemy.md)). A whole stage is `stage export <number>`. In [the window](../../manual/reference/window.md#the-panes), **Export glTF + Sidecar…**, **Export GLB + Sidecar…** and **Import glTF + Sidecar…** run the same conversion interactively. [The commands](../reference/commands.md#models-scenes-and-animation) lists all options.

## 2. Edit in Blender

Import the `.gltf` (File, Import, glTF 2.0) and make your change. When you export it again as glTF, turn on three options that are off by default, or the import refuses the document and names the option:

- **Attributes** (`export_attributes`);
- **Tangents** (`export_tangents`);
- **Include All Bone Influences** (`export_all_influences`).

Export it over your document, or under a new name beside the sidecar.

## 3. Build the model again

```powershell
ddon-client-explorer model import work\model\<name>.gltf --sidecar work\model\<name>.ddon.json --out work\new\<entry>.mod
```

Where you changed nothing, the model comes back byte for byte. The import prints a `note` line for each thing it changed beyond your document's values, such as a primitive Blender left out, which it keeps from the sidecar.

To put the model into an archive with a check that it holds your edit, name the `.gltf` as the `document` of a [mod's](../../reference/glossary.md#mod) manifest and run `mod build` and `mod check`, as [your first edit](../tutorials/first-edit.md#5-write-the-mods-manifest-and-build-the-archive) shows. `mod check` exports the built model again and reports how far each vertex lies from yours.
