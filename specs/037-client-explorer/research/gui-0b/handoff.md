# GUI-0b handoff (037 B2244, plan-GUI-0b)

Explorer branch `gui-0b` in `D:/ddon-client-explorer-wt/model-vertex-1`, from main 86d4a7b: one commit, 6bb0731. `git merge-tree --write-tree main HEAD` is clean (main has not moved). Nothing pushed; the lane is cleaned (`cargo clean`, 69.4 GiB). Moves none of 037's counts.

## The four items

1. **Release start, measured** (`crates/ddon-gui/README.md`, the window's new docs page). The binary writes `first frame: N ms` and `tree shown: N ms (records; cache state)` to stderr. Measured with `specs/037-client-explorer/research/scripts/gui-0b/start.sh` (the release exe, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`, `LOCALAPPDATA` pointed at a scratch folder so the user's cache stays untouched; peak working set read 20 s after the tree shows, so the background rescan is included):

   | Start | First frame | Tree shown | Peak working set |
   |---|---|---|---|
   | No index cache (317,558 records indexed, 26 MiB cache written) | 49 ms | 61.8 s | 1,593 MiB |
   | From the index cache, two runs | 2 ms | 5.1 s, 4.3 s | 454 MiB, 456 MiB |

   The cold start is about twice GUI-0's debug index build (31.2 s), possibly because the OS file cache was cold. Its 1.6 GB peak is worth a look in a later package. Neither is gated.
2. **Clipboard.** eframe's `clipboard` feature is on (workspace `Cargo.toml`, one word). It brings arboard 3.7.0. `deny.toml` allows `BSL-1.0` with its reason (clipboard-win, error-code), and `image` gains `arboard` as a wrapper (arboard's image-data). The Text tab has a **Copy text** button. `drawn::the_text_tab_copies_its_text` checks that the frame's output carries `OutputCommand::CopyText` with the shown document.
3. **Translations.** The menu's **Open translation** sends `Request::OpenTranslation`. `platform.rs` picks a `.csv` through rfd and sends `Translating::read` through `Opener::translate`. `State.translating` (None / Loaded / Refused) is given to `content::text`, which passes it to the `Enricher`. A new translation drops the text shown and any text a worker is still making (a separate `text_ask` generation, so a pending read of the selection survives), and the text is asked for again. The status bar names the file and its message count, or why it was refused.
   - **A GUI-0 bug fixed along the way:** `Records::file` looked enricher paths up with `holders_of_path`, so a message file in an archive (`ui/gui_cmn/ui/00_message/common/stage_list.gmd`) never resolved and the Text tab named nothing from the client. It now uses `dti::type_id_of` + `ArchiveIndex::find_file`.
   - Rows: `translation::a_translation_names_the_text_s_messages`, with 4 cases on a synthetic client (stage list in `base.arc`, stage names in `ui/gui_cmn.arc`, a synthetic CSV): no translation, loaded before the text, loaded after it, and a CSV without its columns (refused). `drawn::the_status_bar_names_the_translation`, plus the menu row `a_translation`.
4. **Named splitters: not possible in egui_dock 0.23.** Its separator (`widgets/dock_area/show/separator.rs:226,344`) sets `WidgetInfo::new(Role::Splitter)` with no label. `AccessibilityTranslations` names only the close, add, close-all, collapse, expand and expand-window buttons. The splitters' ids are internal, so the window cannot label them afterwards. kittest's stock check stays off, and `every_input_widget_has_a_name` stays filtered. The fix belongs upstream (a label on the separator's `WidgetInfo`).

## Gates

| Gate | Result |
|---|---|
| `cargo test --locked -p ddon-gui` | 62 window rows pass, 0.37 s built (55 before; +4 translation cases, copy, status, menu row) |
| `cargo clippy -p ddon-gui --all-targets -D warnings`, `cargo fmt --check`, `cargo deny check` | clean; deny: advisories, bans, licences, sources ok |
| `cargo xtask check` (on 6bb0731) | exit 0 in 1,619 s: lint 364, doc 808, deny 2, coverage 385; ddon-gui 80.3%, workspace 87.7% |
