# The user's rulings on LIB-API-0 (2026-12-04)

- **Published crates:** the schema and library crates, and the CLI (`cargo install`). The GUI is not published.
- **Owner:** a GitHub team of the ddon-research organisation.
- **Licence:** MIT only, as the explorer is today.
- **rust-version:** declared by the published crates only. They build on stable, and CI checks the declared version. The workspace keeps its dated nightly for its tools; the explorer's AGENTS.md rule gains this exception.
- **The coordinator's defaults, open for the user to change:**
  - SemVer 0.y, with a changelog and tags, until the API settles.
  - The level-6 zlib patch is offered upstream first. If that fails, the fork is published under a `ddon-` name.
  - API docs on docs.rs only.
- **The order (the user):** the cut lands before any GUI package. CI publishing (B2161) comes after the cut.
