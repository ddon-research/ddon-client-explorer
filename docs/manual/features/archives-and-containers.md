# Archives and containers

Dragon's Dogma Online stores nearly all client assets inside `.arc` [archives](../../reference/glossary.md#archive) alongside loose files in the native client tree. `ddon-client-explorer` indexes, searches, reads in place, extracts, repacks, and verifies every `.arc` variant without modifying your [client folder](../../reference/glossary.md#client-folder) unless you explicitly direct output elsewhere or confirm an overwrite.

## At a glance

| Topic | Details |
| --- | --- |
| Container variants | `ARC\0` (plain), `ARCC` (Blowfish-ECB enciphered), `ARCS` (64-bit resource ID lists) |
| Compression and cipher | Zlib deflate streams per entry; Blowfish in ECB mode (little-endian 32-bit word halves per 8-byte block) on `ARCC` entry records and data |
| Client roots | `nativePC` indexes `rom`, archives outside `rom` (such as `sa/DX9/*.arc`), and loose native files (such as `usershader/DDOShaderPackage.mfx`); `rom` indexes archives under `rom` (and resolves its parent as `native`) |
| CLI commands | `index`, `find` (`list`), `extract`, `pack`, `replace`, `verify`, plus `--client` (`-c` on `map` and `navmesh`) and `--archive` / `--arc` for in-place asset reads |
| GUI panes | **Tree**, **Hex**, **Fields**, **Dependencies**, plus single, multi-selection, and folder context actions |
| Format reference | [Archive (`.arc`)](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/), [Archives](https://ddon-research.github.io/ddon-data-s2/explanation/resources/archives/), [rArchive](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/archive-and-container/rArchive/) |

The diagram below shows how the explorer resolves a client folder into an index, reads entries in place, and rebuilds byte-identical archives through extraction manifests. Arrows represent data flow from client storage through indexing or extraction back to verified `.arc` output.

```mermaid
flowchart LR
    Native["nativePC / rom<br/>(.arc + loose files)"]:::data --> Index["Archive index &<br/>index cache"]:::foundation
    Index --> InPlace["In-place readers<br/>(find, --client, GUI)"]:::application
    Native --> Extract["extract<br/>(entries + .arc.json)"]:::framework
    Extract --> Edit["Edited entry files"]:::external
    Extract --> Manifest["&lt;archive&gt;.arc.json<br/>(offsets + kept zlib)"]:::data
    Edit --> Pack["pack / replace"]:::framework
    Manifest --> Pack
    Pack --> Out["Output .arc<br/>(ARC / ARCC / ARCS)"]:::application
    Out --> Verify["verify<br/>(--recompress, --entries)"]:::foundation
```

## Parsing, resolution and round-trip rules

Every `.arc` file begins with an 8-byte header holding a 4-byte magic, a `u16` version (`DATA_VERSION` = `7`), and a `u16` entry or ID count:

- **`ARC\0`** stores uncompressed entry records followed by zlib-compressed entry payloads.
- **`ARCC`** enciphers both the entry record table and each entry's zlib payload with Blowfish in ECB mode using the PC client's key, reading each 8-byte block as two little-endian 32-bit words. Any non-block-aligned payload length is refused.
- **`ARCS`** stores no embedded files; it holds `u64` resource IDs referencing resources loaded from other archives.

When resolving a [client folder](../../reference/glossary.md#client-folder) from an argument or `DDON_CLIENT_DIR`, a `nativePC` directory that contains a `rom` folder indexes archives under `rom`, archives outside `rom` (such as `sa/DX9/*.arc`), and loose native files with recognised extensions (such as `usershader/DDOShaderPackage.mfx`). Passing a `rom` directory sets `rom` as the archive root and its parent as the native root.

To avoid re-reading thousands of archive headers on every run, the explorer maintains an index cache keyed by each archive's path, byte size, and modification time:

- `index --cache <file>` reads and updates a chosen cache file, reusing unchanged archive headers. Adding `--rescan` walks the folder again to discover newly added or removed archives and prints `added`, `removed`, and `changed` lines.
- `find` (`list`), `export --enrich`, `catalog export`, `names export`, and the GUI share a per-folder cache under `%LOCALAPPDATA%\ddon-client-explorer\index\` (or `$XDG_CACHE_HOME` / `$HOME/.cache`). Pass `--no-cache` to bypass it or `--rescan` to walk for newly added archives.

Archive [round-trip](../../reference/glossary.md#round-trip) fidelity relies on `<archive>.arc.json`, the [manifest](../../reference/glossary.md#manifest) written by `extract` beside each extracted folder:

- The manifest records the archive kind (`ARC`, `ARCC`, or `ARCS`), format `version`, and either `ids` (16-digit hex strings for `ARCS`) or `entries` (`path`, `type_id`, `quality`, and optional `offset`).
- When an entry's compressed bytes differ from fresh zlib recompression, the manifest stores a `stream` object containing the uncompressed content's `sha256` and the base64-encoded deciphered `zlib` stream. During `pack`, unchanged files reuse that stored stream byte for byte; modified files are recompressed afresh.
- Keeping every entry's `offset` preserves the original file layout, while dropping every `offset` lets `pack` lay the archive out afresh; `pack` refuses a manifest that sets `offset` on only some entries.

## Exporting, importing and editing

### Command line

Use `index` and `find` (aliased as `list`) to inspect what archives hold before extracting anything:

```powershell
ddon-client-explorer index --cache work\client.idx --rescan
ddon-client-explorer find "**/*.mod" --class rModel --archive "stage/*" --limit 25
```

`find` filters by optional entry glob or substring, `--class` (DTI class name, extension, or hex [type id](../../reference/glossary.md#type-id)), `--archive` glob or substring, and `--limit`, printing `<archive>\t<entry>\t<class>\t<size>`.

Many asset conversion commands (`model export`, `texture`, `font export`, `sound`, `motion export`, `camera export`, `navmesh export`, `navmesh import --like`) read archive entries directly in place when given `--client [<dir>]` (or `-c` on `navmesh` and `map`) and `--archive <arc>` (or `--arc <arc>` on `model export`) without extracting first:

```powershell
ddon-client-explorer texture "ui/00_icon/item00_ID.tex" --to png --client --archive "rom/ui/ui_icon.arc" -o work\icons
```

To unpack and rebuild archives on disk, pair `extract` with `pack`, or swap a single entry directly with `replace`:

```powershell
ddon-client-explorer extract "$env:DDON_CLIENT_DIR\rom\stage\st0100.arc" work\files
ddon-client-explorer pack work\files\st0100 --manifest work\files\st0100.arc.json -o work\out\st0100.arc
ddon-client-explorer replace "$env:DDON_CLIENT_DIR\rom\stage\st0100.arc" "scr/st0100/etc/st0100.lot" work\edited.lot -o work\out\st0100.arc
```

Passing `--filter <glob>` to `extract` writes only matching entries and omits `<archive>.arc.json`, because `pack` requires the full entry list. Verify round-trip integrity across loose files and archives with `verify`:

```powershell
ddon-client-explorer verify "$env:DDON_CLIENT_DIR" --layout pc --recompress --entries
```

`--recompress` tests whether each entry's zlib stream recompresses identically (`kept` reports streams that differ), and `--entries` decodes and re-encodes every archive entry by its [class](../../reference/glossary.md#class).

### Graphical interface

In `ddon-client-explorer-gui`, the **Tree** pane organises all class-known archived and loose entries by path:

- **Filters**: narrow records by **Class**, **Archive**, **Glob** pattern, and **Search** substring (with an inline `×` clear button).
- **Other files**: tick **Other files** to include unrecognised extensions (`.dds`, `.txt`, `.tags`, `.wmv`, `.hlp`) in the tree for raw extraction.
- **Dirty indicator**: records staged in the in-memory edit buffer display a `* ` prefix before their filename.
- **Batch context actions**: `Ctrl+Click` or `Shift+Click` to select multiple entries, then right-click a selection or folder to run **Extract Raw…**, **Extract Selected Raw…** / **Extract Folder Raw…**, **Batch Export Selected JSON…** / **Batch Export Folder JSON…**, **Batch Export Selected YAML…** / **Batch Export Folder YAML…**, **Batch Export Selected PNG…** / **Batch Export Folder PNG…**, or **Batch Export Selected WAV…** / **Batch Export Folder WAV…**.

## Visualisation, playback and inspection

Three raw inspection panes accompany every selected archive entry or loose file in [the window](../reference/window.md#the-panes):

- **Hex**: displays stored and decoded byte sizes and the containing archive, paged hex and ASCII output, **Previous page** / **Next page** controls, and an **Offset** box with **Jump** (`Enter`) to seek to a hex offset.
- **Fields**: pairs PC and PS4 schema field tables side by side (`record`, `field`, `kind`, `offset`, `width`, `PS4 offset`, `PS4 width`) with a live **Filter** box matching `record, field or kind`.
- **Dependencies**: expands the selected resource's dependency tree (`+ `) and provides clickable buttons that jump straight to resolved archive or loose entries.

## Limits and further reading

- `pack` and `replace` target PC client archives using the built-in PC Blowfish key; `ARCS` files can be packed from their `ids` manifest, while `replace` refuses `ARCS` files because they hold no entries.
- Partial `--filter` extractions omit `<archive>.arc.json` and cannot be repacked with `pack`.
- For full flag lists, see [Commands](../reference/commands.md#modding) and [The window](../reference/window.md#the-tree). For out-of-place mod building and safe archive patching, see [Modding and editing](modding-and-editing.md).
