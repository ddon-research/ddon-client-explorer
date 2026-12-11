# The user manual

This part is for players and modders who want to look at Dragon's Dogma Online's files, change them, and put the changes back into the game. It assumes no programming: you need a terminal for the command line, and the program you edit with (Blender for models, an image editor for textures, an audio editor for sounds, a text editor for documents).

## What the explorer does for you

The game keeps nearly all its files inside [archives](../reference/glossary.md#archive) in its [client folder](../reference/glossary.md#client-folder). The explorer takes a file out of its archive and writes it in a form your program opens: a model as glTF, a texture as PNG, a sound as WAV or FLAC, and every other kind of file as a [document](../reference/glossary.md#document), a JSON or YAML text file with each value under its name. When you have edited it, the explorer writes the file back in the game's own form and builds new archives from it.

The figure shows that round, from the client's files to a [mod](../reference/glossary.md#mod) that has been checked against them. Each arrow is one command; the dashed arrow is the comparison `mod check` makes with the client's own files.

![From the client's files to a checked mod](../diagrams/manual-workflow.svg)

The explorer never writes into your client folder on its own. Every command writes new archives into an output folder you name, and [the window](reference/window.md) stages edits in memory for `Save Mod…` or `Build Modded Archives…` unless you explicitly confirm `Replace in Archive…`.

## What it promises

Every file the explorer reads, it can write back to exactly the same bytes. So a file you export and import without changing anything comes back identical, and a file you change differs only where you changed it. `mod check` proves this for each mod: it compares every entry you did not name with the client's, byte for byte.

## The parts of this manual

- **Tutorial:** [Your first edit](tutorials/first-edit.md) takes you from an installed client to a changed value inside the game's archives.
- **Features:** [All features](features/index.md) covers each part of the client and explorer in depth: archives, tables and game text, models, textures, fonts, motions and cameras, collisions and navmeshes, stages, 2D maps, NPCs, enemies and items, sound and music playback, GUI screens, visual effects, events and dialogue graphs, shaders, and mod safety.
- **How-to guides:** [export a model to glTF](how-to/export-a-model.md), [export and import a texture](how-to/export-a-texture.md), [export and import a font](how-to/export-a-font.md), [export and import a motion](how-to/export-a-motion.md), [export a camera, collision or navmesh to glTF](how-to/export-camera-and-collision.md), [export and import a stage](how-to/export-a-stage.md), [export an NPC or enemy to glTF](how-to/export-an-npc-or-enemy.md), [replace a sound](how-to/replace-a-sound.md), [inspect and render a GUI screen](how-to/inspect-and-render-a-screen.md), [inspect and translate shaders](how-to/inspect-and-translate-shaders.md), and [check which classes can be edited](how-to/check-editable-classes.md).
- **Reference:** [the commands](reference/commands.md) and [the window](reference/window.md).

What a file of a given kind holds, and what its values mean in the game, is explained on the [client data site](https://ddon-research.github.io/ddon-data-s2/); its [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) list every kind of file.
