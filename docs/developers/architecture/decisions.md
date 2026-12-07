# Architecture decisions

The decisions that shape every crate, each with its reason. The repository's `AGENTS.md` holds the full rules contributors follow.

The figure shows the layer rules the architecture tests check: an arrow means "may depend on", and the dashed arrow a dependency for tests only.

![The layer rules](../../diagrams/architecture-decisions.svg)

## A pure domain with ports and adapters

**Decision:** the domain crates read no file, start no process, read no environment variable and open no socket; bytes come in and bytes go out. The client folder, the file system, the arguments and the environment belong to the adapters and the applications.

**Why:** the library must run inside other programs (a game server, a tool) that have their own files and threads, and its tests must run in memory, fast and the same everywhere.

**How it is held:** `xtask/tests/it/architecture.rs` checks, one named test per rule, that each crate depends only on the crates its row of `xtask/architecture/crates.tsv` allows, only on layers its layer may use (pure, adapter, app, tool, test kit; a test kit as a dev-dependency only), and that a pure crate's sources name no `std::fs`, `std::env`, `std::process` or `std::net` path. Clippy's disallowed lists in each pure crate back it up.

## A port only where it pays

**Decision:** a trait is a [port](../../reference/glossary.md#port) only with two real implementations, or for an inversion the layers need. The byte source (`ddon-client-api`) is one: the folder on disk, an archive in memory, and the tests' counting source all implement it.

**Why:** a trait with one implementation is indirection with no benefit.

## A format is a module, not a crate

**Decision:** a new format is a module of the domain. A crate boundary needs a reason: a different kind (pure, adapter, application), a dependency the domain must not carry (the GPU, the window), or a rebuild cost.

**Why:** the crates are what other programs depend on; each one is a promise to publish and keep stable.

## The schema declares each layout once

**Decision:** each class is declared once, as binrw structs with the schema's derives, and its reader, writer, field table and document schema all come from that one declaration.

**Why:** a layout written twice drifts. One declaration keeps the reader and the writer symmetric, and the field table that `fields` prints and the docs check compares is the one the reader uses.

## Bytes where no layout is known

**Decision:** a part of a file with no known layout is kept as bytes in the model and the document, never refused and never guessed.

**Why:** every file must round-trip from the start, and a layout must come from a source that says so. The [edit ledger](../../reference/glossary.md#edit-ledger) counts what remains.

## Libraries for formats, compression and ciphers

**Decision:** formats, hashes, compression and ciphers come from maintained crates, named with their licence; only zlib's exact level-6 stream is the explorer's own (`ddon-deflate`), since no crate gives the client's bytes back bit for bit.

**Why:** a hand-written copy of a library is code to maintain with none of its users' testing.
