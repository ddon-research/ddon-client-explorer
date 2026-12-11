Slots: none.

# Brief: plan-DOCS-EXPLORER-1: the client explorer's documentation site (037 B2586)

Role: implementer, plan-DOCS-EXPLORER-1. Backlog B2586. Budget 2 h 30. At 2 h 15, commit what is green, write the receipt (`cut short: …`) and end.

IDA: none

No model call.

**Lead:** 037's lead ("classes editable by field") moves 0. The user, 2026-12-07: "What's important to me regarding the server and client explorer is that you start working on documentation with the same best practices we applied recently for the data: zensical, arc42, Diataxis, draw.io diagrams per page to visualize, glossaries, linking, keeping the audience in mind." The count this package moves: explorer docs pages, 0 now.

## Where you work

- **The repository:** `D:/ddon-client-explorer` (public), `main`. Read its `AGENTS.md` first.
- **Your branch:** a worktree there on `docs-explorer-1` from main (`git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/docs-explorer-1 -b docs-explorer-1 main`).
- **Pushing:** push nothing; the coordinator re-signs if needed, merges and pushes.
- **Commits:** signed.
- **Your receipt** goes in your worktree of this repository, on a branch `037-docs-explorer-1`.
- **Waiting:** wait in the foreground. End your turn only when done or blocked.

## The split between the two sites

- **ddon-data-s2's docs** (`D:/ddon-data-s2/docs`, a separate repository; read it, never write it) explain the game client's data: every resource class, the formats and the features.
- **This site explains the tool:** how to install and use the explorer's CLI and GUI, its library crates for other programs (the server links `ddon-client`), its architecture, and its guarantees (byte-identical round trips, the editable-fields ledger).
- Where a page needs a class's meaning, it links the data site's page rather than repeating it.

## The model to follow

The data docs:
- `zensical.toml`;
- `docs/about/writing.md`, the style contract;
- the Diátaxis sections, with arc42 under `explanation/architecture/`;
- `reference/glossary.md`, whose rows are the hovers;
- `docs/diagrams/*.drawio` with their `.svg`;
- `tools/docs/check.sh` with `validate_drawio.py`, the internals check and the link check.

Read Diátaxis and arc42 from the local clones first: `C:/Users/morph/Documents/GitHub/evildmp/diataxis-documentation-framework` and `C:/Users/morph/Documents/GitHub/arc42/`.

## The audiences: two parts of the site (the user, 2026-12-07)

The user: "For ddon-explorer you should have two main audiences and split the documentation structurally accordingly: end users who need a handbook / user manual and developers who want to understand how it works (but do refer them to the data repo [rather than] duplicate all the low level format stuff)."

- **The user manual** (`docs/manual/`): for end users, players and modders who open, view, export, edit and write back the client's files with the GUI and the CLI. It is a handbook:
  - getting started (install, point it at the client folder);
  - tasks (view a model or texture, export to glTF or PNG, edit a document and import it, replace a sound, check what can be edited);
  - the commands and screens as reference.
  It assumes no programming. Each part keeps Diátaxis inside it: tutorials, how-to and reference for the manual.
- **The developer guide** (`docs/developers/`): for developers who want to understand how the explorer works or build on its crates (the server links `ddon-client`).
  - It holds the arc42 architecture, the library's entry points, the document contract and round-trip proof, the editable-fields ledger, conformance, and building and testing.
  - For the client's file formats and the meaning of each class, it links ddon-data-s2's pages and never repeats them.
- **Shared:** the home page routes each audience to its part, plus one glossary and the writing contract.

## Do

1. **The site's frame:**
   - `zensical.toml`, `docs/` with the two parts above, each with its Diátaxis sections, `about/writing.md` (adapted to both audiences) and `reference/glossary.md`;
   - `tools/docs/check.sh` with the draw.io, internals and link checks, ported from the data docs, run through `cargo xtask` if the explorer's xtask suits it.
   - The repository's rule holds: no Python ships or gates. If the data docs' checks are Python, port them to Rust in xtask, or run them through `uv` only as a docs-tooling step outside the product crates. Say which in the receipt.
2. **The architecture (arc42):** the context (the client folder, archives, the exports), the building blocks (the crates: ddon-arc, ddon-schema, ddon-client, ddon-client-fs, ddon-export, ddon-cli, ddon-gui, ddon-render, …, read from the workspace), and the runtime views (read an archive entry → document → edit → write back; `catalog export` for the server). Then the cross-cutting concepts (the document contract, round-trip proof, `fields --edits`, conformance) and the decisions. One draw.io diagram per architecture page, with its SVG.
3. **First pages outside the architecture:**
   - **manual:**
     - a tutorial: point the explorer at the client, find a file, export it, edit a field, import it back;
     - how-tos: export a model to glTF; replace a sound; check which classes can be edited;
     - reference: the CLI's commands (from the code, at the commit you write on) and the GUI's screens.
   - **developer guide:**
     - a tutorial: use `ddon-client` from a small Rust program;
     - how-tos: run `catalog export` and `names export` for a server; add a typed field and prove its round trip;
     - reference: the editable-classes ledger's meaning and the library's public entry points.
4. **The glossary:** document, class, archive entry, round trip, payload, derived field, by-files, typed XFS, catalogue, … each linked at first use.

## Done

- The docs check exits 0 (the build, links, draw.io and internals), with its seconds in the receipt.
- The receipt lists the pages and diagrams written, and the arc42 sections left for later.
