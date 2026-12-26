# Build and test

This guide builds the explorer, runs its gate, runs the tests that read a real client, and checks this documentation site.

## Build

Install Rust through rustup with the MSVC toolchain (the Visual Studio Build Tools' C++ workload gives the linker). The repository's `rust-toolchain.toml` picks the toolchain and its components.

```powershell
cargo build --release --locked
target\release\ddon-client-explorer.exe --help
target\release\ddon-client-explorer-gui.exe
```

## The gate

The checks a change must pass are one command, `cargo xtask check`; CI runs `cargo xtask check --no-gpu` ([Deployment](../architecture/deployment.md#ci)). Install its tools once, then run it:

```powershell
cargo install --locked cargo-deny cargo-llvm-cov ast-grep cargo-public-api cargo-hakari
cargo xtask check
```

`check` runs, printing each step's time:

- `schemas --check`: the document schemas in `crates/ddon-cli/schemas/` are what the schema crate gives;
- `hakari`: the workspace-hack is what `cargo hakari generate` writes, and the crates it serves depend on it;
- `lint`: rustfmt, clippy at `-D warnings`, the ast-grep rules and the 800-line limit per source file;
- `deny`: the licences, advisories and bans of every dependency;
- `xtask-tests`: `xtask`'s own unit tests and the architecture tests (`xtask/tests/it/architecture.rs`);
- `coverage`: every test and doc test, instrumented, with 80% line coverage for the workspace and for each crate.

It reads no client folder, whatever `DDON_CLIENT_DIR`, `DDON_CLIENT_02030010_DIR` or `DDON_CLIENT_S1_DIR` says, so it runs the same on any machine.

## The workspace-hack and stale build outputs

Cargo settles which features of a dependency to build within one command. The gate's steps build different sets of crates (clippy the whole workspace, `xtask`'s tests `xtask` alone, coverage all but `xtask`), so without help a dependency such as `syn` is built once per feature set, and every crate above it again, each under a new hashed folder in `target/`. `crates/workspace-hack` depends on each such dependency with the union of its features, and every crate but the window and the renderer depends on it, so every step builds one variant and a second run builds nothing. After adding or changing a dependency, run `cargo hakari generate` (and `cargo hakari manage-deps` for a new crate); the gate's `hakari` step says so when it is due. A published package depends on crates.io's empty `workspace-hack` instead.

Cargo never deletes the folders of builds it no longer makes (`target/debug/build/<crate>/<hash>`). `cargo xtask clean-stale` deletes those no build has used for a week (`--days N` to choose, `--dry-run` to list them first).

## Conformance

The [conformance](../../reference/glossary.md#conformance) tests read a real client folder, named by `DDON_CLIENT_DIR`. Running `client_02030010` alone needs only `DDON_CLIENT_02030010_DIR` (season 2 build `02030010`), and running `client_01010004`, `season1`, or both needs only `DDON_CLIENT_S1_DIR` (season 1 client). Combining filters that span multiple client folders falls back to `DDON_CLIENT_DIR`. A change runs the families it touched:

```powershell
$env:DDON_CLIENT_DIR = "D:\DDON_02030004\nativePC"
$env:DDON_CLIENT_02030010_DIR = "D:\DDON_02030010\nativePC"
$env:DDON_CLIENT_S1_DIR = "D:\DDON_01010004\nativePC"
cargo xtask conformance <family>…
```

A family is a module of a crate's `tests/conformance` (the resource classes' rows live in `ddon-schema`, the command line's in `ddon-cli`), or a part of a test's name; an unknown one is refused with the list. Without the client folder the tests report *unavailable*, never passed. A family over named files takes under a second once built.

## The milestone run

Some tests walk every file of the client. They are marked `#[ignore = "milestone: …"]` and run only in the [milestone run](../../reference/glossary.md#milestone-run), on the main line rather than for each change:

```powershell
cargo xtask conformance
ddon-client-explorer verify D:\DDON_02030004\nativePC --entries
```

`conformance` with no filter builds the API documentation, then runs every test in release, the milestone rows included (about an hour). `verify` reads, writes back and compares every known file and archive.

## Before publishing

`cargo xtask release-check` (minutes) runs `doc` (the API documentation at `-D warnings` and the public API against its snapshots in `xtask/public-api/`), then a dry run of publishing every library crate in order, a build at the oldest supported Rust, and a build at the lowest versions of their dependencies.

## The documentation site

```powershell
bash tools/docs/check.sh
```

It runs `cargo xtask site`, which checks the draw.io diagrams, that no page names a work item or a date, the glossary's hovers, and each link into the [client data site](https://ddon-research.github.io/ddon-data-s2/) when that site's sources are beside this repository, then Zensical's strict build, which refuses a broken link or anchor. Zensical runs through `uv` from `tools/docs`'s locked environment; no Python of this repository's own runs. `bash tools/docs/check.sh --export` first exports each changed diagram with draw.io Desktop. [Writing these pages](../../about/writing.md) is the style.
