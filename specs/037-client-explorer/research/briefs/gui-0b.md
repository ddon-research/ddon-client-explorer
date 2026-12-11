Slots: none.

# Brief: plan-GUI-0b: GUI-0's rest: release timing, clipboard, translations, named splitters (037 B2244)

Role: implementer, plan-GUI-0b. Backlog B2244 (037). Size S. Time box: 1 hour 30. At 1 hour 15, commit and end with a handoff (`cut short: …`).

IDA: none.

## Why

GUI-0 (explorer 86d4a7b, receipt `specs/037-client-explorer/research/scripts/gui-0/receipt.md`) merged the window cut short. Its rest, in order:
1. **Measure the release build** on the client (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`): time to the first frame, from the index cache and cold, and the peak working set. Write them in the explorer's GUI docs page.
2. **The clipboard:** turn on eframe's clipboard feature and allow its BSL-1.0 crates in `deny.toml`, each with its reason. The coordinator ruled BSL-1.0 acceptable as a permissive licence. Add a Text-tab copy row.
3. **Translations:** load a GMD translation CSV when the user names one, so `Translation::text` shows. Use a path option or a picker through `platform.rs` only, with a test row on a synthetic CSV.
4. **Named splitters:** if egui_dock lets the splitters take an accessible name, give them one and turn kittest's own accessibility check back on. Otherwise say so in the handoff and keep the filtered row.

## Rules

- **The explorer lane:** `D:/ddon-client-explorer-wt/model-vertex-1`. Run `git switch -C gui-0b main` there (main is 86d4a7b). Push nothing.
- **Files:** `crates/ddon-gui/**`, `deny.toml`, `xtask/architecture/externals.tsv` and the GUI docs page.
- Follow the explorer's `AGENTS.md`. Commit no game bytes. Never write to the client folder.
- **Memory:** `CARGO_BUILD_JOBS=12`. Run `cargo clean` in the lane at the end.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test -p ddon-gui` | under 5 warm |
| `cargo xtask check` in the lane | about 700 |

## Done

- The handoff and receipt go under `specs/037-client-explorer/research/gui-0b/`, committed on your reconstructor worktree's branch. They give the four items by outcome and the measured numbers. Set `done = "B2244"` when all four are done or named.
