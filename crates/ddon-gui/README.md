# ddon-gui

`ddon-client-explorer-gui`, the window over a Dragon's Dogma Online client folder or one
archive. It is built from this repository and not published.

```sh
cargo run --release --locked -p ddon-gui
```

## What it shows

- **The resource tree** of every archive's records, read from the archives' tables alone, with
  filters by class, archive, path glob and text. A client folder's index is kept in a cache
  file under the user's local application data
  (`ddon-client-explorer/index/<the folder's path>.idx`), and a later start reads it and checks
  the archives against it in the background. Each drop-down opens on a search field and
  draws only the rows in view.
- **Objects:** the client's stages, maps, quests, items, NPCs, dialogs, enemies, events, scenes
  and screens by their names in the game, searchable, each kind with the reason where it is
  not named or its files are not found; the chosen object's files open in the panes. A stage
  chosen is drawn whole in the 3D pane, as `stage export` places it: a toggle per layer, a
  layout picker, a click picking a place, and the completeness line with each part missing. A
  map chosen is drawn whole in the 2D pane: its tiles, a floor picker, and its spots as marks
  named by their messages, each showing its record and file.
- **Text:** the selected record as a JSON document, its values named from the client's own
  files, and a shader package's programs as HLSL. **Copy text** puts the document on the
  clipboard.
- **2D:** a texture (rTexture) decoded to RGBA, with a picker for its mip level and its array
  layer or cube face; a GUI font (rGUIFont) as its pages, each found by the path the font
  names, with its glyphs' boxes drawn over the page. The image sits over an alpha
  checkerboard. The wheel zooms, a drag pans, and **Fit** and **1:1** set the zoom. It is
  filtered nearest or linear, and the R, G, B and A toggles take a channel out (alpha shows
  as opaque). A format the library does not decode, a version kept as bytes or a page the
  client does not hold shows its reason.
- **3D:** a model (rModel) exported to glTF in memory, its material file and textures found
  through the client's routes and its vertices read through the client's effect file
  (`usershader/DDOShaderPackage.mfx`); or a collision mesh (rCollision), each part in a colour
  of its own. The window's graphics device draws it under a fixed key light. A left drag turns the
  camera about the mesh, a right, middle or Shift+left drag pans, the wheel zooms toward the
  cursor, W, A, S, D, Q and E fly it (Shift faster, Ctrl slower) within a box around the mesh,
  a double-click, F or **Frame all** frames it again, **Wireframe** draws
  its triangles' edges alone and **Normal shading** colours each surface by its normal. A
  model the library does not read, a client with no effect file or a mesh with nothing to
  draw shows its reason.
- **Fields:** the record's class, its fields with their offsets and widths.
- **Hex:** its decoded bytes, 4 KiB a page.
- **Dependencies:** the resources it names, each found through the client's routes, one level
  at a time.

The command palette (Ctrl+Shift+P) launches the window's actions, each with its keys and the
reason it does not apply where it does not, the game objects by their names (`＠`) and the
tree's paths; `>` lists the actions alone, and the items run lately come first. Copying a
command puts the command line that acts on the selection on the clipboard.

## Opening

- `DDON_CLIENT_DIR` names a client folder (its `nativePC` folder or the `rom` folder inside)
  opened at start.
- **Open client folder** and **Open archive** pick one; a folder or an `.arc` file dropped on
  the window opens too.
- **Open translation** picks a translation's CSV (columns `MsgJp`, `MsgEn`, `GmdPath`,
  `ArcPath` and `ReadIndex`). Each name the Text tab takes from a message file then carries the
  translation's Japanese and English text of that message, and the status bar names the file
  and its message count, or why it did not read.

The window reads the client and never writes to its folder.

## Start

The release build on the Windows client 02030004 (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`,
317,558 records shown), measured 2026-12-05 on a Ryzen 9 9950X3D:

| Start | First frame | Tree shown | Peak working set |
|---|---|---|---|
| No index cache: every archive's table read, the cache written | 49 ms | 61.8 s | 1,593 MiB |
| From the index cache, then its check of the archives | 2 ms | 4.3 to 5.1 s | 454 to 456 MiB |

The first frame comes before the index: the tree's pane shows the indexing until it is ready.
The binary writes both times to the standard error (`first frame: … ms`, `tree shown: … ms`).
