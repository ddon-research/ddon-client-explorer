# ddon-client-explorer: agent guide

A Rust workspace for the Dragon's Dogma Online client's files (`README.md`). These rules bind
every agent; `CLAUDE.md` imports this file.

## Commands

- `cargo xtask fmt | lint | test | deny | coverage | check`. `check` is the whole gate (`lint`,
  `deny`, `coverage`) and is what CI runs; a change is done when it passes.
- Direct Cargo calls use `--locked`. The tools: `cargo install --locked cargo-deny
  cargo-llvm-cov typos-cli`.

## Rust

- The newest stable release (`rust-toolchain.toml`), edition 2024, no `rust-version`.
- Clippy at `-D warnings` with the workspace's lints (`Cargo.toml`). An exception is
  `#[expect(lint, reason = "…")]` at the site, never `#[allow]`; a style lint whose fix makes
  the code worse may be allowed in `[workspace.lints.clippy]` with a one-line reason.
- No `unsafe` (`unsafe_code = "forbid"`). No `unwrap`, no `panic!`; `expect` only in tests.
- A binary format's widths are converted with `try_from` or a reasoned `#[expect]` on a cast;
  an offset of zero is valid, and an absent one is `None`.
- Libraries return typed errors (`thiserror`). Diagnostics go to stderr, data to stdout.
- A collection a crate returns is ordered (`BTreeMap`, a sorted `Vec`); a `HashMap` stays a
  private lookup.
- A group of values that travels together is a struct named for what it is; a `bool` passed as
  a literal is a two-variant enum.
- No `.rs` file over 800 lines (`cargo xtask lint`): split by concept, never by position.
- **Use libraries:** formats, hashes, compression, ciphers and textbook algorithms come from
  maintained crates. Name the crate, its version and licence in the commit; `deny.toml` holds
  the licences an MIT project may ship.

## Tests

- **Behaviour, not structure:** a test drives a public entry (a crate's API, the CLI's `run`)
  and checks its outcome, never a private helper or a call order.
- **Unit over integration:** the environment, the file system and processes come in through an
  argument or a fake (`ClientFolder::resolve`, the CLI's `Context`). An integration test is kept
  for what needs the real thing, such as the binary's exit codes, one per behaviour.
- **Case tables:** each behaviour is an `rstest` table, one named row per input class and
  boundary (empty, one, many; zero, the maximum, off by one; absent, malformed, refused).
- **Deterministic and fast:** no wall clock, no sleeps, no shared paths or process environment
  between tests; a test runs in well under a second.
- **No game file is committed.** Tests write synthetic files with the schema. Conformance tests
  read the client folder `DDON_CLIENT_DIR` names and report `unavailable` without it, never
  passed.

## Evidence

- A file's layout comes from a source that says so (the client's code, its debug information,
  a documented format), cited where the type is defined; never guessed from a sample.
- A round trip is checked byte for byte. A check that did not run is `unavailable`, never
  passed.

## Shell tools

- Windows first: every check runs in Git Bash or PowerShell with no WSL.
- Search with `rg`, list files with `fd`; limit output inside the tool rather than with pipes.
- Commits are signed. Never commit game files, extracted output or credentials.
