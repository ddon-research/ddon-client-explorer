# Archives and containers

Dragon's Dogma Online stores nearly all client assets inside `.arc` [archives](../../reference/glossary.md#archive) alongside loose files in the native client tree. `ddon-client-explorer` indexes, searches, reads in place, extracts, repacks, and verifies every `.arc` variant without modifying your [client folder](../../reference/glossary.md#client-folder) unless you explicitly direct output elsewhere or confirm an overwrite.

## At a glance

| Topic | Details |
| --- | --- |
| Container variants | `ARC\0` (plain), `ARCC` (Blowfish-ECB enciphered), `ARCS` (64-bit resource ID lists) |
| Compression and cipher | Zlib deflate streams per entry; Blowfish in ECB mode (little-endian 32-bit word halves per 8-byte block) on `ARCC` entry records and data |
| Client roots | `nativePC` indexes `rom`, archives outside `rom` (such as `sa/DX9/*.arc`), and loose native files (such as `usershader/DDOShaderPackage.mfx`); `rom` indexes archives under `rom` (and resolves its parent as `native`) |
| GUI mode | `ddon-client-explorer-gui`: **Tree** (with class/archive/glob/search filters, **Other files**, and `* ` dirty markers), **Hex**, **Fields**, **Dependencies**, single/multi-selection/folder batch actions, and out-of-place or guarded archive patching via **Changes** |
| CLI mode | `ddon-client-explorer`: `index`, `find` (`list`), `extract`, `pack`, `replace`, `verify`, plus `--client` (`-c` on `map` and `navmesh`) and `--archive` / `--arc` for archive-direct reads |
| Format reference | [Archive (`.arc`)](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/), [Archives](https://ddon-research.github.io/ddon-data-s2/explanation/resources/archives/), [rArchive](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/archive-and-container/rArchive/) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rArchive`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/base.arc.json).

## Parsing, resolution and round-trip rules

The diagram below shows how the explorer resolves a client folder into an index, reads entries in place, and rebuilds byte-identical archives through extraction manifests. Arrows represent data flow from client storage through indexing or extraction back to verified `.arc` output; node colours mark client storage and manifests (amber), indexing and verification (purple), in-place readers and output archives (green), extraction and packing commands (blue), and edited files on disk (teal).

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

## GUI mode

![Tree pane expanded to wp300014.mod in character_edit.arc with the Hex pane displaying decoded MOD bytes](../../images/features/archives-and-containers.png)

*The **Tree** pane on the left with `obj` expanded, and the **Hex** pane on the right displaying decoded `MOD` bytes (`36656 stored bytes, 77856 decoded bytes in character_edit.arc`) for `obj/wp/wp300/wp300014/model/wp300014.mod`. Click the screenshot to open it in a pan-and-zoom lightbox; double-click to reset the fit.*

In `ddon-client-explorer-gui`, the **Tree** pane and raw inspection tabs browse, decode, and extract archive contents without modifying the client folder:

- **Opening and finding:** Use **Open client folder** (`Ctrl+O`), **Open archive** (`Ctrl+Shift+O`), drag-and-drop, or `DDON_CLIENT_DIR` to load a client folder or single `.arc`. Narrow the **Tree** (`Alt+1`) with **Class** and **Archive** drop-downs, **Glob** patterns (such as `**/*.mod`), and **Search** substrings (with an inline `×` clear button). Tick **Other files** to include unrecognised extensions (`.dds`, `.txt`, `.tags`, `.wmv`, `.hlp`) for raw extraction, or click **Search content…** (`Ctrl+Shift+F`) to search indexed game text and enriched names across archives. **Back** (`Alt+Left`) and **Forward** (`Alt+Right`) step through recent selections.
- **Viewing and inspecting:** Every selected archive entry or loose file opens three raw panes in [the window](../reference/window.md#the-panes):
  - **Hex** (`Alt+8`): displays stored and decoded byte sizes and the containing archive, paged hex and ASCII output, **Previous page** / **Next page** controls, and an **Offset** box with **Jump** (`Enter`).
  - **Fields** (`Alt+7`): pairs PC and PS4 schema field tables side by side (`record`, `field`, `kind`, `offset`, `width`, `PS4 offset`, `PS4 width`) with a live **Filter** box matching `record, field or kind`.
  - **Dependencies** (`Alt+9`): expands the selected resource's dependency tree (`+ `) and provides clickable buttons that jump straight to resolved archive or loose entries.
- **Inline editing:** Edits staged from **Text**, **Table**, **2D**, **3D**, **Sound**, or **Inspector** mark modified archive records with a `* ` prefix in **Tree** and queue them in the in-memory edit buffer.
- **Interactive export, import and staging:** Use `Ctrl+Click` or `Shift+Click` to select multiple entries, then right-click an entry, multi-selection, or folder to run **Extract Raw…**, **Extract Selected Raw…** / **Extract Folder Raw…**, **Batch Export Selected JSON…** / **Batch Export Folder JSON…**, **Batch Export Selected YAML…** / **Batch Export Folder YAML…**, **Batch Export Selected PNG…** / **Batch Export Folder PNG…**, or **Batch Export Selected WAV…** / **Batch Export Folder WAV…**. To write changes out, use **Save Mod…** or **Build Modded Archives…** in **Changes** (`Alt+C`), or confirm **Replace in Archive…** for a single guarded archive update.

## CLI mode

Use `index` and `find` (aliased as `list`) in `ddon-client-explorer` to inspect archives before extracting anything:

```powershell
ddon-client-explorer index --cache work\client.idx --rescan
ddon-client-explorer find "**/*.mod" --class rModel --archive "stage/*" --limit 25
```

`find` filters by optional entry glob or substring, `--class` (DTI class name, extension, or hex [type id](../../reference/glossary.md#type-id)), `--archive` glob or substring, and `--limit`, printing `<archive>\t<entry>\t<class>\t<size>`.

Many asset conversion commands (`model export`, `render`, `texture`, `font export`, `sound`, `motion export`, `camera export`, `map export`, `navmesh export`, `navmesh import --like`) read archive entries directly in place when given `--client [<dir>]` (or `-c` on `map` and `navmesh`) and `--archive <arc>` (or `--arc <arc>` on `model export` and `render`) without extracting first:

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

`--recompress` tests whether each entry's zlib stream recompresses identically (`kept` reports streams that differ), and `--entries` decodes and re-encodes every archive entry by its [class](../../reference/glossary.md#class). For multi-file mod packaging instead of manual `extract` and `pack`, use `mod init`, `mod add`, `mod build`, and `mod check`.

| Command | Key flags and options | Purpose |
| --- | --- | --- |
| `index` | `--dir <dir>` (`--client`), `--cache <file>`, `--rescan` | Index archives and print extension counts |
| `find` (`list`) | `[<pattern>]`, `--class <name>`, `--archive <glob>`, `--client <dir>` (`--dir`, `--rom`), `--limit <n>`, `--no-cache`, `--rescan` | Search the archive index for matching entries |
| `extract` | `<rom\|arc> <out>`, `--filter <glob>` | Inflate entries to disk and write `<archive>.arc.json` |
| `pack` | `<folder>`, `--manifest <arc.json>`, `-o <arc>` | Rebuild an archive from extracted files and its manifest |
| `replace` | `<arc> <entry> <file>`, `-o <arc>` | Write a copy of an archive with one entry replaced |
| `verify` | `<folder>`, `--layout pc\|ps4`, `--recompress`, `--entries` | Check round-trip fidelity across loose files and archives |
| Global / archive-direct | `--client-build <build>`, `--client [<dir>]` (`-c`), `--archive <arc>` (`--arc`) | Enforce build match and read archived entries in place |

## Limits and further reading

- `pack` and `replace` target PC client archives using the built-in PC Blowfish key; `ARCS` files can be packed from their `ids` manifest, while `replace` refuses `ARCS` files because they hold no entries.
- Partial `--filter` extractions omit `<archive>.arc.json` and cannot be repacked with `pack`.
- For full flag lists, see [Commands](../reference/commands.md#modding) and [The window](../reference/window.md#the-tree). For out-of-place mod building and safe archive patching, see [Modding and editing](modding-and-editing.md).
