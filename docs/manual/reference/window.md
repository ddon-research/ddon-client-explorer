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
| **Maps** | the stage list's name of a stage that shows the map (its stage info's other map's name, else its model's file name), with its stages; a land's maps by the land's name | the map's setting (`rGUIMapSetting`), each floor's tiles (`rTexture`, `rFieldMapData`) and its stages' spots (`rMapSpotData`), each archive found by its name's tag in the archive lists (`ala\NN`) and each resource by its `RES_ID_` name |
| **Quests** | the quest names' messages | the records of the quest's archives (`quest\qNNNNNNNN`) |
| **Items** | the item list's names | not found yet: no export follows an item |
| **NPCs** | the NPC ledger's names | not found yet: an NPC's looks are found by `npc export` alone |
| **Dialogs** | the NPC ledger's name of the NPC whose talk messages (`ui\00_message\npc\base\nNNNN`) they are | the records of the archives that hold the NPC's talk messages |
| **Enemies** | the names of the enemies the enemy groups list | the resources the enemy's archive list names in its archive, as `enemy export` finds them |
| **Events** | their stage and number (`stNNNNevMMM`): no message names an event; an event's message file (`ui\00_message\event\stNNNN\evMMM`) holds its lines, and no other message file has a key for one | the records of the event's archive |
| **Scenes**, **Screens** | their paths: no message names a screen, and the client has no name table for a scene | the file itself |

Each name is the message a key of the client's own message files (GMD) gives the object: a stage's is `ui/gui_cmn/ui/00_message/common/stage_list.gmd`'s message for its stage, a land's `ui/gui_cmn/ui/00_message/common/land_name.gmd`'s `LAND_NAME_<land>`, a map's spot or point `ui/gui_cmn/ui/00_message/common/spot_name.gmd`'s `SPOT_NAME_<mMessId>`, a quest's message 0 of its own `quest/qNNNNNNNN/ui/00_message/quest_info/qNNNNNNNN_00.gmd`, and an NPC's or a dialog's `npc/npc_common/ui/00_message/npc/npc_name.gmd`'s message for the NPC ledger's `mNameId`. No key of any message file carries an event's stage and number or a screen's id: an event's own message file holds its lines by index alone, and a screen's title key is set by its screen's code, so those kinds keep their reasons.

Choosing an object lists its files, each a button that opens it in the panes; a file missing says so.

Choosing a stage also draws it whole in the 3D pane: the files [`stage export`](commands.md) places, each read once and drawn at each of its places, in metres. Each layer has a box with the count of its places: **scenery**, **objects**, **object collision**, **scroll collision** and **effect collision**; a layer's files are read when it is first shown, and the view fills in as they arrive. The view first frames the stage's ground, its scroll collision (read at once, shown or not), rather than the far water and sky around it; **Frame all** frames it again. An image larger than 1024 pixels a side is halved until it fits, and an image several files use is put on the graphics device once. **Layout** picks the one layout whose objects are drawn. A click on the view picks the place under it: the pane names it, with its layout record, and lists the files drawn there. The **completeness** line counts what the stage's tree resolves, and the list below it names each part missing or not applied. Selecting a file shows that file in the 3D pane instead; **Show the stage in 3D** shows the stage again.

Choosing a map draws it whole in the 2D pane, as the game's map screen lays it out: each tile of the floor shown at its place, and each spot and point as a mark at its world position on the map, named by its message. **Floor** picks the floor where the map has several; a spot that names a floor shows on that floor alone. **1:1** and **Fit** set the zoom, the wheel zooms and a drag pans. Hovering a mark shows its name and its record; a click picks it, and the pane names it, shows its record and a button that opens its file. The line beside the zoom counts the marks on the floor, and **parts not found** lists each tile, spot file or setting the archive lists do not name, with why. Selecting a file shows that file in the 2D pane instead; **Show the map in 2D** in the Objects pane shows the map again.

## The panes

| Pane | Shown for | What it shows |
| --- | --- | --- |
| **Text** | every file | The file as its [document](../../reference/glossary.md#document) would be written, with **Copy text** to take it to the clipboard. |
| **2D** | a texture, a font or a screen (`rTexture`, `rGUIFont`, `rGUI`), or a map chosen in the Objects pane | A texture's levels and layers, or a font's pages, over a checkerboard: **R**, **G**, **B** and **A** turn each channel on and off, **1:1** and **Fit** set the zoom, the wheel zooms and a drag pans. A font shows **Glyph boxes**; a screen (`rGUI`) is drawn at each frame of its default sequence, with a slider for the frame. |
| **3D** | a model or a collision (`rModel`, `rCollision`), or a stage chosen in the Objects pane | A model's or a collision's mesh, or a whole stage. A left drag turns it; a right drag, a middle drag or Shift+left drag pans; the wheel zooms toward the cursor; W, A, S, D fly forward, left, back and right and Q and E down and up, after a click on the view or while the right button is held, Shift faster and Ctrl slower; a double-click or F frames it again. The point looked at stays within the mesh's bounds grown by its radius on each side, so the view cannot lose it, and the view's tooltip lists the controls. **Frame all** fits it to the pane, **Wireframe** and **Normal shading** change how it is drawn, and each part can show in a colour of its own. A part that is not drawn says why, and a mesh the graphics device has no memory for says *Refused* and why, in place of the view. |
| **Sound** | a wave, a stream or a bank (`rSoundSourceMSADPCM`, `rSoundSourceOggVorbis`, `rSoundBank`) | A sound's waves, each with its rate, channels and length: **Play**, **Pause** and **Stop**, a slider for the position, and the waveform. |
| **Fields** | every file | The class's field table: each field's name, type, offset and width, as `fields` prints it. |
| **Hex** | every file | The file's bytes, a page at a time (**Previous page**, **Next page**). |
| **Dependencies** | every file | The resources the file names, one level at a time: open one to see what it names in turn. |

A tab shows only for the files it applies to; when a new selection hides the focused tab, the file's main tab takes the focus (3D for a mesh, 2D for a picture, Sound for a sound, Text otherwise). A pane that applies but cannot show the selected file says *Refused* and why.

## The command palette

**Ctrl+Shift+P**, or the **Command palette** button, opens the palette: a launcher of the window's actions, the game objects and the tree's paths. Type a part of a name, in any case; the arrow keys move the highlight, Enter runs it, a click runs a line, and Escape closes the palette. The items run most recently come first, then those whose name begins with what is typed, then the shorter names. Opening another client forgets its objects and paths among the recent; the actions stay.

A query's first character narrows the list:

| Query | Lists |
| --- | --- |
| `>` and a name | the actions alone |
| `＠` (or `@`) and a name | the game objects alone, by their kind and the name the Objects pane gives them |
| anything else | the actions, the game objects and the tree's paths |

Running an object chooses it in the Objects pane, as a click there does; running a path selects that file. The tree keeps its own **Search** (Ctrl+F) for paths.

An action that does not apply to the selection is listed greyed, with the reason below it, and does not run, from the palette or from its keys.

| Action | Keys | Does not apply when |
| --- | --- | --- |
| **Open client folder** | Ctrl+O | |
| **Open archive** | Ctrl+Shift+O | |
| **Open translation** | | |
| **Rescan the client folder** | F5 | no client is open, or one archive is |
| **Clear filters** | | no filter is set |
| **Find a path in the tree** | Ctrl+F | no client is open; it shows the Tree and puts the cursor in its **Search** |
| **Show Tree**, **Show Objects**, **Show Text**, **Show 2D**, **Show 3D**, **Show Sound**, **Show Fields**, **Show Hex**, **Show Dependencies** | Alt+1 to Alt+9, in that order | a content pane with no file selected, or one that does not show the file's kind (the 3D pane shows a stage shown too) |
| **Show the stage in 3D** | | no stage is chosen |
| **Copy text** | Ctrl+Shift+C | no file is selected, or its text is not read yet (the Text pane reads it) |
| **Copy command: fields** | | no file is selected |
| **Copy command: gui deps** | | the file selected is not a screen (`rGUI`) |
| **Copy command: stage deps**, **stage export** | | no stage is chosen in the Objects pane |
| **Copy command: enemy export** | | no enemy is chosen |
| **Copy command: npc export** | | no NPC is chosen |

A **Copy command** action puts the [command](commands.md) that acts on the selection on the clipboard, to run in a terminal: `fields` with the selected file's class, `gui deps` with its path and archive, `stage deps` and `stage export` with the chosen stage's number, `enemy export` and `npc export` with the chosen object's id. Each but `fields` reads the client folder (`--client` names its `rom` folder), so with one archive open it does not apply; an export writes into a folder named for the object (`--out stage7`).
