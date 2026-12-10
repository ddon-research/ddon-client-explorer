# Export and import a motion

This guide exports one or more motion lists (`rMotionList`, `.lmt`) as glTF animations on a model's skeleton, edits them in Blender, and builds the `.lmt` files back. What a motion list holds is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the `.lmt` file (extracted with `extract` as in [your first edit](../tutorials/first-edit.md#2-take-the-files-out-of-an-archive), or named by its archive path with `--client`) and the model it animates exported as glTF (`model export`, as in [Export a model to glTF](export-a-model.md)).

## 1. Export the motion list

```powershell
ddon-client-explorer motion export work\files\<archive>\<list>.lmt --model work\model\<name>.gltf -o work\motion\<name>.gltf
```

You can pass several `.lmt` files at once, pass `--client` (and optionally `--archive <arc>`) to read archive paths directly without extracting first, pick specific motion indices with `--motions 0,1,2`, or set how `root_motion` moves with `--root travel` (the default) or `--root in-place`. Passing `--model none` exports each joint number as its own node without a model skeleton.

Beside `<name>.gltf` (or `.glb`) and `<name>.bin`, the export writes a [sidecar](../../reference/glossary.md#sidecar), `<name>.ddon-motion.json`. Keep the sidecar: the import needs it. Each animation is named `<list>_<index>` (with a three-digit index), keyed at 30 frames per second (`1 / 30` seconds per frame). The explorer prints a `list` summary with the motion and track counts, any `unmatched` joint numbers the model lacks, and any `not-exported` motions.

## 2. Edit in Blender

Import `<name>.gltf` in Blender, edit the keyframes on the skeleton's bones or `root_motion`, and export it again as glTF over `<name>.gltf` (or under a new name beside the sidecar).

Added or moved keys must lie on the 30 frames-per-second grid (`1 / 30` seconds per frame); keys off that grid are refused on import.

## 3. Build the motion list again

```powershell
ddon-client-explorer motion import work\motion\<name>.gltf --sidecar work\motion\<name>.ddon-motion.json --out-dir work\new
```

For each list, `motion import` writes `<list>.lmt` into `work\new` (`identical` when unchanged, `changed` when edited) and reports every track's outcome:

- **kept:** the track's values did not change, so its stored keys are kept byte for byte;
- **re-encoded:** edited values within the track's existing key frames were encoded again;
- **relaid:** added, moved or removed keys, edits between keys, or a track split away from shared `D_MOTION` records were laid out afresh;
- **not-applied:** an edit could not be written (for example, in a motion whose sequence or keyframe records are shared via `D_SEQUENCE` or `D_KEYFRAME`), and the command exits 1.

## 4. Put it into an archive

To put an edited motion list into an archive with a check that it holds your edit, add `<name>.gltf` (with `--sidecar` if its name is not `<stem>.ddon-motion.json`) to a [mod's](../../reference/glossary.md#mod) [manifest](../../reference/glossary.md#manifest) (`mod init` / `mod add`) and run `mod build` and `mod check`, as [your first edit](../tutorials/first-edit.md#5-write-the-mods-manifest-and-build-the-archive) shows. `mod check` verifies that rotations lie within 0.5 degrees and translations within 0.01 cm of your glTF (`--rotation-tolerance` and `--translation-tolerance`). [The commands](../reference/commands.md#3d-and-scenes) list all options of `motion export` and `motion import`.
