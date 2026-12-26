# Runtime: the catalogue for a server

This view follows `catalog export` and `names export`, which read the client's static tables and the names of its ids for a game server, without extracting a file.

The figure shows the path from the client's `rom` folder to the files a server loads. A box is files or a part of the library; an arrow is a call or a command.

![The catalogue for a server](../../diagrams/architecture-runtime-catalogue.svg)

## The steps

1. **The build is checked.** The [catalogue](../../reference/glossary.md#catalogue) accepts the PC [client build](../../reference/glossary.md#client-build) ranges in `server_catalog::SUPPORTED_BUILDS`: season 1 (`01010004` through `01020003`, `server_catalog::SEASON1_BUILDS`) and season 2 (`02030004` through `02030010`, `server_catalog::BUILDS`). `server_catalog::require_build` refuses any build outside those ranges.
2. **Every archive's table is indexed.** `ArchiveIndex::build` reads only the first bytes of each archive, through the folder's byte source (`FsSource`), and records each entry's path, type id and place.
3. **Each table is read in place.** `server_catalog::read_all_in` (and `read_all`, which assumes `Layout::Pc`) takes each table of `server_catalog::TABLES`: the class whose files it reads, where its records are in the class's model, and how a record is keyed. It reads each file through the index with the detected build's `ReadContext` and turns each record into a JSON value under the names the class's typed schema gives its fields (an [XFS](../../reference/glossary.md#xfs) object's properties under the names its file's type table gives them). A table absent from the client or lacking its required key field in that build's layout returns an error.
4. **The files are written.** One JSON file per table, its records keyed by the table's own id, and `manifest.json` with the detected build, each file read, and its SHA-256, so a server can tell which client its catalogue came from. `server_catalog::manifest` records each table that returned an error under `refused` in `manifest.json`.
5. **The names are read.** `ddon_client::names` reads the message files that name each stage, area, spot, land, job, item, enemy group, enemy, NPC and quest id, and `names export` writes them as `names.tsv`.

With `--check`, both commands read the client again and compare the result with an existing folder by value, so a server's build can prove its copy current. A server in Rust can skip the files and call `read_all_in` itself: [Export the catalogue and names for a server](../how-to/server-catalogue.md) shows how.

What the tables mean in the game (an item's fields, an enemy's parameters, a quest's numbers) is on the [client data site](https://ddon-research.github.io/ddon-data-s2/).
