# Documents, tables and text

`ddon-client-explorer` converts every schema-readable client resource to and from a universal JSON or YAML [document](../../reference/glossary.md#document) and enriches numeric IDs and resource paths with human-readable names. It also tracks editable classes via the [edit ledger](../../reference/glossary.md#edit-ledger) and provides a spreadsheet editor and global string search in the window.

## At a glance

| Topic | Details |
| --- | --- |
| Document formats | `.json`, `.yaml`, `.yml` (plus `<file>.pixels` sidecar for `rTexture` payloads) |
| Supported layouts | `pc` (32-bit PC client) and `ps4` (64-bit PS4 client) |
| Message & table formats | `rTbl2`, `XFS`, `rGUIMessage` (`.gmd`), `rMsgSet` (`.mss`), `rQuestTextData` (`.qtd`), `rLayout` (`.lot`), and `rTable`-style tables |
| CLI commands | `export`, `import`, `check`, `fields`, `fields --edits`, `layouts` |
| GUI panes & search | **Text** (inline JSON editor), **Table** (virtualised spreadsheet), `?` global content search (`Ctrl+Shift+F`) |
| Format reference | [rTbl2](https://ddon-research.github.io/ddon-data-s2/reference/formats/rtbl2/), [XFS](https://ddon-research.github.io/ddon-data-s2/reference/formats/xfs/), [rGUIMessage](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUIMessage/), [rMsgSet](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rMsgSet/), [rQuestTextData](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rQuestTextData/) |

The diagram below traces how a binary client file becomes an enriched document or spreadsheet row, passes through validation, and returns to binary form. Solid arrows show conversion and validation steps across the document contract; the dashed arrow shows optional [enrichment](../../reference/glossary.md#enrichment) from client tables and translations.

```mermaid
flowchart LR
    Bin["Binary client file<br/>(pc or ps4)"]:::data --> Export["export<br/>(--to json|yaml)"]:::framework
    Client["Client tables &<br/>translation CSV"]:::external -. "--enrich" .-> Export
    Export --> Doc["Document + optional<br/>enriched section"]:::data
    Doc --> Edit["Text editor /<br/>GUI Text or Table"]:::application
    Edit --> Check["check / Validate<br/>(schema + load findings)"]:::foundation
    Check --> Import["import<br/>(--layout pc|ps4)"]:::framework
    Import --> Out["Binary output<br/>(byte-identical if unedited)"]:::data
```

## Parsing, resolution and round-trip rules

Every document exported by `export` follows a uniform envelope: the resource [class](../../reference/glossary.md#class) name, the binary [layout](../../reference/glossary.md#layout) (`pc` or `ps4`, printed by `layouts`), and a `data` tree containing every field under its schema name. When importing back with `import` or validating with `check`:

- **Layout preservation**: `import` and `check` use the layout named in the document unless overridden with `--layout pc|ps4`.
- **Exact round trip**: Exporting and re-importing a document without changes reproduces the original binary bytes identically, including `rTbl2` headers and rows, self-describing `XFS` object graphs, and message tables (`.gmd`, `.mss`, `.qtd`).
- **Load findings**: `check` (and GUI validation) writes the file in memory and runs class-level load checks, rejecting values that the client's loader would not accept even when they fit the JSON schema.

Not every binary region of a class has named scalar fields. `fields --edits` prints the [edit ledger](../../reference/glossary.md#edit-ledger), classifying every [byte field](../../reference/glossary.md#byte-field) across all schema-readable classes into four kinds:

- **[`payload`](../../reference/glossary.md#payload)**: raw bytes edited through a dedicated media or interchange command named in the `Route` column (such as `sound import`, `model import`, or `texture`).
- **[`derived`](../../reference/glossary.md#derived-field)**: bytes recomputed automatically by the writer from other fields (such as counts or sizes); edits to these bytes in a document are ignored.
- **[`by-files`](../../reference/glossary.md#by-files)**: bytes preserved only for files holding values that the readable schema form cannot express; files without kept bytes are editable.
- **[`opaque`](../../reference/glossary.md#opaque-field)**: bytes preserved verbatim with no named schema or interchange importer; classes with opaque fields report `no` in the `Editable` column, though their named fields can still be modified.

When `export` runs with `--enrich <client>` (either `nativePC` or `rom`), the explorer reads the client's tables, message files, and archive index to write an `enriched` section alongside `data` (ignored by `import`). Enrichment resolves:

- **Named game IDs**: stage, quest, item, NPC, enemy, enemy group, named enemy, job, area, stage-area, field area, spot, and land IDs, plus message indices (`mMsgIndex`, `mGmdIdx`).
- **Enums and `cResPath` targets**: enum integer values mapped to their enumerators, and `cResPath` references resolved to their resource class, archive entry path, and relative document path.
- **Translations and caching**: `--translation <csv>` attaches Japanese and English translation text beside each resolved name, while `--no-cache` and `--rescan` control the shared archive index cache used to resolve `cResPath` targets.

## Exporting, importing and editing

### Command line

Export one file or walk a folder to JSON or YAML, optionally enriching references with client names and a translation CSV:

```powershell
ddon-client-explorer export work\files\st0100 --to yaml --enrich "$env:DDON_CLIENT_DIR\rom" --translation work\translation.csv -o work\docs
```

To inspect schema offsets or editability before changing fields, query `fields` or `fields --edits`:

```powershell
ddon-client-explorer fields rItemList --format md
ddon-client-explorer fields --edits rGUIMessage
```

Validate edited documents in memory with `check`, then convert them back to binary files with `import`:

```powershell
ddon-client-explorer check work\docs
ddon-client-explorer import work\docs --layout pc -o work\rebuilt
```

### Graphical interface

In `ddon-client-explorer-gui`, two panes specialise in document and table editing, both staging changes into the in-memory [edit buffer](../../reference/glossary.md#edit-buffer):

- **Text pane**: displays the exported document with **Copy text** (`Ctrl+Shift+C`), **Edit JSON**, **Import file…**, **Undo** (`Ctrl+Z`), **Redo** (`Ctrl+Y` / `Ctrl+Shift+Z`), **Revert Entry**, **Find…** (`Ctrl+F` with **Prev** / **Next** match stepping), and a **Modified** byte delta readout. Inside **Edit JSON**, the editor provides a line-number gutter, **Validate**, **Apply** (`Ctrl+S`), and **Cancel**; clicking any validation error jumps the cursor directly to the offending line or JSON pointer.
- **Table pane**: opens a virtualised spreadsheet for `rGUIMessage`, `rMsgSet`, `rQuestTextData`, every `rTbl2` and `XFS` class, plus 21 additional table classes including `rTable`-backed records and `rLayout` (`.lot`). It provides:
  - global **Search** and per-column filter boxes;
  - clickable column headers for ascending (`^`) and descending (`v`) sorting;
  - inline cell editing for single-line scalars (`Enter`) and multiline message text (`Ctrl+Enter`);
  - **Copy CSV**, **Copy TSV**, **Export CSV…**, **Export TSV…**, and **Import CSV / TSV…**;
  - an edit-ledger badge and collapsible **Edit ledger fields** list;
  - enriched name badges and clickable `-> <path> (<class>)` jump buttons for resolved `cResPath` references.

## Visualisation, playback and inspection

Press **Ctrl+Shift+F** (or click **Content search** on the toolbar or **Search content…** in **Tree**) to open the command palette in `?` global content search mode. A background indexer scans `.gmd`, `.mss`/`.msg`, and `.qtd`/`.qtx` strings along with enriched client names across the loaded client and translation CSV. Typing multi-term queries ranks matching entries by prefix and length; picking a result selects the file and jumps directly to the matching **Table** row (or **Text** document).

## Limits and further reading

- **Table** inline editing modifies scalar and string fields backed by JSON pointers; composite array/struct cells are read-only and edited in **Text**.
- `export --enrich` writes the `enriched` section only for inspection; `import` ignores `enriched`, so editing enriched names does not alter binary output.
- See [Check which classes can be edited](../how-to/check-editable-classes.md), [Commands](../reference/commands.md#modding), and [The window](../reference/window.md#the-panes).
