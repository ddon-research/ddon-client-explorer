# ddon-client-explorer: agent guide

A Rust workspace for the Dragon's Dogma Online client's files (`README.md`). These rules bind
every agent; `CLAUDE.md` imports this file.

## Commands

- `cargo xtask fmt | lint | test | doc | public-api [--check] | deny | coverage | conformance |
  check | release-check | clean-stale [--days N] [--dry-run]`.
- **Publishing:** the library crates without `publish = false` publish to crates.io.
  `cargo xtask release-check` (minutes, not part of `check`) runs `doc`, judges each
  package's files, runs `cargo publish --dry-run` of them all in dependency order, and builds
  them with their `rust-version` and with `-Z direct-minimal-versions`. A dependency on a crate
  that does not publish, or a dev-dependency back on a crate that depends on this one, is a
  path alone with no `version`, so the package leaves it out.
- **A change's gate** is `cargo xtask check` and `cargo xtask conformance <the families it
  touched>`; a change is done when both pass. During inner-loop iteration, `cargo xtask check
  --changed [<ref>]` (or `-p <crate>`) scopes clippy, coverage, and optional schema/manifest
  checks to the crates and manifests touched before running the full unfiltered `cargo xtask
  check` at spec end.
  - `check` is what CI runs: `schemas --check`, `hakari`, `lint`, `deny` and `coverage`. It runs no test
    that reads the client folder, whatever `DDON_CLIENT_DIR` says (`coverage` and `test` take
    the variable out of their run, so the client suite reports `unavailable`). It prints each
    step's time and names the step that fails. `doc` is not part of it: the API documentation
    and the public API snapshots are checked by `release-check` and the milestone run.
  - `coverage` runs the tests and the doc tests once, instrumented. CI's runner has no GPU, so
    CI runs `coverage --no-gpu`: the drawing tests its software adapter crashes on
    (`xtask::check::DRAWING_TESTS`) are skipped by name and the run prints
    `unavailable: the drawing tests need a GPU (N skipped)`; a local `check` runs them all.
  - `conformance <filter>...` runs the conformance rows its filters name, in a debug build,
    with `DDON_CLIENT_DIR` naming the client folder. A filter is a family (a module of a
    crate's `tests/conformance`, run in every crate whose suite has it: the resource classes'
    rows in `ddon-schema`, the command line's in `ddon-cli`) or a part of a test's name; a name
    that is neither is refused with the list of families. It leaves the milestone rows out and prints how many
    rows run of how many exist. In a built debug binary a family of rows over named files
    takes under a second, and one with a row that lists the folder's files 6 s; the 30 rows
    of 15 families together take 6 s. One milestone row alone:
    `cargo test --release --locked -p ddon-cli --test conformance -- --ignored <its name>`.
- **The milestone run**, on main and never a change's gate: `cargo xtask conformance` with no
  filter (`doc` first, then every row in release, the milestone rows included; about an hour) and
  `ddon-client-explorer verify <rom>` (every known file and archive read, written back and
  compared; 85 s).
- The `cargo xtask` alias builds xtask into the checkout's own `target/xtask`, whatever
  `CARGO_TARGET_DIR` says: an alias cannot read the environment, and xtask needs a folder
  apart from the one its steps build in. With another target folder, run it as
  `cargo run --target-dir <folder>/xtask --locked -p xtask -- <task>`. The builds xtask starts
  follow `CARGO_TARGET_DIR`: clippy, the tests, and coverage's instrumented build
  (`<target folder>/llvm-cov-target`); only coverage's summary (`target/coverage/summary.json`)
  is written under the checkout.
- `lint` runs rustfmt, clippy at `-D warnings`, ast-grep's rule tests and rules
  (`.ast-grep/`, `sgconfig.yml`) and the 800-line pin.
- `doc` builds every crate's API documentation with every feature at `-D warnings` (the
  rustdoc lints in `[workspace.lints]`), then `public-api --check`: each
  library crate's public API, listed by `cargo public-api`, against its snapshot in
  `xtask/public-api/`. An item gone or changed fails; an item added is listed and passes.
  `cargo xtask public-api` writes the snapshots, for a deliberate break and to take in what
  was added.
- Run `cargo xtask schemas --check` whenever a schema-exported type in `ddon-schema` changes;
  regenerate drifted JSON schemas with `cargo xtask schemas`.
- For `ddon-export` unit tests, pass `--all-features` (`cargo test --locked -q -p ddon-export --all-features --test it`).
- The generators: `cargo xtask tbl2 --source <data> [--check]` and
  `cargo xtask dti --source <docs> [--check]`.
- **The workspace-hack** (`crates/workspace-hack`, `.config/hakari.toml`): Cargo unifies a
  dependency's features only within one invocation, so the steps that build different crates
  would each build shared dependencies again under new hashes. Every crate but the window and
  the renderer depends on the workspace-hack, which names those dependencies with the union of their features. A new or
  changed dependency means `cargo hakari generate`, and a new crate `cargo hakari manage-deps`;
  `check`'s `hakari` step (`hakari verify`, `manage-deps --dry-run`) fails until they run.
  The window and the renderer neither depend on it nor are traversed, and no crate of
  `externals.tsv` enters it.
- `cargo xtask clean-stale [--days N] [--dry-run]` deletes the build outputs no build has used
  for N days (default 7): each profile folder's `build/<crate>/<hash>` folders (and the older
  layout's `.fingerprint`, `build` and `deps` entries) and `incremental` entries, which Cargo
  never deletes; nothing else under the target folder.
- Direct Cargo calls use `--locked`. The tools: `cargo install --locked cargo-deny
  cargo-llvm-cov ast-grep cargo-public-api cargo-hakari`.

## Architecture

- Domain-driven design and hexagonal architecture. The domain is the client's formats:
  containers and resources, their models, readers, writers and conversions. Domain code reads
  no file, starts no process and reads no environment variable; bytes come in and bytes go out.
- Adapters sit at the edge: the client folder, the file system, arguments and the environment
  belong to the command line's crate, which composes the domain. A trait is a port only with
  two real implementations or an inversion the layers need.
- Development tooling (documentation checks, generators, gates) lives in `xtask` or `tools/`,
  never in a crate users ship. A generator is an xtask command with `--check`, never a script.
- A new format is a module of the domain, not a crate. A crate boundary needs a reason: a
  different kind (pure, adapter, composition root), a dependency the domain must not carry, or
  a rebuild cost.
- Third-party code is a dependency (crates.io, or a git dependency on a fork whose README
  states the patch), never a source copy in this repository.
- **The architecture tests** (`xtask/tests/it/architecture.rs`) state the rules, one named test
  each, over `cargo metadata` and the sources (`xtask::architecture`): each crate depends only
  on the workspace crates its row of `xtask/architecture/crates.tsv` allows; a crate depends
  only on the layers its layer may use (pure, adapter, app, tool, test kit; a test kit only as
  a dev-dependency); a heavy third-party crate stays in the crates its row of
  `xtask/architecture/externals.tsv` names; a pure crate's sources name no `std::fs`,
  `std::env`, `std::process` or `std::net` path. A failure names the rule and the edge or
  path. The rules are per crate, so a crate's modules (one per format version, say) are free
  within them.
  - A new crate is a row of `crates.tsv` (its layer, its dependencies, its dev-dependencies);
    a heavy dependency is a row of `externals.tsv` and an entry of `deny.toml`'s
    `[bans] deny` with its `wrappers`; a pure crate gets a copy of
    `crates/ddon-client/clippy.toml` (its `disallowed-methods` and `disallowed-types`).
  - A new rule is a function in `xtask/src/architecture.rs` that returns its violations, a
    test that runs it over the workspace, and a planted-violation row in the test's table
    that it fails.
  - The lint-level backstops: clippy's disallowed lists in a pure crate's `clippy.toml`
    (clippy reads that file in place of the workspace's, so it repeats the budgets), and
    cargo-deny's `wrappers` (only the crates named may depend on the banned crate directly).

## Rust

- A dated nightly (`rust-toolchain.toml`): the newest with clippy, rustfmt and llvm-tools on
  Windows. Edition 2024. The published library crates carry the workspace's `rust-version`, the
  oldest Rust they build with: `cargo xtask release-check` builds them with it, and clippy's
  `incompatible_msrv` refuses a newer standard library item.
- Clippy at `-D warnings` with the workspace's lints (`Cargo.toml`). An exception is
  `#[expect(lint, reason = "…")]` at the site, never `#[allow]`; a style lint whose fix makes
  the code worse may be allowed in `[workspace.lints.clippy]` with a one-line reason.
- No `unsafe` (`unsafe_code = "forbid"`). No `unwrap`, no `panic!` or `unreachable!`; `expect`
  only in tests. A function that returns `Result` returns its error instead of panicking.
- A binary format's widths are converted with `try_from` or a reasoned `#[expect]` on a cast;
  an offset of zero is valid, and an absent one is `None`.
- Libraries return typed errors (`thiserror`). Diagnostics go to stderr, data to stdout; only
  the command line and xtask print.
- A collection a crate returns is ordered (`BTreeMap`, a sorted `Vec`); a `HashMap` stays a
  private lookup.
- A group of values that travels together is a struct named for what it is; a `bool` passed as
  a literal is a two-variant enum.
- No `.rs` file over 800 lines (`cargo xtask lint`): split by concept, never by position.
- **Clippy structural budgets (`clippy.toml`, `[workspace.lints.clippy]`):** functions `<= 85`
  lines (`too_many_lines = "deny"`), cognitive complexity `<= 15` (`cognitive_complexity =
  "deny"`), `<= 7` arguments, type complexity `<= 250`. `allow-expect-in-tests = true` covers
  `#[test]` functions, so add `#[expect(clippy::expect_used, reason = "…")]` only on a
  non-`#[test]` helper that actually triggers it (an unfulfilled `#[expect]` fails clippy).
- **Use libraries:** formats, hashes, compression, ciphers and textbook algorithms come from
  maintained crates. Name the crate, its version and licence in the commit; `deny.toml` holds
  the licences an MIT project may ship. Version requirements stay loose (caret, no exact
  pins); a requirement's floor is the version the lockfile resolves, so the published crates
  build at their direct dependencies' lowest allowed versions (`release-check`).
- **Guards fail the build and list their exceptions with reasons.** A rule's allowlist
  (`.ast-grep/allow/<rule>.txt`) names the files it still finds, with the reason; `lint` counts
  them, and fails on a new finding or on a listed file that is clean, so a list only shrinks.

## Writing

- A comment, doc string or doc page states what the code does and what the data is, as it is
  now. It never names the project or tool a fact came from, a task, plan, phase or package id,
  a ruling, a date, a count of files measured, or how a finding was made.
- A layout cites its source by the header or the function that defines it (`rMaterial.h`,
  `cTextData::load`).
- Domain words, not provenance: "the member's offset in memory", not "the debug information's
  member offset".
- Counts live in a status page with their run's date; the README is an entry point (what the
  project is, how to build, the commands, the licence).
- History stays in git and the issue tracker; `docs/` holds no research logs.
- The ast-grep rule `no-provenance-in-comments` refuses the commonest forms in Rust comments.

## Tests

- **Placement:** tests live in each crate's `tests/` directory and drive its public API. No
  `#[cfg(test)]` in `src/` (the ast-grep rule `no-test-module-in-src`). A private item is
  never made `pub` for a test; test the public entry that uses it.
- **One test binary per crate:** a crate's tests are modules of `tests/it/main.rs` (each
  executable is linked on its own, so a file per binary costs a link on every run); the
  helpers they share are modules of it too. The client suite stays its own binary,
  `tests/conformance/main.rs`, which `cargo xtask conformance` runs by name. ddon-render keeps
  a binary per file: each holds its own graphics device per process.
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
- **A change's new test** is a unit row, or a conformance row over one named file or a stated
  sample, which takes the folder's `rom` and reads its files by path. A test that walks every
  file of the client needs a reason that nothing cheaper gives (`verify` already reads every
  known file and writes it back), written beside it as `#[ignore = "milestone: <what it
  walks>"]`: it runs only in the milestone run, and `lint` refuses a conformance test that
  calls `walked()` without it.

## Coverage

- The explorer reads and writes every season 2 client file. It never refuses a file because
  the game's own load would refuse it; a file no reader handles yet is a gap to close.

## Evidence

- A file's layout comes from a source that says so (the client's code, its headers, a
  documented format), cited where the type is defined; never guessed from a sample.
- A round trip is checked byte for byte. A check that did not run is `unavailable`, never
  passed.

## Agent workflow & Spec Kit

- **Spec Kit:** multi-session features and extensions use GitHub Spec Kit under `specs/NNN-*/` (`spec.md`, `plan.md`, `tasks.md` using `.specify/templates/`, governed by `.agents/rules/speckit.md`). Never commit game files, extracted dumps, binaries, or scratch `.rs` files under `specs/`. Every spec defaults to ending with `specs/NNN-*/research/retrospective.md` plus a full revalidation and improvement pass across docs, tests, performance, `xtask` tools, and `.agents/` harness/hooks (enforced by `.agents/scripts/agy_hook_bridge.py`).
- **Standalone tooling:** `.agents/hooks.json`, `.agents/scripts/agy_hook_bridge.py`, `.agents/scripts/agy_telemetry.py` (scoped dynamically to local `specs/NNN-*/`), roles (`.agents/agents/`), scoped rules (`.agents/rules/`), and skills (`.agents/skills/`) run fully self-contained in this repository. Never read from or write to `C:/ddon-dwarf-reconstructor-rust` (`agy_hook_bridge.py` refuses it).
- **Read-only IDA lookups:** only `ddon-researcher-ida` uses IDA's MCP server; before calling
  `open_database`, create a private copy via `bash .agents/tools/ida/private_copy.sh <name>`
  (PS4 `DDOORBIS.elf.i64` by default, or pass `--database <path>` for PC
  `02030004.expanded.pe.i64`) and open only `target/ida/<name>/<db>`, never the user's GUI
  database. Delete `target/ida/<name>` when finished.
- **Agent roster (`.agents/agents/`):** `ddon-implementer`, `ddon-reviewer`, `ddon-editor`,
  `ddon-planner`, `ddon-researcher`, and `ddon-researcher-ida`. When invoking any `ddon-*`
  subagent, include the spec and package ID in `Role` (e.g., `reviewer · 050 WAVE6-REV-050: …`).

## Never

- A spell checker in the gates.
- Python build helpers or generators: an xtask command instead (Python is limited to local agent hooks and telemetry under `.agents/`).
- Research logs or project history inside `docs/` (`specs/NNN-*/research/` holds markdown briefs and reports only).
- Vendored third-party sources.
- Exact version pins.

## Shell tools

- Windows first: every check runs in Git Bash or PowerShell (`pwsh`) with no WSL.
- PowerShell traps: use `Remove-Item -Force -ErrorAction SilentlyContinue` (never `rm -f` /
  `rm -rf`); separate `foreach {}` and `$env:` assignments with `;` (not `&&`); pass glob
  filters to `rg` (`rg -g 'Cargo.toml' ... crates/`) instead of unexpanded `crates/*/Cargo.toml`.
- Hook-safe forms: pass `-q` to `cargo test`; redirect `cargo xtask doc` and `release-check`
  output to `target/<name>.log` (`*> target/<name>.log`); bound directory `rg` with `-m <N>` /
  `-l` / `-c` and `fd` with `--max-results` or `--max-depth 1`.
- Search with `rg`, list files with `fd`; limit output inside the tool rather than with pipes.
- Commits are signed (`git commit -S`, never `--no-verify`, no `Co-Authored-By:` trailer). Never
  commit game files, extracted output or credentials.
