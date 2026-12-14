# Documents, tables and text

`ddon-client-explorer` converts every schema-readable client resource to and from a universal JSON or YAML [document](../../reference/glossary.md#document) and enriches numeric IDs and resource paths with human-readable names. It also tracks editable classes via the [edit ledger](../../reference/glossary.md#edit-ledger) and provides both a virtualised spreadsheet and an inline JSON editor in the window.

## At a glance

| Topic | Details |
| --- | --- |
| Document formats | `.json`, `.yaml`, `.yml` (plus `<file>.pixels` sidecar for `rTexture` payloads) |
| Supported layouts | `pc` (32-bit PC client) and `ps4` (64-bit PS4 client) |
| Message & table formats | `rTbl2`, `XFS`, `rGUIMessage` (`.gmd`), `rMsgSet` (`.mss`), `rQuestTextData` (`.qtd`), `rLayout` (`.lot`), and `rTable`-style tables |
| GUI mode | `ddon-client-explorer-gui`: **Text** (inline JSON editor with validation jumps), **Table** (virtualised spreadsheet with search, column filters, sorting, and CSV/TSV export/import), and `?` global content search (`Ctrl+Shift+F`) |
| CLI mode | `ddon-client-explorer`: `export` (with `--enrich` and `--translation`), `import`, `check`, `fields`, `fields --edits`, `layouts` |
| Format reference | [rTbl2](https://ddon-research.github.io/ddon-data-s2/reference/formats/rtbl2/), [XFS](https://ddon-research.github.io/ddon-data-s2/reference/formats/xfs/), [rGUIMessage](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUIMessage/), [rMsgSet](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rMsgSet/), [rQuestTextData](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rQuestTextData/) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rTexture`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/mod/cm/m_cm01_00/m_cm01_00_00_BM.tex.json), [`rGUIMessage`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/MyRoom/ui/00_message/common/furniture_group_name.gmd.json), [`rMsgSet`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/clankyoten/ui/00_message/pawn/clan/ppm001.mss.json), [`rQuestTextData`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/quest/q00000001/ui/00_param/quest_text/q00000001_00.qtd.json), [`rLayout`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/stage/pd000/pd000_00/scr/pd/pd000/etc/pd000_00m00n_s04.lot.json).

## Parsing, resolution and round-trip rules

How does a binary client file become a document or spreadsheet row, pass validation, and return to binary form? Solid arrows show conversion and validation steps across the document contract; the dashed arrow shows optional [enrichment](../../reference/glossary.md#enrichment) from client tables and translations; node colours mark binary/document data (amber), conversion steps (blue), GUI/text editing (green), client tables and translations (teal), and validation checks (purple).

```mermaid
flowchart LR
    Bin["Binary client file<br/>(pc or ps4)"]:::data --> Export["export<br/>(--to json|yaml)"]:::framework
    Client["Client tables &<br/>translation CSV"]:::external -. "--enrich" .-> Export
    Export --> Doc["Document, or with --enrich<br/>a readable one"]:::data
    Doc --> Edit["Text editor /<br/>GUI Text or Table"]:::application
    Edit --> Check["check / Validate<br/>(schema + load findings)"]:::foundation
    Check --> Import["import<br/>(--layout pc|ps4)"]:::framework
    Import --> Out["Binary output<br/>(byte-identical if unedited)"]:::data
```

Every document exported by `export` follows a uniform envelope: the resource [class](../../reference/glossary.md#class) name, the binary [layout](../../reference/glossary.md#layout) (`pc` or `ps4`, printed by `layouts`), and a `data` tree containing every field under its schema name. When importing back with `import` or validating with `check`:

- **Layout preservation:** `import` and `check` use the layout named in the document unless overridden with `--layout pc|ps4`.
- **Exact round trip:** Exporting and re-importing a document without changes reproduces the original binary bytes in an exact [round trip](../../reference/glossary.md#round-trip), including [`rTbl2`](../../reference/glossary.md#rtbl2) headers and rows, self-describing [`XFS`](../../reference/glossary.md#xfs) object graphs, and message tables (`.gmd`, `.mss`, `.qtd`).
- **Load findings:** `check` (and GUI validation) writes the file in memory and runs class-level load checks, rejecting values that the client's loader would not accept even when they fit the JSON schema.

Not every binary region of a class has named scalar fields. `fields --edits` prints the [edit ledger](../../reference/glossary.md#edit-ledger), classifying every [byte field](../../reference/glossary.md#byte-field) across all schema-readable classes into four kinds:

- **[`payload`](../../reference/glossary.md#payload):** raw bytes edited through a dedicated media or interchange command named in the `Route` column (such as `sound import`, `model import`, or `texture`).
- **[`derived`](../../reference/glossary.md#derived-field):** bytes recomputed automatically by the writer from other fields (such as counts or sizes); edits to these bytes in a document are ignored.
- **[`by-files`](../../reference/glossary.md#by-files):** bytes preserved only for files holding values that the readable schema form cannot express; files without kept bytes are editable.
- **[`opaque`](../../reference/glossary.md#opaque-field):** bytes preserved verbatim with no named schema or interchange importer; classes with opaque fields report `no` in the `Editable` column, though their named fields can still be modified.

When `export` runs with `--enrich <client>` (either `nativePC` or `rom`), the explorer reads the client's tables, message files, and archive index and writes a document for reading: each name is a field beside the value it names, in the same record, and each field whose value is `null` is left out (an absent field reads as `null`). An item of `base/etc/itemlist.ipa.json`:

```json
{
  "item_id": 34,
  "item_id_name": "Healing Potion",
  "item_id_description": "Recovers a portion of the user's health.",
  "name_id": 0,
  "name_id_text": "Healing Potion",
  "flag": 5,
  "flag_names": ["FLAG_TYPE_SELL", "FLAG_TYPE_UNUSE_LOBBY"],
  "category": 1,
  "category_name": "CATEGORY_USE_ITEM",
  "params": [{ "kind_type": 1, "kind_type_name": "HP_RECOVER", "param1": 200, "param2": 0, "param3": 0 }],
  "vs_enemy": []
}
```

Each raw value stays; the field beside it is named after it:

| Value | Field beside it | Holds |
| --- | --- | --- |
| an enum value | `<field>_name` | its enumerator |
| a set of flags | `<field>_names` | each set flag's enumerator, as a list (including multi-word bitflags across AI pawn, skill, ability, FSM node, magic, navigation, weapon, stage and layout classes) |
| a message index or key (`mMsgIndex`, `mGmdIdx`) | `<field>_text` | the message's text |
| a stage, `stage_id`, quest, item, NPC, enemy, enemy group, named enemy, job, area, field area, spot, land, parameter, event or `(job, skill)` pair | `<field>_name` | its name |
| a stage number | `<field>_area_name` | its area's name |
| a `cResPath` | `<field>_path` | the resource's path in the archives |
| a derived index, hash, size, flag or decoded value | unprefixed key beside the field (`level`, `item_index`, `enemy_no`, `stage_id`, `path_crc`, `type_`, `type_name`, `category2_name`, `sub_category_name`, `unit_type_name`, `resource_name`, `function_id_type`, `pitch_or_linear_size`, `controls_key_door_mechanism`, `word_name`) | 1-based experience levels, 0-based table indices, unpacked item categories, `stage_id`, DTI and function type names, key/door mechanism flags, `rTexture` pitch/linear sizes, `cResPath` CRCs and type names, and decoded ASCII strings (`rMagicCommandWord`) |

An item's, an achievement's and a skill's name also write `<field>_description`, and a skill's name writes `<field>_command` for its command text. With `--translation <csv>`, a name's Japanese and English text follow it as `<name field>_japanese` and `<name field>_english`, a description field's translations follow as `<field>_description_japanese` and `<field>_description_english`, and `rGUIMessage` documents write parallel `messages_japanese` and `messages_english` arrays beside `messages`. `--place <path>` names where input folders outside `<rom>` (such as an extracted archive) sit inside the client folder (for example `stage/st0100`) so documents whose message files are named after their path resolve them. A number in a list is named by a list beside the list, one entry per element and `null` for an element without a name. `--no-cache` and `--rescan` control the shared archive index cache used to find `cResPath` targets.

The document writes `"enriched": true` only when at least one name or file-level annotation resolved, and is for reading only: `import` and `check` refuse it, naming `--enrich`. To edit a file, export it without `--enrich`; that document imports back byte for byte.

## GUI mode

![Table pane displaying rGUIMessage rows from item_info.gmd with gmd.csv translations, search and column filters, and CSV/TSV buttons](../../images/features/documents-tables-and-text.png)

*The **Table** pane open on `ui/00_message/common/item_info.gmd` (`rGUIMessage`, `[editable]`) with `gmd.csv` loaded in the **Translation** column, global **Search**, per-column filters, and **Copy CSV**, **Copy TSV**, **Export CSV…**, **Export TSV…**, and **Import CSV / TSV…** controls. Click the screenshot to open it in a pan-and-zoom lightbox; double-click to reset the fit.*

In `ddon-client-explorer-gui`, global string search and two specialised panes work together over documents and tables, staging every edit into the in-memory [edit buffer](../../reference/glossary.md#edit-buffer):

- **Opening and finding:** Load a client folder or archive and optionally open a translation CSV via **Open translation** in the toolbar. Press **Ctrl+Shift+F** (or click **Content search** on the toolbar or **Search content…** in **Tree**) to open the command palette in `?` global content search mode. A background indexer scans `.gmd`, `.mss`/`.msg`, and `.qtd`/`.qtx` strings along with enriched client names across the loaded client and translation CSV; picking a ranked result opens the file and jumps directly to the matching **Table** row or **Text** document.
- **Viewing and inspecting:**
  - **Text** (`Alt+3`): shows the exported JSON document with **Find…** (`Ctrl+F` with **Prev** / **Next** match stepping), **Copy text** (`Ctrl+Shift+C`), and a **Modified** byte delta readout.
  - **Table** (`Alt+T`): opens a virtualised spreadsheet for `rGUIMessage`, `rMsgSet`, `rQuestTextData`, every `rTbl2` and `XFS` class, plus 21 additional table classes including `rTable`-backed records and `rLayout` (`.lot`). It provides global **Search**, per-column filter boxes, clickable column headers for ascending (`^`) and descending (`v`) sorting, an edit-ledger badge with a collapsible **Edit ledger fields** list, enriched name badges, and clickable `-> <path> (<class>)` jump buttons for resolved `cResPath` references.
- **Inline editing:**
  - In **Text**, click **Edit JSON** to edit in a line-numbered buffer with **Validate**, **Apply** (`Ctrl+S`), **Cancel**, **Undo** (`Ctrl+Z`), **Redo** (`Ctrl+Y` / `Ctrl+Shift+Z`), and **Revert Entry**; clicking any validation error jumps the cursor directly to the offending line or JSON pointer.
  - In **Table**, edit scalar cells inline with `Enter` or multiline message text with `Ctrl+Enter`; edits apply immediately to the in-memory edit buffer.
- **Interactive export, import and staging:** Use **Import file…** in **Text** (or **Export JSON…** / **Export YAML…** from **Tree**, **Export**, or batch document exports, which write inline enrichment metadata directly), or use **Copy CSV**, **Copy TSV**, **Export CSV…**, **Export TSV…**, and **Import CSV / TSV…** directly in **Table** (which reads inline annotations without altering editable cells). Staged changes appear in **Changes** (`Alt+C`), where **Save Mod…**, **Build Modded Archives…**, or **Replace in Archive…** write your edits out.

## CLI mode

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

Unlike asset-specific exporters such as `texture` or `model export`, `export`, `import`, and `check` read extracted or loose files on disk rather than taking `--archive`; pair them with `extract`, `pack`, or `replace`, or register edited documents in a mod with `mod add`, `mod build`, and `mod check` to patch client archives out of place. `export --enrich` still reads the client's archives directly through the shared index cache.

| Command | Key flags and options | Purpose |
| --- | --- | --- |
| `export` | `<in…>`, `--to json\|yaml`, `-o <dir>`, `--layout pc\|ps4`, `--effect <mfx>`, `--enrich <rom>` (`--client`), `--translation <csv>`, `--place <path>`, `--no-cache`, `--rescan` | Convert binary client resources into JSON/YAML documents |
| `import` | `<in…>`, `-o <dir>`, `--layout pc\|ps4` | Write JSON/YAML documents back to binary files |
| `check` | `<in…>`, `--layout pc\|ps4` | Validate documents in memory against schema and load checks |
| `fields` | `[<class>…]`, `--format json\|md`, `--edits` | Print per-layout field tables or the class edit ledger |
| `layouts` | — | Print supported binary layouts (`pc` and `ps4`) |

## Limits and further reading

- **Table** inline editing modifies scalar and string fields backed by JSON pointers; composite array/struct cells are read-only and edited in **Text**.
- A document exported with `--enrich` is for reading: `import` and `check` refuse it. Export the file without `--enrich` to edit it.
- See [Check which classes can be edited](../how-to/check-editable-classes.md), [Commands](../reference/commands.md#modding), and [The window](../reference/window.md#the-panes).
