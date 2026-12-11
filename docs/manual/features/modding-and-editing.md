# Modding and editing

`ddon-client-explorer` treats your [client folder](../../reference/glossary.md#client-folder) as read-only by default. Both the command-line [mod](../../reference/glossary.md#mod) workflow and the window's in-memory [edit buffer](../../reference/glossary.md#edit-buffer) validate edits, guard against stale client files with SHA-256 hashes, check [round-trip](../../reference/glossary.md#round-trip) tolerances and build patched [archives](../../reference/glossary.md#archive) into a separate output folder. Overwriting a client `.arc` file in place requires confirming a pre-flight check modal.

## At a glance

| Topic | Details |
| --- | --- |
| Mod manifest | `mod.json` (or `mod.yaml`), storing `client` build and per-entry `document`, optional `sidecar`, `archive`, `entry`, and `base_sha256` |
| Supported mod inputs | JSON/YAML documents, `.gui.json`/`.gui.yaml` screens, glTF/GLB (models, collisions, motions, cameras, navmeshes), PNG/DDS textures, BMFont descriptors, WAV/FLAC/OGG audio, extracted shader folders with `programs.json` |
| Check tolerances | `0.01` cm vertex position, `0.5` deg rotation, `0.01` cm translation, `32` of `255` texel channel delta |
| GUI mode | `ddon-client-explorer-gui`: **Changes** pane (Undo/Redo, field-level JSON diffs, validation jumps, **Save Mod…**, **Build Modded Archives…**, **Replace in Archive…**), **Command Palette** (`Ctrl+Shift+P`), **Activity Log** |
| CLI mode | `ddon-client-explorer`: `mod init`, `mod add`, `mod build`, `mod check`, `mod diff` |

## Parsing, resolution and round-trip rules

The diagram below answers how staged edits move through SHA-256 verification and tolerance checks to output archives. Solid arrows show the default read-only build and check flow, and the dashed arrow marks the explicitly confirmed in-place overwrite path; node colours mark read-only files and manifests (amber), user edits and output archives (green), build steps (blue), checks (purple), and guarded overwrite (red).

```mermaid
flowchart LR
    Client["Client archives<br/>(read-only)"]:::data --> Edit["Edit document / asset<br/>or GUI Changes buffer"]:::application
    Edit --> Manifest["mod.json<br/>(build + base_sha256)"]:::data
    Manifest --> Build["mod build /<br/>Build Modded Archives..."]:::framework
    Client --> Build
    Build --> Out["Separate output folder<br/>(patched .arc files)"]:::application
    Out --> Check["mod check<br/>(tolerances + byte-for-byte)"]:::foundation
    Build -. "Explicit modal + .bak" .-> Overwrite["Replace in Archive..."]:::refused
```

Every mod folder uses a `mod.json` (or `mod.yaml`) [manifest](../../reference/glossary.md#manifest), created by `mod init` or exported by `Save Mod…` and `mod diff`:

- **Build guard:** `mod.json` records `client` (the [client build](../../reference/glossary.md#client-build), such as `02030004`). Running with `--client-build` refuses a mismatch against the client folder's `dlinfo/versionlist`.
- **Base SHA-256 guard:** each entry in `files` records `base_sha256`, the lowercase hex SHA-256 of the unmodified client entry. `mod build` and the GUI's **Confirm Archive Overwrite** modal refuse to patch an entry whose current archive bytes differ from `base_sha256`.
- **Atomic failure:** if any edited file fails validation, lacks a matching entry, or fails its SHA-256 check, `mod build` writes no archives and exits `1` listing every finding.

When `mod check` (and GUI validation) compares a built archive against both the mod's edited sources and the original client archive, it enforces per-format rules:

- **Models** (`--position-tolerance`, default `0.01` cm): built vertex positions must stay within the configured distance of the glTF/GLB source.
- **Motions and cameras** (`--rotation-tolerance`, default `0.5` degrees; `--translation-tolerance`, default `0.01` cm): sampled rotations and translations must remain within tolerance.
- **Textures** (`--texel-tolerance`, default `32` of `255`): decoded texel channel differences must stay within the configured threshold.
- **Documents, collisions, navmeshes, sounds, fonts, GUI screens, and shader packages:** re-read and verified through round-trip comparison.
- **Unmodified entries and references:** every entry not named in `mod.json` is compared against the client archive byte for byte (`unchanged`), and newly introduced resource references are checked against the client index.

## GUI mode

![Changes pane displaying a staged +9 B edit on item_info.gmd with Valid status, field-level diff, export/build/replace buttons, and Activity Log](../../images/features/modding-and-editing.png)

*The **Changes** pane showing one staged edit (`ui/00_message/common/item_info.gmd`, `+9 B`, `Valid`), `base_sha256`, round-trip and validation status, field-level JSON diff, **Save Mod…**, **Build Modded Archives…**, **Replace in Archive…**, and the **Activity Log** panel below. Click the screenshot to open it in a pan-and-zoom lightbox; double-click to reset the fit.*

In `ddon-client-explorer-gui`, edits made through **Text**, **Table**, **2D**, **3D**, **Sound**, **Inspector**, or **Import…** actions accumulate in the in-memory edit buffer and are managed from the **Changes** workbench (`Alt+C`):

- **Opening and finding:** Use **Command Palette** (`Ctrl+Shift+P`) to jump directly to window actions, pane switches (`Alt+1`..`Alt+9`, `Alt+T`, `Alt+I`, `Alt+D`, `Alt+C`), exports, imports, copied CLI commands (`fields`, `gui deps`, `stage deps`, `stage export`, `enemy export`, `npc export`), game objects (`@` / `＠`), tree paths, and content matches (`?`, or `Ctrl+Shift+F`). Prefix queries with `>` for actions only; actions unavailable for the current selection stay visible with their refusal reason. Modified records in **Tree** carry a `* ` marker.
- **Viewing and inspecting:** The **Changes** staged entries table lists `Archive`, `Entry`, `Class`, `Delta` (byte size change), `Status` (`Valid`, `Warnings (N)`, or `Errors (N)`), and per-row **Inspect**, **Validate**, and **Revert Entry** buttons. Selecting a row displays `base_sha256`, byte size transition, round-trip summary, load findings, reference warnings, tolerance checks, and field-level JSON diffs. Toggle **View → Activity log** above the status bar to inspect up to 256 sequential `INFO`, `WARN`, and `ERROR` entries from background jobs, indexing/rescan notices, stage imports, and edit I/O events, with **Clear** and **Hide** controls.
- **Inline editing:** Full **Undo** (`Ctrl+Z`) and **Redo** (`Ctrl+Y` / `Ctrl+Shift+Z`) history applies across edits, alongside **Revert Entry** and **Revert All** in **Changes**. Clicking **Jump to field** or **Jump to document** on a validation error opens **Text** at the offending line or JSON pointer.
- **Interactive export, import and staging:**
  - **Save Mod…** writes `mod.json` and the staged edited documents, sidecars, or payloads to a new mod folder.
  - **Build Modded Archives…** builds and verifies patched `.arc` files into a separate output directory without touching your client folder.
  - **Replace in Archive…** opens the **Confirm Archive Overwrite** modal showing the target archive path on disk, affected entries with byte deltas and `base_sha256`, pre-flight SHA-256 and read-back verification status, and a **Create .bak backup before overwriting** checkbox. **Confirm Overwrite** remains disabled if any pre-flight check fails.

## CLI mode

Initialise a mod folder, register an edited file (computing `base_sha256` from the client folder automatically, or supplying `--base-sha256` offline), build patched archives into a separate directory, and verify them:

```powershell
ddon-client-explorer mod init -o work\mod
ddon-client-explorer mod add work\mod --archive "stage/st0100.arc" --entry "scr/st0100/etc/st0100.lot" --file st0100.lot.yaml
ddon-client-explorer mod build work\mod --client "$env:DDON_CLIENT_DIR\rom" -o work\built
ddon-client-explorer mod check work\mod work\built --client "$env:DDON_CLIENT_DIR\rom"
```

When an edited file uses a [sidecar](../../reference/glossary.md#sidecar) (such as glTF models, motions, cameras, navmeshes, or BMFont `.fnt` descriptors), pass `--sidecar <file>` to `mod add`. To convert already-patched archives back into a shareable source mod folder, run `mod diff`:

```powershell
ddon-client-explorer mod diff work\built --base "$env:DDON_CLIENT_DIR\rom" -o work\diff_mod --client-build 02030004 --to yaml
```

`mod` commands read client archives in place from `--client` / `--base` (or `DDON_CLIENT_DIR` on `mod init` and `mod add`) and write patched archives only to `-o <dir>`. For low-level archive patching or full-tree round-trip checks, pair with `check` (on documents), `replace` / `extract` / `pack`, or `verify`.

| Command | Key flags and options | Purpose |
| --- | --- | --- |
| `mod init` | `--client <dir>` (`--rom`), `-o <out>`, `--client-build <build>` | Create or update `mod.json` with the client build |
| `mod add` | `<folder>`, `--archive <arc>`, `--entry <entry>`, `--file <file>`, `--client <dir>` (`--rom`), `--sidecar <file>`, `--base-sha256 <hex>` | Register an edited file and its `base_sha256` in `mod.json` |
| `mod build` | `<folder>`, `--client <rom>`, `--effect <mfx>`, `-o <dir>` | Validate edits, verify `base_sha256`, and write patched `.arc` files |
| `mod check` | `<folder> <built>`, `--client <rom>`, `--effect <mfx>`, `--position-tolerance <cm>`, `--rotation-tolerance <deg>`, `--translation-tolerance <cm>`, `--texel-tolerance <delta>` | Verify built archives against tolerances and unmodified client bytes |
| `mod diff` | `<edited>`, `--base <rom>` (`--client`), `--archive <path>`, `-o <mod>`, `--to json\|yaml`, `--client-build <build>` | Extract differences between edited archives and client into a mod folder |

## Limits and further reading

- `mod diff` records entries whose [class](../../reference/glossary.md#class) has a [document](../../reference/glossary.md#document) form; modified entries without a document schema are reported as findings.
- `mod build` replaces existing entries in client archives and refuses duplicate replacements targeting the same `archive` and `entry`.
- See [Your first edit](../tutorials/first-edit.md), [Commands](../reference/commands.md#modding), and [The window](../reference/window.md#the-command-palette).
