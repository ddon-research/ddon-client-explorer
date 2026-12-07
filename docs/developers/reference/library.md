# The library's entry points

The calls a program starts from, per crate. Each crate's API documentation lists every item; this page names the entry points. The crates and their layers are on [Building blocks](../architecture/building-blocks.md).

## ddon-client: the storage and the schema

`ddon-client` re-exports the whole resource schema (`ddon-schema`), so every class's module is reachable as `ddon_client::<module>`.

| Entry | What it does |
| --- | --- |
| `container::Archive::read(bytes, &cipher)` / `Archive::write(&cipher)` | An [archive](../../reference/glossary.md#archive) taken apart and written again; `Archive::Resources` holds the entries, `Archive::Ids` an ARCS file's ids. |
| `container::Cipher::pc()` | The PC client's archive key. |
| `container::Entry::inflate` / `set_content` / `info` | An entry's file, a new file for it, and its record (path, [type id](../../reference/glossary.md#type-id), sizes). |
| `container::ResourceArchive::new` / `relayout` | A new archive, laid out afresh. |
| `catalog::all` / `by_class` / `by_extension` / `by_file_extension` | The classes the schema reads, as `ClassInfo`. |
| `ClassInfo::round_trip(bytes, layout)` / `convert(bytes, from, to)` / `field_table(layout)` / `findings(bytes, layout)` | Any class by name: read and write back, convert between the PC and PS4 [layouts](../../reference/glossary.md#layout), the field table, and what the game's load would not take. |
| `dti::class_of(type_id)` / `dti::type_id_of(extension)` | The class a type id names, and back. |
| `index::ArchiveIndex::build(&source, &names, &cipher, build)` | Every archive's table, by path and by key, read through a byte source; `resolve` and `open_entry` find and read an entry. |
| `deps` / `resolve` | The resources a file names, and where each is found: the dependency trees `stage deps`, `gui deps` and `model export --client` print. |
| `server_catalog::read_all` / `manifest` / `TABLES` | The [catalogue](../../reference/glossary.md#catalogue) of the client's static tables. |
| `names` | The [names table](../../reference/glossary.md#names-table): a row per id with the message that names it. |
| `source` | Archives and loose files held in memory, as a byte source. |

## ddon-client-fs: a client folder on disk

| Entry | What it does |
| --- | --- |
| `ClientFolder::resolve(named, is_dir)` / `ClientFolder::from_env()` | The [client folder](../../reference/glossary.md#client-folder) from an argument or `DDON_CLIENT_DIR`, or why there is none. |
| `FsSource::client(&dirs)` | The folder as a byte source for `ArchiveIndex`. |
| `verify` | Every known file and archive read, written back and compared. |

## ddon-export: exports for readers

Each format is a feature, none on by default.

| Feature | Entry | What it does |
| --- | --- | --- |
| `document` | `document::export` / `export_viewed` / `import` | A model as a JSON or YAML [document](../../reference/glossary.md#document), with the names of its ids where a reader is given; and back. `json_schemas` gives each class's document schema. |
| `model` | `model::export` / `model::import` | A model as glTF with its textures and a [sidecar](../../reference/glossary.md#sidecar), and back; motions, cameras and collisions as glTF. |
| `texture` | `texture::import` and the conversions | A texture as DDS, RGBA levels or PNG, and a texture from them. |
| `sound` | `sound::import::import_wave` / `import_stream` | A sound's samples as 16-bit PCM, and a sound from PCM. |
| `font` | `font::export` / `font::import` | A GUI or browser font as BMFont with PNG pages, and back. |
| `gui` | `gui_raster::render` | A screen's draw list drawn into an RGBA image. |
| `shader` | | A Direct3D 9 shader program translated into a naga module and WGSL. |
| (always) | `edit_ledger` | The [edit ledger](edit-ledger.md). |

An export writes its files through a `sink::Sink`: a folder the caller writes, or `sink::MemorySink` in memory.

## Errors

Every library returns typed errors (`thiserror`) and never panics on a file's content: a file that does not read is an error naming where it stopped.
