Slots: none.

# Brief: plan-LIB-API-0: a publishable season 2 client library: the minimum crates, the hexagonal cut and the public API (037 B2152)

Role: researcher, plan-LIB-API-0. Backlog B2152 (037; LIB-SPLIT-1 waits on this). Read-only, with one exception named below. Time box: 75 minutes.

IDA: none.

## Why

**The user's question** (2026-12-04, verbatim):

> Do we have a clean library export mode for the ddon client explorer and clean API for others to add us as a dependency? It should be possible to define architecturally what the minimum set of crates are you need to get a season 2 client interface which we could potentially publish as a public crate in the Rust ecosystem. This requires a clean architectural hexagonal cut and separation of concerns though and thinking of best practices we might not have followed so far and hiding certain interfaces no one should use/need.
> Check these pages (and update our local mirror): https://doc.rust-lang.org/cargo/guide/index.html, https://doc.rust-lang.org/cargo/reference/index.html, https://doc.rust-lang.org/cargo/guide/continuous-integration.html, https://doc.rust-lang.org/cargo/reference/publishing.html

**The count:** moves none of 037's counts. It decides the cut LIB-SPLIT-1 (B2152) and GUI-0 build on. GUI-PATHWAY-1 (`research/gui-pathway-1/report.md`, its architecture section) proposed a `ddon-export` crate between `ddon-client-fs` and `ddon-cli`; this question is wider: what a third party depends on.

## Do

1. **Update the local mirror, then read it.**
   - The mirror is `C:/Users/morph/Documents/GitHub/rust-lang/cargo`, a shallow clone of 2026-11-13. Update it with `git -C C:/Users/morph/Documents/GitHub/rust-lang/cargo pull --ff-only` (deepen or refetch shallowly if needed). That is the one write allowed outside the research folder.
   - Record the commit before and after.
   - Read the four pages from its `src/doc/src/` (guide, reference index, `guide/continuous-integration.md`, `reference/publishing.md`) and the reference chapters they lead to that bear on a library:
     - SemVer compatibility;
     - features, and additive features;
     - `rust-version`;
     - the manifest's `package` fields;
     - workspaces and inheritance;
     - `cargo package` and `publish` rules;
     - the registry's checks;
     - `[lints]`.
   - Cite each by path and the page's live URL.
2. **The explorer as it is** (`D:/ddon-client-explorer`, main, read-only): for each crate (`ddon-client`, `ddon-client-fs`, `ddon-cli`, xtask, any others), give:
   - its dependencies;
   - its `pub` surface, counted with `cargo public-api` if available, else by `rg`: the modules and the items a caller can reach;
   - what in it is I/O, CLI, process or UI against the domain;
   - which `pub` items exist only for tests or for the CLI (candidates to hide: `pub(crate)`, sealed traits, `#[doc(hidden)]`, private modules);
   - the dependencies that leak into the public API (types from binrw, image, gltf and others in signatures).
3. **The minimum crate set for "a season 2 client interface"**, as a hexagonal cut:
   - **The core:** the resource model, read and write from bytes, the class catalog, schemas. No file, no process, minimal dependencies.
   - **The ports:** a source of bytes, and an index, as traits.
   - **The adapters:** the filesystem and archives, the decoders (texture, sound, font), the exports (glTF, PNG, JSON).
   - **The applications:** CLI, GUI.
   - For each crate: its name (check crates.io for the names' availability; `ddon-` prefixed), its purpose, its dependencies and features, and what moves from where.
   - Say what someone needs to depend on to read and write season 2 files, and what is optional behind features.
4. **The best practices not yet followed:** a list with the fix and its size. Look at least at:
   - SemVer and a version policy before 1.0;
   - `#[non_exhaustive]` on public enums and structs;
   - an error type per crate (not a shared one leaking);
   - `rust-version` and the MSRV against the explorer's toolchain (stable or nightly?);
   - docs.rs metadata;
   - `package.include` and `exclude`, and the size of the packaged crate;
   - the licence fields;
   - `cargo package --list`;
   - CI per the CI guide: `cargo-semver-checks` and the minimal-versions check.

   Name any of these that conflict with the explorer's `AGENTS.md` rules, and which wins.
5. **The package cut:** ordered packages from here to "publishable", each with size, files, and what proves it done (for example `cargo package` passing, `cargo public-api` diffing to a reviewed surface). Say which overlap the running explorer lanes (STAGE-2, ENRICH-4, RENDER-0, TOC-1) and must wait. Say whether LIB-SPLIT-1's `ddon-export` stays as GUI-PATHWAY-1 drew it or changes.

## Rules

- Read-only: write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/`, plus the mirror update above, and make no git change in any repository but that pull.
- Never write into `D:/ddon-client-explorer`, `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. Never publish anything or run `cargo publish`; `cargo package` only with `--no-verify` into a scratch target if needed.
- Web sources: name each with its URL and date. Never send the user's name, project or paths to an outside service.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 900 words; longer tables go in `.tsv` files beside it. The report holds:
- the mirror's commits before and after;
- the explorer's crates as they are, with their pub surfaces and leaks;
- the minimum crate set and its hexagonal cut;
- the best practices missing, with fixes and sizes;
- the ordered packages to publishable, and what waits on the running lanes;
- the questions only the user can answer (for example the crate names, publishing under which owner, the version policy).
