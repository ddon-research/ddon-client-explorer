# GUI-OBJECTS-1: the game-objects view beside the tree, a whole stage rendered

Sent to the MorphoServer session by message on 2026-12-07 (the user's GUI requests). Backlog B84,B2667,B2668,B2669.

B84 [low] GUI-AGGREGATE-VIEWS-1 (the user, 2026-12-02: "add a feature for later in the GUI where we let users select high-level aggregated visualizations for different objects like stages, npcs, enemies, items, etc. Though that's more for a later stage once individual files can be successfully viewed."): in the GUI, a view per object kind (a stage, an NPC, an enemy, an item, …) that gathers everything the client holds for it (models, motions, colours, layouts, text, parameters) through the same dependency resolution as the exports (B62, B81). After B39's single-file viewers work; scope drafted then. (deferred 2026-12-02, revalidation 036-4) (promoted 2026-12-05, revalidation 036-13: GUI-OBJECTS-1 is the GUI line's next package (GUI-PATHWAY-1 package 7, after 4 to 6, which merged), and the GUI is the user's current step after the cut; its c...)

B2667 GUI-NOTES-REMOVE-1 (the user, 2026-12-07: 'why is there a notes section? I don't remember asking for that feature'): remove the GUI's Notes pane (Pane::Notes, state.notes, its saved-layout key read leniently, its window.md row); it came from the coordinator's GUI-0 brief, not from the user. Folded into GUI-OBJECTS-1. Moves no count. Done: no Notes pane; old layouts open.

B2668 GUI-TABS-BY-CLASS-1 (the user, 2026-12-07: 2D and 3D tabs shown for sound-only files like sbkr is confusing): show a content tab only when it applies to the selected file's class, from one table tested row by row (sound: Sound/Text/Fields/Hex/Dependencies; texture or font: 2D; model or collision: 3D); focus falls back to the file's main tab. Folded into GUI-OBJECTS-1. Moves no count. Done: the table test; window.md says which files each tab appears for.

B2669 GUI-STAGE-VIEW-1 (the user, 2026-12-07: 'I can never just view the fully rendered stage'): the game-objects view's stage kind renders a whole stage in the 3D pane (scenery, placed objects, collision) from stage export's assembly in memory, with layer toggles, an area picker and object selection; incomplete stages show the completeness line. Folded into GUI-OBJECTS-1. Moves no count. Done: stage 113 and stage 200 render whole in the window.

