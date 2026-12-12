# Commands

Every command of `ddon-client-explorer`, grouped as `ddon-client-explorer --help` lists them. `ddon-client-explorer <command> --help` prints a command's options in full; this page says what each command is for and what it writes. Most output flags accept `-o` as a short form of `--out`. The meaning of a file kind or a value is on the [client data site](https://ddon-research.github.io/ddon-data-s2/).

## The client folder

Most commands read the [client folder](../../reference/glossary.md#client-folder): from an argument where the command takes one, else from the `DDON_CLIENT_DIR` variable. Either the native folder (`nativePC`) or the `rom` folder in it works; opening `nativePC` also indexes archives outside `rom` (such as `sa/DX9/*.arc`) and loose native files (such as `usershader/DDOShaderPackage.mfx`), whereas opening `rom` indexes only `rom`. The explorer never writes into the client folder.

The global option `--client-build <build>`, before or after the command, names the [client build](../../reference/glossary.md#client-build) the files are of (`02030004`); a run is refused where it disagrees with the client folder's own.

Export and conversion commands that take an input file (`model export`, `texture`, `font export`, `sound`, `motion export`, `camera export`, `map export`, `navmesh export`, and `navmesh import --like`) also accept `--client [<dir>]` (`-c` as a short form on `map` and `navmesh`), alongside `--archive <arc>` (or `--arc <arc>` on `model export`), to read entries directly from the client's archives when the input path is not a local file.

## Modding

A [mod](../../reference/glossary.md#mod) is a folder of edited files and its manifest `mod.json` ([your first edit](../tutorials/first-edit.md#5-write-the-mods-manifest-and-build-the-archive) writes one).

| Command | What it does |
| --- | --- |
| `mod init [--client <dir>] -o <out>` | Creates or updates `mod.json` in `<out>` with the [client build](../../reference/glossary.md#client-build). |
| `mod add <folder> --archive <arc> --entry <entry> --file <file> [--client <dir>] [--sidecar <file>] [--base-sha256 <hex>]` | Adds or updates an edited entry in `mod.json`, computing `base_sha256` from the client folder when available (or taking `--base-sha256`). |
| `mod build <mod> --client <rom> [--effect <mfx>] -o <dir>` | Reads each edited file through its import (a JSON/YAML [document](../../reference/glossary.md#document), a `.gui.json`/`.gui.yaml` screen document, a glTF/GLB model, collision, motion list or camera list with its [sidecar](../../reference/glossary.md#sidecar), a PNG or DDS texture, a BMFont descriptor with its sidecar, a WAV/FLAC/OGG sound, or an extracted shader package folder with `programs.json`), checks the client's entry against the manifest's SHA-256, and writes each edited [archive](../../reference/glossary.md#archive) into `<dir>`. Writes nothing when anything is wrong. |
| `mod check <mod> <dir> --client <rom> [--effect <mfx>] [tolerances]` | Checks the archives `mod build` wrote: each edited entry against its file (a model's vertices within 0.01 cm, a motion's or camera list's rotations within 0.5 degrees and translations within 0.01 cm, a texture's texels within 32 of 255, and round-trip read-back for documents, collisions, sounds, fonts, GUI screens and shader packages), and every other entry against the client's, byte for byte. |
| `mod diff <arc\|dir> --base <rom> [--archive <path>] -o <mod> --client-build <build> [--to json\|yaml]` | Writes the mod that rebuilds edited archives: each entry that differs from the client's as a document, and the manifest. For a single archive, `--archive` sets its path under `rom`. |
| `extract <rom\|arc> <out> [--filter <glob>]` | Writes every entry of each archive, one folder per archive, and beside each folder its manifest (`<archive>.arc.json`), which `pack` needs. |
| `pack <folder> --manifest <arc.json> -o <arc>` | Writes an archive from an extracted folder and its manifest: the same bytes for an unchanged folder; an edited file compressed afresh. |
| `replace <arc> <entry> <file> -o <arc>` | Writes a copy of an archive with one entry's content replaced, under its own cipher. |
| `export <in…> --to json\|yaml -o <dir> [--layout pc\|ps4] [--effect <mfx>] [--enrich <rom> [--translation <csv>] [--no-cache] [--rescan]]` | Writes each file of a known [class](../../reference/glossary.md#class) as a document naming its class and [layout](../../reference/glossary.md#layout). `--effect` names `rMaterial` states beside their values; `--enrich` writes a document for reading: beside each stage, quest, item, NPC, enemy, job, area, spot and land number, message index, enum value and `cResPath`, a field with its name, text, enumerators or resource path (with `--translation` adding CSV text and `--no-cache`/`--rescan` controlling the index cache), and no `null` field; `import` and `check` refuse such a document ([Documents, tables and game text](../features/documents-tables-and-text.md#parsing-resolution-and-round-trip-rules)). |
| `import <in…> -o <dir> [--layout pc\|ps4]` | Writes each document back to its file, byte for byte, in its layout or `--layout`. |
| `check <in…> [--layout pc\|ps4]` | Writes each document in memory only and reports each problem with its place in the document, including a value the game's load would not take. Exits 1 on any. |

## 3D and scenes

| Command | What it does |
| --- | --- |
| `model export <mod> [--effect <mfx>] [--mrl <mrl>] [--tex-root <dir>] [--client [<folder>]] [--arc <archive>] [--layout pc\|ps4] [--montage <dmt>] [--color <n>] [--model-parts <n>] [--edit <edt> [--edit-part <part>] [--palettes <arc>] [--palette-variants]] [--status own\|erosion\|stone\|freeze\|fire-damage\|blood-stain] [--strict \| --strict-applied] -o <gltf\|glb>` | Writes a model as glTF 2.0 with its skeleton, materials and textures, optional colour-set, character-edit palette or runtime status material presets, and a sidecar. With `--client`, resolves loose or archived `.mod` paths and textures through the client's archives and ends with a [completeness](../../reference/glossary.md#completeness) line ([Export a model to glTF](../how-to/export-a-model.md)). |
| `model import <gltf\|glb> --sidecar <ddon.json> [--effect <mfx>] -o <mod>` | Builds the model again, byte for byte where nothing was edited, with a `note` line for each change beyond the document's values. |
| `render <mod\|gltf\|glb> -o <png> [--size N] [--layout pc\|ps4] [--effect <mfx>] [--client [<folder>]] [--arc <archive>]` | Draws a model into a PNG image, through a camera fitted to it. |
| `motion export <lmt…> --model <gltf\|glb\|none> [--motions <i,j,…>] [--root travel\|in-place] [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <gltf\|glb>` / `motion import <gltf\|glb> --sidecar <ddon-motion.json> --out-dir <dir>` | Motion lists as glTF animations on a model's skeleton (from local files or the client's archives), and back ([Export and import a motion](../how-to/export-a-motion.md)). |
| `camera export <lcm…> [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <gltf\|glb>` / `camera import <gltf\|glb> --sidecar <ddon-camera.json> --out-dir <dir>` | Camera lists as animated glTF cameras (from local files or the client's archives), and back ([Export a camera, collision or navmesh to glTF](../how-to/export-camera-and-collision.md)). |
| `collision export <sbc\|col> [--layout pc\|ps4] -o <gltf\|glb>` / `collision import <sbc\|col> <gltf\|glb> [--layout pc\|ps4] -o <sbc\|col>` | A collision mesh or object collision as glTF, a colour per collision material, and edited geometry back with updated bounds and BVH trees ([Export a camera, collision or navmesh to glTF](../how-to/export-camera-and-collision.md)). |
| `navmesh export <nav> [-c|--client [<folder>]] [--archive <arc>] [--layout pc\|ps4] [--glb] [-o <gltf\|glb>]` / `navmesh import <gltf\|glb> [--like <nav>] [--sidecar <ddon-navmesh.json>] [-c|--client [<folder>]] [--archive <arc>] [--layout pc\|ps4] [-o <nav>]` | A navigation mesh (`rNavigationMesh`) as glTF/GLB with a `.ddon-navmesh.json` sidecar, and edited geometry back ([Export a camera, collision or navmesh to glTF](../how-to/export-camera-and-collision.md)). |
| `stage deps <number> [--client <dir>] [--json] [--strict \| --strict-applied]` / `stage export <number> [--client <dir>] [--strict \| --strict-applied] -o <dir>` / `stage import <scene.gltf> --client <rom> --client-build <build> -o <mod>` / `stage events <number> [--client <dir>] [--json]` | A stage's dependency tree; the stage as one glTF scene of its scenery, objects and collision; an edited scene back as a mod (moved objects, edited models and edited collisions; [Export and import a stage](../how-to/export-a-stage.md)); and the events invoked by the stage's FSMs. |
| `npc export <id> [--look <n>] [--client <folder>] [--strict \| --strict-applied] -o <dir>` | A non-player character as the game draws one of its looks: each model, and one scene that puts them together ([Export an NPC or enemy to glTF](../how-to/export-an-npc-or-enemy.md)). |
| `enemy export <id> [--montage <n>] [--erosion idle\|active] [--client <folder>] [--strict \| --strict-applied] -o <dir>` | An enemy as the game draws it when it appears, with its motions and optional active-erosion scale ([Export an NPC or enemy to glTF](../how-to/export-an-npc-or-enemy.md)). |
| `event list [--rom <folder>]` / `event resolve [<event>] [--timeline <sdl>]... [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--json] [--strict \| --strict-applied]` / `event export [<event>] -o <dir\|gltf\|glb> [--client <folder>] [--archive <arc>]... [--timeline <sdl>]... [--stage] [--audio] [--strict \| --strict-applied]` | Lists the client's events; resolves an event's `.sdl` timelines and assets; or exports timeline JSON, animated glTF/GLB cutscenes (`uOfsMotionCamera`, actors, `KHR_lights_punctual` lights, optional `--stage`), WebVTT subtitles (`.vtt`) and audio cues (plus 16-bit PCM WAVs with `--audio`). |

## 2D, GUI and audio

| Command | What it does |
| --- | --- |
| `texture <in…> --to dds\|png [--mip <n>] [--coverage colour\|alpha] [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <dir>` | Converts textures to DDS, or one mip level (`0` by default) to PNG with `<png>.json` holding its pixels' hash beside it; reads local `.tex` files or archived paths with `--client`. |
| `texture <dds\|png…> --from dds\|png --like <tex> [--coverage colour\|alpha] [--layout pc\|ps4] -o <tex>` | Writes a texture with its pixels from a DDS or from PNG files; a PNG still equal to its recorded hash gives back the original's bytes ([Export and import a texture](../how-to/export-a-texture.md)). |
| `font export <gfd\|bft…> [--file 0\|1] [--pages] [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <dir>` / `font import <fnt> --sidecar <ddon.json> [--pages <dir>] [--layout pc\|ps4] -o <gfd\|dir>` | A GUI font (`.gfd`) or launcher browser font (`.bft`) as an AngelCode BMFont with PNG pages (from local files or the client's archives), and back ([Export and import a font](../how-to/export-a-font.md)). |
| `gui deps <path> [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--language <xxx>] [--json] [--strict \| --strict-applied]` / `gui render <path> [--sequence <name>] [--frame <n>] [--size <W>x<H>] [--hide <instance>]... [--text <object>=<string>]... [--message <object>=<package>:<key>]... [--background <RRGGBBAA>] -o <png>` / `gui export <path> -o <dir> [--sprites] [--yaml]` / `gui import <gui> <doc> -o <gui>` | A screen's dependency tree, a rendered frame PNG, editable JSON/YAML screen documents (with optional atlas sprite PNG cuts) and compilation back to `.gui` ([Inspect and render a GUI screen](../how-to/inspect-and-render-a-screen.md)). |
| `map export <target> [-c|--client [<folder>]] [--floor <n>] [--variant <n>] [--markers] [--tile-side <px>] [--layout pc\|ps4] [-o <png>]` | Stitches a stage or map's floor tiles (`rGUIMapSetting`) into a PNG image, optionally drawing `rMapSpotData` and `rFieldMapData` markers (`--markers`). |
| `sound <in…> --to wav\|flac [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <dir>` | Converts sound waves (`.xsew`) and streams (`.sngw`) to WAV or FLAC, reading local files or archived paths with `--client`. |
| `sound import <wav\|flac\|ogg> --like <original> [--layout pc\|ps4] -o <file>` | Writes a sound back in the original's format, keeping its chunks and key ([Replace a sound](../how-to/replace-a-sound.md)). |
| `shader extract <spkg> -o <dir> [--disasm] [--fxc <fxc>] [--layout pc\|ps4] [--client [<folder>]]` / `shader pack <spkg> <dir> -o <spkg>` / `shader replace <spkg> <index> <file> -o <spkg>` | A shader package's programs as files (optionally matching client material requests into `programs.json`), and back ([Inspect and translate shaders](../how-to/inspect-and-translate-shaders.md)). |
| `shader hlsl <spkg> [--program <n>] -o <dir> [--fxc <fxc>] [--layout pc\|ps4]` / `shader naga <spkg> [-o <dir>] [--layout pc\|ps4]` | The programs decompiled to HLSL, or translated and validated as WGSL. |
| `shader source <effect> -o <hlsl> [--layout pc\|ps4] [--dialect tree\|d3d9]` / `shader programs <effect> -o <dir> [--layout pc\|ps4] [--fxc <fxc>] [--package <spkg>]` | An effect file's (`.mfx`) structures and functions written as HLSL, or each pass stage's Shader Model 3 program compiled and matched against a package. |

## Inspection and server

| Command | What it does |
| --- | --- |
| `find [<pattern>] [--class <name>] [--archive <glob>] [--client <dir>] [--limit <n>] [--no-cache] [--rescan]` | Searches the client's archive index by entry glob/substring, class or extension (`--class`), and archive glob/substring (`--archive`), printing `<archive>\t<entry>\t<class>\t<size>`. Also callable as `list`. |
| `client [--dir <folder>]` | Prints the client folder a run would read, or why there is none. |
| `layouts` | Prints the [layouts](../../reference/glossary.md#layout) every reader and writer takes: `pc` and `ps4`. |
| `fields [<class>…] [--format json\|md] [--edits]` | Prints each class's field table: each field's name, type, offset and width in both layouts. `--edits` prints the [edit ledger](../../reference/glossary.md#edit-ledger) instead ([Check which classes can be edited](../how-to/check-editable-classes.md)). |
| `catalog export <native> -o <dir> [--check] [--no-cache] [--rescan]` | Writes the [catalogue](../../reference/glossary.md#catalogue), the client's static tables, as one JSON file per table and `manifest.json`; `--check` compares a written catalogue with the client by value. |
| `names export <native> -o <dir> [--check] [--no-cache] [--rescan]` / `names compare <expected> <found>` | Writes the [names table](../../reference/glossary.md#names-table) `names.tsv`, or compares two of them. |
| `index [--dir <folder>] [--cache <file> [--rescan]]` | Lists every archive's table, reading only each archive's first bytes: the archives, their entries, and each file extension no class reads with its count. `--cache` keeps the tables in a file and rereads only the archives that changed. |
| `verify <folder> [--layout pc\|ps4] [--recompress] [--entries]` | Reads, writes back and compares every known file and archive under the folder, and exits 1 when one does not come back the same. `--entries` also reads every archive entry by its class. |

[Export the catalogue and names for a server](../../developers/how-to/server-catalogue.md) shows `catalog export` and `names export` in use.

## Exit codes

A command exits 0 when it did what it was asked, 1 when it found a problem it names (a file that does not round-trip, a refused document, a mod that does not hold its edit), and 2 on wrong arguments.
