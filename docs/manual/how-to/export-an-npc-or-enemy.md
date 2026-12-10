# Export an NPC or enemy to glTF

This guide exports a complete non-player character look (`npc export`) or enemy (`enemy export`) directly from the [client folder](../../reference/glossary.md#client-folder) as a combined glTF scene together with individual per-model folders for re-import. What the underlying [classes](../../reference/glossary.md#class) hold is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the client folder named in `DDON_CLIENT_DIR` (or passed with `--client <dir>`).

## 1. Export an NPC

```powershell
ddon-client-explorer npc export 5 --look 0 --out work\npc\n0005
```

`npc export` looks up the NPC in the NPC ledger, resolves humanoid looks (`n<id>_<look>.ned`) or enemy-backed models (`mUnitType = 3`) along with every armour, weapon, hair and beard model, montage colour sets and edit palettes, and writes:

- one folder per part (`<out>/<part>/<part>.gltf` with its textures and `.ddon.json` [sidecar](../../reference/glossary.md#sidecar)), so each part can be edited and imported back with `model import` ([Export a model to glTF](export-a-model.md));
- `<out>/n<id>_<look>.gltf`, the assembled character on the body's skeleton with hide words applied and weapons attached at their offset joints.

The output lists each part drawn, each inferred rule, any resource missing or not applied (the face shape is reported not applied), and the closing [completeness](../../reference/glossary.md#completeness) line.

## 2. Export an enemy

```powershell
ddon-client-explorer enemy export 0x010100 --montage 0 --out work\enemy\em010100
```

`<id>` accepts `0x010100`, `em010100` or decimal. `enemy export` resolves the enemy's `EM%06X` archive list, its model, montage bit table, spawn status changes and motion lists, and writes:

- the enemy's model in its own folder with its `.ddon.json` sidecar;
- `<out>/em<id>.gltf` beside its `.ddon-motion.json` sidecar, with visible parts for the chosen spawn `--montage`, optional `--erosion active` root scaling, and every motion list baked as animations.

Pass `--strict` on either command to exit 1 if any non-run-time resource is missing, or `--strict-applied` to also exit 1 on resources not applied. In [the window's Objects pane](../reference/window.md#game-objects), the **NPCs** and **Enemies** tabs let you switch looks, spawn montages or **Erosion** (`Idle` / `Active`), preview in 3D, and run **Export NPC glTF…** or **Export Enemy glTF…**. [The commands](../reference/commands.md#3d-and-scenes) lists all options.
