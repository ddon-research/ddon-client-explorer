# Export the catalogue and names for a server

A game server needs the client's static tables (items, enemies, stages, quests, jobs and the rest) and the names the game shows for their ids. This guide writes both from a client folder, checks a written copy against the client, and shows the library calls a server makes to read them in its own process.

You need a season 1 (`01010004` through `01020003`) or season 2 (`02030004` through `02030010`) PC client. The [catalogue](../../reference/glossary.md#catalogue) records the detected build in `manifest.json` and refuses builds outside those ranges. On season 1 clients, season 2-only tables (`land_info`, `field_area_list`, `map_spot_data`) are absent and `warp_location` (version 304, which has no `mId` key field) is refused; `manifest.json` lists each under `refused`.

## Write the catalogue

```powershell
ddon-client-explorer catalog export D:\DDON_02030004\nativePC --out catalogue
```

The command indexes every archive's table, reads each table of the catalogue in place from the archives (no extraction), and writes:

- one `<table>.json` per table: its records keyed by the table's own id (a pair of ids joined by `/`, or a record's place where the file gives none); a table of many files is keyed by each file's path first;
- `manifest.json`: the client build and, for each table, the files it was read from with their SHA-256.

It prints a `table` line per table with its records and files, a `refused` line for a table it could not read, and `tables N of M`.

## Write the names

```powershell
ddon-client-explorer names export D:\DDON_02030004\nativePC --out catalogue
```

`names.tsv`, the [names table](../../reference/glossary.md#names-table), holds a row per stage, area, spot, land, job, item, enemy group, enemy, NPC and quest, with the message that names it (season 1 omits `lands`, whose `land_list.lai` file is absent). `names compare <expected> <found>` compares two such files: per kind of id, the rows both hold and those alike, and per column the first difference.

## Check a copy against the client

```powershell
ddon-client-explorer catalog export D:\DDON_02030004\nativePC --out catalogue --check
ddon-client-explorer names export D:\DDON_02030004\nativePC --out catalogue --check
```

With `--check`, each command reads the client again and compares it with the folder's copy by value, writing nothing. A `differs` line names each file and place that differs, and the command exits 1 on any. A server's build can run this to know its copy is the client's. [The commands](../../manual/reference/commands.md#inspection-and-server) list both commands' options.

## Read the tables from a server's own code

A server written in Rust can read the same tables with no command in between. The command is a thin layer over these calls (`crates/ddon-cli/src/catalog.rs`):

1. `ddon_client_fs::ClientFolder::resolve` finds the client folder, and `dirs.build(...)` reads its [client build](../../reference/glossary.md#client-build); `ddon_client::server_catalog::require_build` refuses builds outside `server_catalog::SEASON1_BUILDS` and `server_catalog::BUILDS`.
2. `ddon_client_fs::FsSource::client(&dirs)` is the folder as a byte source, and `ddon_client::index::ArchiveIndex::build` reads every archive's table through it.
3. `ddon_client::server_catalog::read_all_in(&index, &source, &cipher, ddon_client::core::ReadContext::new(build))` reads each table of `server_catalog::TABLES` under the detected build (or `read_all` when assuming `ddon_schema::Layout::Pc`), giving its records as JSON values with the files they came from; `server_catalog::manifest` builds the manifest.
4. `ddon_client::names` reads the names table the same way.

How the records are built from each class is the subject of the [runtime view of the catalogue](../architecture/runtime-catalogue.md). What each table's fields mean in the game is on the client data site, for example its [item ids and the catalogue](https://ddon-research.github.io/ddon-data-s2/reference/items/ids/).
