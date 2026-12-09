# Deployment

This page says what runs where: the two programs on a player's or modder's machine and the files they read and write, then the machinery a developer meets, on their own machine and in CI.

The figure shows three machines and the services beside them. An arrow is a flow of data or a command, from the side that starts it; its label says what passes.

![What runs where](../../diagrams/architecture-deployment.svg)

## A player's or modder's machine

The explorer is two programs, both built from the workspace with `cargo build --release --locked` ([Build and test](../how-to/build-and-test.md#build)):

| Program | Crate | What it needs |
| --- | --- | --- |
| `ddon-client-explorer.exe`, the command line | `ddon-cli` | Nothing beyond the client folder. Only `render` needs a graphics adapter: it draws offscreen through `ddon-render`, on Direct3D 12 or Vulkan. |
| `ddon-client-explorer-gui.exe`, the window | `ddon-gui` | A graphics adapter: the window defaults to `Auto` (`Direct3D 12` or `Vulkan` on Windows), and `View > Graphics backend (next launch)` lets you pick `Auto`, `DX12` or `Vulkan`. |

Both are Windows programs first: every check runs on Windows, and the window picks `Direct3D 12` or `Vulkan` via `Auto` unless overridden.

### What they read

The [client folder](../../reference/glossary.md#client-folder) is read in place, never copied and never written into. The command line takes it from an argument where a command has one, else from `DDON_CLIENT_DIR`; the window opens the folder `DDON_CLIENT_DIR` names at start, or a folder or archive the reader picks. Either the native folder (`nativePC`) or its `rom` folder works. Edited files a modder brings (documents, glTF scenes, PNG and WAV files with their [sidecars](../../reference/glossary.md#sidecar), a [mod's](../../reference/glossary.md#mod) `mod.json`) are read from wherever the command names them.

### What they write

Every command that writes takes the place to write to, `--out` or `--out-dir`, and writes nothing elsewhere:

- **documents and exports**: JSON or YAML [documents](../../reference/glossary.md#document), glTF scenes, PNG and DDS pictures, WAV and FLAC sounds, BMFont fonts, each with its sidecar where the format needs one;
- **extracted archives**: a folder per [archive](../../reference/glossary.md#archive) with its [manifest](../../reference/glossary.md#manifest), which `pack` writes back into an archive;
- **mods**: `mod build` writes each edited archive into its output folder, and writes nothing when any edited file is wrong; the client folder is left as it was;
- **the index cache and window settings**: `index --cache <file>` keeps every archive's table in the file it names; the window keeps one index cache per client folder under local application data (`%LOCALAPPDATA%\ddon-client-explorer\index\`), rereading only archives whose size or time changed, and persists window geometry, dock layout, recent clients, open folders and viewer preferences in `%LOCALAPPDATA%\ddon-client-explorer\settings.json`.

### Another program

A program that links the library crates runs them in its own process: `ddon-client` and `ddon-export` take bytes from the program and touch no file, and `ddon-client-fs` reads a client folder on disk for it. A game server that does not link them takes the [catalogue](../../reference/glossary.md#catalogue) and the [names table](../../reference/glossary.md#names-table) as files instead ([the catalogue for a server](runtime-catalogue.md)).

## A developer's machine

A developer works in a checkout of the repository on Windows:

- **The toolchain:** rustup installs the dated nightly and the components `rust-toolchain.toml` names; the Visual Studio Build Tools give the MSVC linker. `cargo xtask check` needs `cargo-deny`, `cargo-llvm-cov`, `ast-grep` and `cargo-public-api`, each installed with `cargo install --locked`.
- **xtask** builds into the checkout's own `target/xtask`, apart from the folder its steps build in, so a check can rebuild the workspace while xtask runs.
- **A client folder,** named by `DDON_CLIENT_DIR`, for the [conformance](../../reference/glossary.md#conformance) suites. `check` runs none of them, whatever the variable says, so it gives the same answer on every machine.
- **A GPU** for the [drawing tests](../../reference/glossary.md#drawing-tests); a local `check` runs them all.
- **The site's tools:** `uv` runs Zensical from `tools/docs`'s locked environment, and draw.io Desktop exports the diagrams. The client data site's sources, checked out beside this repository or named by `DDON_DATA_DOCS`, let `cargo xtask site` check each link into it.

## CI

GitHub Actions runs one job, on `windows-latest` with MSVC, for each pull request and each push to `main` (`.github/workflows/ci.yml`): `cargo xtask check --no-gpu`, which runs `schemas --check`, `lint`, `deny`, `xtask-tests` and `coverage --no-gpu`. Its runner has no GPU, so the drawing tests are skipped by name and reported *unavailable*. The job caches the dependencies' builds and its tools, and stops after 45 minutes.

## Publishing

The library crates without `publish = false` are published to crates.io: `ddon-schema-derive`, `ddon-schema-api`, `ddon-schema`, `ddon-client-api`, `ddon-deflate`, `ddon-client`, `ddon-export` and `ddon-client-fs`. `cargo xtask release-check` comes first ([Build and test](../how-to/build-and-test.md#before-publishing)). The two programs, `ddon-render` and the test kit are not published.

The documentation site is built by Zensical into `tools/docs/site` from `docs/` and `zensical.toml`, after `bash tools/docs/check.sh` passes.
