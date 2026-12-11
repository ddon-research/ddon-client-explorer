Slots: none.

# Brief: plan-GUI-RESOLVE-1: a `.gui`'s textures, fonts, messages and included screens resolved across the client, with a completeness report (037 B88)

Role: implementer, plan-GUI-RESOLVE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user (2026-12-02) asked for a GUI element and a whole window rebuilt and exported. A `.gui` names its resources by path, and many live in other archives: gauge_exp's `hud00_ID` and `window_ID` are in `ui/gui_cmn`, its `ddo_font_vivi` and `ddo_font_jpn_win` in other archives (GUI-EXPORT-RESEARCH-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-export-research-1/report.md` §1). GUI-RENDER-1 and GUI-EXPORT-1 take this package's tree; nobody runs a script to find a screen's files.

## Update (the coordinator, 2026-12-05, at the start)

This brief predates the architecture cut (LIB-SPLIT-1/2, TEST-KIT-1, CLI-HIDE-1) and the window (GUI-0 to GUI-SOUND-1, explorer main ae038ee). Its rule (the loader's) stands; its paths and crate names do not. Work in **`D:/ddon-client-explorer-wt/model-vertex-1`** (`git switch -C gui-resolve-1 main`), find today's homes of the rGUI records, rGUIFont's pages and `resolve` with `rg` on main, and put the resolution in the library crate that owns dependency resolution, with the CLI and the window's Dependencies tab reading it. Time box 2.5 hours. Run `cargo clean` in the lane at the end.

## Order

After GUI-READ-1 (B87: the rGUI records, `TEXTURE`, `FONT`, `MESSAGE`, `GUIRESOURCE`, `GENERALRESOURCE` with their paths), FONT-READ-1 (B86: rGUIFont's page paths `<path>_%02d<suffix>.tex`) and RESOLVE-1 (B107: `ddon_client::deps`, `ddon_client_fs::resolve`, `Status` Resolved / Missing / NotApplied, `--strict`, `--strict-applied`; itself after TEXTURE-RESOLVE-1, B59, the client index keyed by path and by resource key). Nothing of it is on explorer main 1b85930: there is no client index, no `deps.rs`, no `resolve.rs` (checked 2026-12-02). If RESOLVE-1 has not merged, this package waits; it never builds a second resolver.

## Where you work

The core lane's kept worktree after RESOLVE-1 (`D:/ddon-client-explorer-wt/core-1`), on `git switch -c gui-resolve-1 main` from its root; or a new explorer worktree from main: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/gui-resolve-1 -b gui-resolve-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/gui-resolve-1` (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/gui-resolve-1/`. Never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never): the domain (`ddon-client`) takes bytes and reads no file; the index and the file system belong to `ddon-client-fs`; arguments to the CLI; comments state what the code is now. Gate: `cargo xtask check`, then conformance in release on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (`cargo test --release --locked -p ddon-cli --test conformance`).

## The rule (from the loader, `XFramework/rGUI.cpp` 720-800 and `sGUI.cpp` 106-130, 218-243; read only)

- `TEXTURE`: skipped when `pathOffset` is 0xffffffff; otherwise the path with its language token replaced (`getLanguageFilePath`, `LANGUAGE_SETTING0`) and then its platform token (`getPlatformFilePath`), looked up as already loaded (`MODE_NOLOAD`); failing that, the path as written is loaded (`MODE_BLOCKING`). `rtype` 0 is rTexture, 1 (`RTYPE_RENDERTARGET`) rRenderTargetTexture.
- `FONT`: the same two variants, rGUIFont; a font's children are its pages, `<path>_%02d<suffix>.tex` for `textureNum` pages (FONT-READ-1's accessor).
- `MESSAGE`: the language variant only (no platform step), rGUIMessage.
- `GUIRESOURCE`: the path as written, rGUI (an included screen: its own references are walked, a cycle is `Missing(Unreadable("cycle"))`).
- `GENERALRESOURCE`: the path as written under its own `dtiId` (B88's item omits it: add it).
- A token is a 3-character piece between `\ _ - .` (and digits, for the language); the language and platform names come from `nGUI::Language::getLanguageShortName` and `sGUI::getPlatformFilePath`'s table (`""`, `win`, `ps3`, `360`, `wii`, `one`, `ps4`): copy them as facts with the function cited. The language is an argument (`--language`, default the client's own); the platform follows the layout (`win` for PC, `ps4` for PS4).

## Do

1. **Measure first (the census):** a conformance test walks the 484 `.gui` under the PC rom (and every `.gui` entry of every archive through the index) and counts each reference by kind and outcome: own archive, another archive, loose only, missing (with the variant tried), render target; and how many references several archives hold with **different contents** (inflate and hash). Its counts are the test's expected values. Measured here, loose copies only (`research/gui-line-prep/scripts/holders.out.txt`): `ui\01_hud\hud00_ID` has two holders that differ (`launcher/ui/l_uGUITitle` d618010d…, `ui/gui_cmn` 9d577e58…), so the index's sorted-path fallback (TEXTURE-RESOLVE-1's T1) would give gauge_exp the launcher's copy; `ddo_font_jpn_win` has 8 equal holders, `ddo_font_vivi` 2 equal ones.
2. **The edges** (`ddon_client::deps`, RESOLVE-1's module): add `GuiTexture { id }`, `GuiFont { id }`, `FontPage { index }`, `GuiMessage { id }`, `GuiResource { id }`, `GuiGeneral { id, dti }` and `references` for rGUI and rGUIFont, pure, over GUI-READ-1's and FONT-READ-1's types; the path variants as a pure function with its case table.
3. **Which holder** (decision G1 below): the `.gui`'s own archive first, then the archives the caller names as loaded (`--loaded <archive>`, repeatable, in order: the `MODE_NOLOAD` route), then RESOLVE-1's fixed order. Every holder is named in the node, and a reference whose holders differ in content is a warning line naming them, whichever was taken.
4. **`gui deps <.gui | archive entry> [--client <rom>] [--loaded <arc>]… [--language <xxx>] [--strict] [--strict-applied]`:** the tree on stdout (JSON), RESOLVE-1's `missing` / `not-applied` / `completeness` lines on stderr, the same exit codes. Library entry `ddon_client_fs::resolve::gui_tree(…)` for GUI-RENDER-1 and GUI-EXPORT-1.
5. **Tests** (rstest tables, a fake folder of synthetic archives through the public entries): one row per kind (TEXTURE rtype 0, TEXTURE rtype 1, FONT with two pages, MESSAGE, GUIRESOURCE, GENERALRESOURCE with a known and an unknown dti); per variant (language token replaced, platform token replaced, both, none, a 3-letter token that names neither; a digit-bounded language token); per outcome (own archive, `--loaded`, fixed order, loose override, absent with its variants named, two holders that differ, a cycle through GUIRESOURCE, `pathOffset` 0xffffffff skipped); `--strict` and `--strict-applied` exit codes per outcome class.

## Canary (named files, a conformance test)

- `ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui` (in `ui/uGUIGaugeExp.arc`) with `--loaded ui/gui_cmn.arc`: every reference Resolved, `hud00_ID` and `window_ID` from `ui/gui_cmn.arc` (`hud00_ID` warned as having a differing holder in `launcher/ui/l_uGUITitle.arc`), `ddo_font_number03` and `ddo_font_rodan_mini` from the own archive with their `_00_ID_HQ` pages, `ddo_font_vivi` and `ddo_font_jpn_win` from `ui/gui_cmn.arc` with 2 and 9 pages.
- `launcher/ui/l_uGUITitle/ui/05_title/title_00.gui` (in `launcher/ui/l_uGUITitle.arc`): 8 TEXTURE and 2 FONT records, all in the own archive, 0 MESSAGE, 0 GUIRESOURCE (research §1). Note the game's `ui/uGUITitle/ui/05_title/title_00.gui` is a different file (21be7524… against 4ae004ff…).

## The coordinator's rulings (2026-12-02)

Admitted as proposed: G1 (own archive, then `--loaded` in the order given, then RESOLVE-1's fixed order, a warning whenever holders differ; no rule by path prefix) and G2 (an argument, default the token as written). The proposals as written:

- **G1, the holder.** The loader takes an already-loaded resource first, so which copy a screen gets depends on what the game has loaded, which no file states. Proposed: own archive, then `--loaded` in order, then the fixed order, with a differing-holder warning always; GUI-RENDER-1's canary passes `--loaded ui/gui_cmn.arc` (the research's reference render used gui_cmn's `hud00_ID`: `target/explorer-samples/gui-export/gauge-png/gui_cmn/`). No prefix rule (`launcher/` is not a candidate) without a source for it.
- **G2, the language default.** The PC client's `LANGUAGE_SETTING0`: an argument with the client's language as default, or `jpn` (the tokens on disk); proposed: the argument, default the token as written (no replacement), stated in the report.

## Files

`crates/ddon-client/src/deps.rs` (the GUI edges and references; a `deps/gui.rs` if it nears the 800-line pin), `crates/ddon-client-fs/src/resolve.rs` (the holder order, `gui_tree`), new `crates/ddon-cli/src/gui.rs` (or GUI-READ-1's, the `deps` subcommand), new `crates/ddon-cli/tests/gui_deps.rs`, new `crates/ddon-cli/tests/conformance/gui_deps.rs` and its `families!` line; the README's command row.

## Never

No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`. No second index or resolver beside RESOLVE-1's. No holder chosen by a path prefix or a name. No Python; no committed game file; no `unwrap`, no `#[cfg(test)]` in `src/`. No model call.

## Done

- The census's counts as the conformance test's expected values, with the differing-holder count.
- gauge_exp resolves every reference with `--client` and `--loaded ui/gui_cmn.arc` alone; title_00 resolves every reference from its own archive.
- `cargo xtask check` green, conformance in release green, and a handoff: the counts, the decisions taken, the tip.
