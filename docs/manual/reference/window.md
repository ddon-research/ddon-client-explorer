# The window

`ddon-client-explorer-gui` is a window over a [client folder](../../reference/glossary.md#client-folder) or one [archive](../../reference/glossary.md#archive): a tree of the files on the left, and panes that show the selected file in each way that suits its kind. It reads the client and never writes into it; to change a file, use the [commands](commands.md).

## Opening a client

The top bar holds four buttons:

| Button | What it does |
| --- | --- |
| **Open client folder** | Picks a client folder and lists every archive's files. The first time, the explorer reads each archive's table; it keeps them in a cache file, so the next opening rereads only the archives that changed. |
| **Open archive** | Picks one `.arc` file and shows its files alone. |
| **Open translation** | Picks a translation table (a CSV of the game's Japanese text and its English), whose names then appear beside the game's own. |
| **Command palette** | Opens the palette (below). |

Started with `DDON_CLIENT_DIR` set, the window opens that folder at once. Beside the buttons, the window says what it has open: *No client open*, *Indexing* while it reads the tables, the folder's name, or why it could not open it.

## The status bar

At the bottom: the [client build](../../reference/glossary.md#client-build) the folder records (where it records none, a **Build name** field to type it in), the number of files and archives listed, the state of the cache, and *rescanning* while the explorer looks for archives a patch added.

## The tree

The **Tree** pane lists every file whose extension names a [class](../../reference/glossary.md#class) the explorer reads, by its path, in folders you open and close; the files of every other extension are counted. Four filters narrow it:

- **Class** and **Archive**: drop-downs of the classes and the archives listed;
- **Glob**: a path pattern, such as `**/*.mod` for every model;
- **Search**: a part of a file's path.

Every drop-down of the window opens on a search field: type any part of a choice, in any case, to keep the choices that hold it; the arrow keys move the highlight, Enter picks it and Escape closes the list. A list of any length scrolls without slowing the window.

Selecting a file reads its bytes once and shows it in the panes.

## Game objects

The **Objects** pane, beside the Tree, lists the client's game objects by their names in the game once a client is open, a tab per kind with its count. **Find** keeps the objects whose name, id or area holds what is typed. A kind whose objects have no name in the game, or whose files the explorer does not find yet, says why above its list.

| Kind | Named by | Its files |
| --- | --- | --- |
| **Stages** | the stage list's names, with each stage's area | its whole dependency tree, as [`stage deps`](commands.md) resolves it |
| **Items** | the item list's names | not found yet: no export follows an item |
| **NPCs** | the NPC ledger's names | not found yet: an NPC's looks are found by `npc export` alone |
| **Enemies** | the names of the enemies the enemy groups list | the resources the enemy's archive list names in its archive, as `enemy export` finds them |
| **Events** | their stage and number (`stNNNNevMMM`): no message names an event | the records of the event's archive |
| **Scenes**, **Screens** | their paths: the client has no name table for them | the file itself |

Choosing an object lists its files, each a button that opens it in the panes; a file missing says so.

Choosing a stage also draws it whole in the 3D pane: the files [`stage export`](commands.md) places, each read once and drawn at each of its places, in metres. Each layer has a box with the count of its places: **scenery**, **objects**, **object collision**, **scroll collision** and **effect collision**; a layer's files are read when it is first shown, and the view fills in as they arrive. **Layout** picks the one layout whose objects are drawn. A click on the view picks the place under it: the pane names it, with its layout record, and lists the files drawn there. The **completeness** line counts what the stage's tree resolves, and the list below it names each part missing or not applied. Selecting a file shows that file in the 3D pane instead; **Show the stage in 3D** shows the stage again.

## The panes

| Pane | Shown for | What it shows |
| --- | --- | --- |
| **Text** | every file | The file as its [document](../../reference/glossary.md#document) would be written, with **Copy text** to take it to the clipboard. |
| **2D** | a texture, a font or a screen (`rTexture`, `rGUIFont`, `rGUI`) | A texture's levels and layers, or a font's pages, over a checkerboard: **R**, **G**, **B** and **A** turn each channel on and off, **1:1** and **Fit** set the zoom, the wheel zooms and a drag pans. A font shows **Glyph boxes**; a screen (`rGUI`) is drawn at each frame of its default sequence, with a slider for the frame. |
| **3D** | a model or a collision (`rModel`, `rCollision`), or a stage chosen in the Objects pane | A model's or a collision's mesh, or a whole stage. A left drag turns it; a right drag, a middle drag or Shift+left drag pans; the wheel zooms toward the cursor; W, A, S, D fly forward, left, back and right and Q and E down and up, after a click on the view or while the right button is held, Shift faster and Ctrl slower; a double-click or F frames it again. The point looked at stays within the mesh's bounds grown by its radius on each side, so the view cannot lose it, and the view's tooltip lists the controls. **Frame all** fits it to the pane, **Wireframe** and **Normal shading** change how it is drawn, and each part can show in a colour of its own. A part that is not drawn says why. |
| **Sound** | a wave, a stream or a bank (`rSoundSourceMSADPCM`, `rSoundSourceOggVorbis`, `rSoundBank`) | A sound's waves, each with its rate, channels and length: **Play**, **Pause** and **Stop**, a slider for the position, and the waveform. |
| **Fields** | every file | The class's field table: each field's name, type, offset and width, as `fields` prints it. |
| **Hex** | every file | The file's bytes, a page at a time (**Previous page**, **Next page**). |
| **Dependencies** | every file | The resources the file names, one level at a time: open one to see what it names in turn. |

A tab shows only for the files it applies to; when a new selection hides the focused tab, the file's main tab takes the focus (3D for a mesh, 2D for a picture, Sound for a sound, Text otherwise). A pane that applies but cannot show the selected file says *Refused* and why.

## The command palette

**Ctrl+P** opens the palette over the tree's paths: type a part of a path and press Enter to select that file. **Ctrl+Shift+P** opens it over everything, the window's commands too (open a folder or an archive, rescan for archives a patch added). Escape closes it.
