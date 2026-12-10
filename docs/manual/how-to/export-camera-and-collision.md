# Export a camera or collision to glTF

This guide exports camera lists (`rCameraList`, `.lcm`) to animated glTF cameras and brings edited cuts back, and exports collision meshes (`rCollision`, `.sbc`) or object collisions (`rObjCollision`, `.col`) to glTF for inspection. What each [class](../../reference/glossary.md#class) holds is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the `.lcm`, `.sbc` or `.col` file taken out of its [archive](../../reference/glossary.md#archive) (`extract`, as in [your first edit](../tutorials/first-edit.md#2-take-the-files-out-of-an-archive)).

## 1. Export and import a camera list

```powershell
ddon-client-explorer camera export work\files\<archive>\<list>.lcm --out work\cam\<name>.gltf
```

Each cut becomes a perspective camera on an eye node turned at every frame (30 frames per second) to look at a target node with the list's up vector, in an animation named `<list>_<slot>`; the field of view per frame goes in the animation's `extras` (`yfov`, radians). Beside `<name>.gltf` (or `.glb`), the export writes a [sidecar](../../reference/glossary.md#sidecar) `<name>.ddon-camera.json`.

After editing the eye, target or `yfov` curves, build the `.lcm` file back:

```powershell
ddon-client-explorer camera import work\cam\<name>.gltf --sidecar work\cam\<name>.ddon-camera.json --out-dir work\new
```

Each track reports `kept` (byte-identical), `re-encoded` or `not-applied`. To place an edited camera list into an archive and check it within tolerance (0.5 degrees rotation, 0.01 cm translation), list `<name>.gltf` in a [mod's](../../reference/glossary.md#mod) manifest and run `mod build` and `mod check` ([your first edit](../tutorials/first-edit.md#5-write-the-mods-manifest-and-build-the-archive)).

## 2. Export and import a collision file

```powershell
ddon-client-explorer collision export work\files\<archive>\<file>.sbc --out work\col\<name>.gltf
ddon-client-explorer collision import work\files\<archive>\<file>.sbc work\col\<name>.gltf -o work\new\<file>.sbc
```

For `.sbc` meshes, each part is a glTF mesh with one flat-coloured primitive per collision material in centimetres (`y` up); `_h` meshes are tagged as scroll collision and `_e` meshes as effect collision, and triangle corners carry `_MATERIAL` and `_ATTRIBUTE` vertex attributes with `adjustParam` codes in primitive `extras`. `collision import` keeps unedited files byte-identical and rebuilds bounds and `NodeQuad` BVH trees when geometry changes. For `.col` files, each geometry record becomes a node with its shape kind, radius, offsets, extent and joints in `extras`.

In [the window's 3D pane](../reference/window.md#the-panes), selecting `.lcm`, `.sbc` or `.col` files previews camera cuts, triangle picking and collision shapes, and offers **Export glTF + Sidecar…**, **Export GLB + Sidecar…** and **Import Collision glTF / GLB…**. [The commands](../reference/commands.md#models-scenes-and-animation) lists all options.
