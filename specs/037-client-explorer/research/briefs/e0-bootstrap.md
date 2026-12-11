Slots: none.

# Brief: plan-E0-BOOTSTRAP: the client explorer's bootstrap (037 B1)

Role: implementer, plan-E0-BOOTSTRAP. The work is in two **other repositories**: `D:/ddon-client-explorer` (empty, `main` has no commit, `origin` https://github.com/ddon-research/ddon-client-explorer.git) and `D:/ddon-extractor` (Java, AGPL-3.0). Your own reconstructor worktree holds only the receipt, on branch `037-e0-bootstrap`. Backlog 037 B1. Time box: 2.5 hours. At 2 hours, commit, write the receipt (`cut short: <what is left>` if needed) and end. **Push nothing** to either repository: the first push waits for the user's yes.

## Why

The user, 2026-11-28: start E0 of spec 037 now, and "since it will also be a new Rust project take the best practices and clean project setup we have established from here". The scope: `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md 'The repository and its licence'`, `… 'The CLI's modes and crates'`, `… 'The phases'` (E0's row) and `… "The user's answers (2026-11-28)"`. The user's answers override the draft: **MIT only** (not dual), the public ARCC key is carried (E1, not now), the build stays pure Rust (zlib-bitexact-rs at E1).

## Do

1. **The workspace** in `D:/ddon-client-explorer`, from the scope's crate list: `ddon-schema`, `ddon-container`, `ddon-explorer` (library), `ddon-cli` (binary `ddon-client-explorer` or the scope's name), each with a minimal public API and one outcome test so the gates run on something real; no game logic yet (E1+). `ddon-gui` is later: no crate now.
2. **Carry over this repository's established setup**, adapted, never copied blindly; take what is generic and good, leave what is about DWARF, the corpus, trains or Claude Code orchestration. Read the sources here and decide per item:
   - `rust-toolchain.toml` (stable channel, components), edition 2024, no `rust-version`;
   - `Cargo.toml`'s `[workspace.lints]` (rust and clippy, with their reasons), `[workspace.package]`, profiles; `clippy.toml`; `.cargo/config.toml` where it applies on Windows;
   - `deny.toml` (cargo-deny: licences for an MIT project, advisories, bans, sources);
   - formatting (`rustfmt` settings if any), `typos` config, `.gitattributes`, `.gitignore`, `.editorconfig` if present;
   - an `xtask` with the small command set worth having at this size (`lint`, `fmt`, `test`, `check`, `coverage` at 80% lines, `deny`), modelled on `xtask/`, not its corpus or orchestration commands;
   - the file-size pin (800 lines per `.rs`), `forbid(unsafe_code)` on the library crates, typed errors (`thiserror`) in libraries, ordered collections in returned APIs, diagnostics to stderr and data to stdout;
   - the test rules (AGENTS.md's Tests: outcome tests through public entries, `rstest` case tables, deterministic, fast, unit over integration, no game file committed, conformance tests read a client folder named by an environment variable and skip as `unavailable` without it);
   - an `AGENTS.md` (and `CLAUDE.md` importing it) holding only the generic rules that fit this project (Rust, tests, evidence, the libraries rule, shell tools), short; no reconstructor orchestration.
3. **CI** (`.github/workflows/ci.yml`): `windows-latest` with MSVC as the main job (fmt, clippy `-D warnings`, tests, cargo-deny), plus one `x86_64-pc-windows-gnu` build job; pinned actions by major version; caching. It does not run here; check it locally where you can (`actionlint` if it is in `target/tools/bin` of this repository).
4. **Licence and README:** `LICENSE` (MIT; the copyright holder as in the reconstructor's `LICENSE-MIT`), `license = "MIT"` in the workspace; a README in SaintCoinach's shape (what it is, the crates, the CLI's planned modes, building on Windows, the data it needs, the licence), saying plainly what works today (only the skeleton).
5. **ddon-extractor's relicensing** to MIT, in `D:/ddon-extractor`: it has the user's own staged and unpushed work (`develop`, ahead 8, staged `.claude/skills/…`), which you **preserve**: never stage, unstage, stash, reset or commit any of it. Replace `LICENSE` with MIT (same holder), update the licence named in `pom.xml`/`build.gradle` and the README if they name AGPL, and commit only those paths with `git commit -o -- <paths>`, signed. List `git status -sb` before and after in the receipt to show the user's work is untouched.
6. **Gates** in `D:/ddon-client-explorer`: `cargo build --locked`, `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --check`, `cargo deny check`, the xtask's `check`; all pass on Windows without WSL. Commit on `main` there, signed (`%G?` reads `G`), in a few logical commits.

## Done

- Both repositories' commits exist, signed, unpushed; the explorer's gates pass; the extractor's other work is untouched.
- `specs/037-client-explorer/research/e0-bootstrap/receipt.md` on `037-e0-bootstrap`: the tips, the gates' commands and results, a table of what was carried over from this repository and what was left out (and why), the extractor's before/after status, and the push commands for the coordinator to run after the user's yes.
- Structure: each crate's purpose in one line in the README; no file over 800 lines.
