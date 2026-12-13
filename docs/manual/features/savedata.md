# Save data and character edit presets

`ddon-client-explorer` reads and writes PC save files (`savedata.dat`) and character-edit preset files (`edit\editdata<n>.dat`) as structured JSON with SHA-1 verification and byte-exact [round-trip](../../reference/glossary.md#round-trip) fidelity.

## At a glance

| Topic | Details |
| --- | --- |
| Primary inputs | PC `savedata.dat` (`SAVEDATA_TYPE_MAIN`) and `edit\editdata<n>.dat` (`SAVEDATA_TYPE_EDIT`) |
| Container and integrity | 64-byte (`0x40`) `sSavedata` header, SHA-1 digest over `data_size` bytes, sorted uninverted CRC-32 (`!crc32`) key hashes, and preserved `tail` padding |
| Decoded payload | Key-indexed settings, input bindings, tutorial and launcher state, and character-creation presets up to `DATA_VERSION` `0x100_001A` (`PAD_INFO_VERSION` `0x100_0008`, `KEY_CONFIG_VERSION` `0x100_0005`, `ELFMIMI_VERSION` `0x100_0016`) |
| GUI mode | No dedicated GUI viewer for local `.dat` save files; character-edit archive resources remain inspectable and editable in **Tree** and **Objects** |
| CLI mode | `ddon-client-explorer`: `savedata export`, `savedata import` |
| Format reference | [rCharacterEdit](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-other/rCharacterEdit/), [frameworks](https://ddon-research.github.io/ddon-data-s2/explanation/architecture/frameworks/) |

## Parsing, resolution and round-trip rules

The diagram below traces how `savedata export` and `savedata import` read a `.dat` save file, verify its SHA-1 digest, separate read-only decoded fields from the editable `file` object, and write back byte-identical output. Arrows show data flow from the `.dat` container through JSON export and back; node colours mark save files and binary structures (amber), SHA-1 verification (purple), and `savedata` conversion steps (blue).

```mermaid
flowchart LR
    Dat["savedata.dat / editdata&lt;n&gt;.dat"]:::data --> Header["64-byte sSavedata header (0x40)"]:::data
    Header --> Digest["SHA-1 digest over data_size bytes"]:::foundation
    Header --> Keys["Sorted uninverted CRC-32 entries + tail"]:::data
    Digest --> Json["savedata export JSON<br/>(digest_matches, decoded, file)"]:::framework
    Keys --> Json
    Json --> Import["savedata import<br/>(reads file; ignores decoded and digest_matches)"]:::framework
    Import --> Out["Byte-identical .dat output"]:::data
```

- **Header and integrity:** The 64-byte (`0x40`) `sSavedata` header records entry metadata and a SHA-1 digest over `data_size` payload bytes read as five native `u32` words. `savedata export` checks that digest and records the result in `digest_matches`.
- **Key table layout:** Entries are indexed by uninverted CRC-32 (`!crc32`) key hashes sorted in ascending hash order. The explorer preserves unwritten doubling-buffer padding (`tail`) verbatim alongside the raw entry stream.
- **Main save data (`savedata.dat`):** Decodes `DATA_VERSION`, `DATA_BODY`, `DATA_LAUNCHER_VERSION`, `DATA_LAUNCHER_BODY`, `OPTION_SYS`, `mKeyJobLinks`, `mLookOpMovie`, `mIsFirstOption`, `mFinishTutorial`, `mLatestTutorial`, `mIsFirstTalkEnd`, `sPadExt` `PadInfoList`, `sInputManager` `InputKeyConfig`, `SubTitle`, and `Detail`.
- **Character edit presets (`edit\editdata<n>.dat`):** Decodes `cStorageDataBase::UserHeader` under `_UserHeader_` and `EditBody` face, body, makeup, and `mElfmimi` fields.
- **Lossless write-back:** `savedata export` separates read-only inspection data (`digest_matches`, `decoded`) from the editable `file` representation. `savedata import` reads `file`, recomputes the SHA-1 digest, and ignores `decoded` and `digest_matches` so unmodified entries and `tail` bytes round-trip byte for byte.

## GUI mode

Local `.dat` save files (`savedata.dat` and `edit\editdata<n>.dat`) do not have a dedicated GUI viewer; inspect and edit them through the CLI commands below. Character-edit resources shipped inside client archives (such as `.edt` and palette files) remain browsable and editable through **Tree** and **Objects**.

## CLI mode

Export a save file or character preset to JSON, then write edits back to `.dat`:

```powershell
ddon-client-explorer savedata export path\to\savedata.dat -o savedata.json
ddon-client-explorer savedata import savedata.json -o path\to\savedata.dat
```

| Command | Key flags and options | Purpose |
| --- | --- | --- |
| `savedata export` | `<file>`, `-o <json>` | Parse a PC save or edit preset into JSON with `digest_matches`, `decoded`, and `file` |
| `savedata import` | `<json>`, `-o <file>` | Serialise `file` back into a `.dat` save or preset and update its SHA-1 digest |

## Limits and further reading

- Only PC `savedata.dat` and `edit\editdata<n>.dat` containers are decoded; unrecognised key entries stay intact inside `file` and round-trip unchanged.
- See [Commands](../reference/commands.md#inspection-and-server) for the full CLI surface and [Documents, tables and text](documents-tables-and-text.md) for archived game-table formats.
