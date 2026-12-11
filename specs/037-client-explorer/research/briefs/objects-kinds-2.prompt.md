# OBJECTS-KINDS-2: quests, named events, GUI screens and dialogs in the Objects pane

Queued for MorphoServer after GUI-PALETTE-1 (2026-12-07). Backlog B2691.

B2691 OBJECTS-KINDS-2 (the user, 2026-12-07: 'what about GUIs, dialogs, quests? And events are definitely named in some GMD file'): the Objects pane adds Quests (ddon_client::names already has quest_names), names Events from the GMD message file that names them (find it in the client and the reconstruction, never guess), names GUI screens and lists dialogs (NPC talk and conversation resources) by their game names where a GMD names them, each kind resolving its files like stages; a kind or entry with no name keeps its reason. Files: ddon-client names, ddon-gui objects pane, window.md. Moves no 037 count. Done: each kind listed by game name; tests; screenshots.

Added 2026-12-07 (the user: "And what about the 2D maps?"): Maps as a kind, drawn in the 2D pane: the map image (a GUI texture the map setting or the map screen names), floors (rGUIMapSetting .gmp shapes) with a picker, spots (rMapSpotData .msd, rMapSpotStageList, rFieldMapData) as named markers; unresolved parts listed with their reason; screenshots of a field map and a town or dungeon with floors.
