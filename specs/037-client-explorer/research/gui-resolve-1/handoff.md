# GUI-RESOLVE-1 handoff (037 B88)

Explorer lane `D:/ddon-client-explorer-wt/model-vertex-1`, branch `gui-resolve-1` at e61035c (from main ae038ee); `cargo xtask check` exit 0.

## What it does

- `ddon_client::deps` reads rGUI and rGUIFont: edges `GuiTexture { id }`, `GuiFont { id }`, `FontPage { index }`, `GuiMessage { id }`, `GuiResource { id }`, `GuiGeneral { id, dti }` (`Edge::is_gui`); `TEXTURE` rtype 1 is an rRenderTargetTexture; a `pathOffset` of 0xffffffff is skipped; a path past the string pool is `ReferenceError::NoString`. The pure path variants are `language_path`, `platform_path`, `loaded_variant`, with `LANGUAGE_SHORT_NAMES` (`nGUI::Language::LANGUAGE_SHORT_NAME`, 22) and `PLATFORM_NAMES` (`sGUI::getPlatformFilePath`'s table) copied from the recorded bodies.
- `ddon_client::resolve::Resolver` (the one resolver; no second index) gains `loaded: Vec<String>` and `language: Option<String>`. Holder order (G1): own archive, then `loaded` in order, then sorted order. A screen's texture, font or message is looked for at its loaded variant first, then as written; an absence names the variant tried. Every screen edge reads in compared mode: `Origin::OwnArchive` gains `differing` (serde default, skipped when empty) like `Indexed`.
- `gui deps <path> [--archive] [--client] [--loaded]... [--language] [--json] [--strict | --strict-applied]` in `ddon-cli` (`src/gui.rs`), on stage deps' convention: everything on stdout (the `gui` line, the JSON tree with `--json`, `differing` lines, `missing`/`not-applied` lines, `completeness`), the same exit codes. `--language` is refused unless it is a short name. Language default (G2): the token as written.
- The window's Dependencies tab reads `Resolver::references`, so a `.gui` and a `.gfd` now list their references there with no change in `ddon-gui`. No separate `gui_tree` entry: `Resolver::tree` with `own`, `loaded` and `language` is the library entry for GUI-RENDER-1 and GUI-EXPORT-1.

## Counts (conformance, PC rom D:/DDON_02030004/nativePC/rom)

- Census (milestone row `every_screen_s_dependencies_resolve_through_the_index`, each screen with its own archive, no `--loaded`): 484 screens, 13,496 nodes below the roots, all found: texture own 913 / another archive 2,239 / render target 14; font own 107 / another 1,172; page own 377 / another 7,573; included screen own 253 / another 847; general own 1; message 0 (no screen names one with a path); 0 loose, 0 absent, 0 unreadable. 491 nodes have holders with different content.
- gauge_exp with `--loaded ui/gui_cmn.arc`: 20 resolved, 0 missing; hud00_ID and window_ID from gui_cmn, ddo_font_vivi (2 pages) and ddo_font_jpn_win (9 pages) from gui_cmn, ddo_font_number03 and ddo_font_rodan_mini (1 page each) from the own archive. Differing: hud00_ID and ddo_font_vivi_00_ID_HQ against launcher/ui/l_uGUITitle.arc.
- title_00 (launcher/ui/l_uGUITitle.arc): 8 textures, 2 fonts, 11 pages, all from its own archive; 6 nodes differ from other holders (title0/1_HQ_ID, word_ID_jpn, menu01_ID, hud00_ID, vivi page 0).
- Release: the two named rows and the census 67.5 s together.

## Left

- PS4 platform default (`ps4` from the layout) is untested against PS4 data; the CLI reads PC only.
