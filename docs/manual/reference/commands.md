# Commands

Every command of `ddon-client-explorer`, by what it works on. `ddon-client-explorer <command> --help` prints a command's options in full; this page says what each command is for and what it writes. The meaning of a file kind or a value is on the [client data site](https://ddon-research.github.io/ddon-data-s2/).

## The client folder

Most commands read the [client folder](../../reference/glossary.md#client-folder): from an argument where the command takes one, else from the `DDON_CLIENT_DIR` variable. Either the native folder (`nativePC`) or the `rom` folder in it works; opening `nativePC` also indexes archives outside `rom` (such as `sa/DX9/*.arc`) and loose native files (such as `usershader/DDOShaderPackage.mfx`), whereas opening `rom` indexes only `rom`. The explorer never writes into the client folder.

The option `--client-build <build>`, before or after the command, names the [client build](../../reference/glossary.md#client-build) the files are of (`02030004`); a run is refused where it disagrees with the client folder's own.

| Command | What it does |
| --- | --- |
| `client [--dir <folder>]` | Prints the client folder a run would read, or why there is none. |
| `layouts` | Prints the [layouts](../../reference/glossary.md#layout) every reader and writer takes: `pc` and `ps4`. |
| `index [--dir <folder>] [--cache <file> [--rescan]]` | Lists every archive's table, reading only each archive's first bytes: the archives, their entries, and each file extension no class reads with its count. `--cache` keeps the tables in a file and rereads only the archives that changed. |
| `verify <folder> [--layout pc\|ps4] [--recompress] [--entries]` | Reads, writes back and compares every known file and archive under the folder, and exits 1 when one does not come back the same. `--entries` also reads every archive entry by its class. |

## Archives

| Command | What it does |
| --- | --- |
| `extract <rom\|arc> <out> [--filter <glob>]` | Writes every entry of each [archive](../../reference/glossary.md#archive), one folder per archive, and beside each folder its manifest (`<archive>.arc.json`), which `pack` needs. |
| `pack <folder> --manifest <arc.json> --out <arc>` | Writes an archive from an extracted folder and its manifest: the same bytes for an unchanged folder; an edited file compressed afresh. |
| `replace <arc> <entry> <file> --out <arc>` | Writes a copy of an archive with one entry's content replaced, under its own cipher. |

## Documents

| Command | What it does |
| --- | --- |
| `export <in…> --to json\|yaml --out <dir> [--layout pc\|ps4] [--effect <mfx>] [--enrich <rom> [--translation <csv>] [--no-cache] [--rescan]]` | Writes each file of a known class as a [document](../../reference/glossary.md#document) naming its class and layout. `--effect` names `rMaterial` states beside their values; `--enrich` adds, beside each stage, quest, item, NPC, enemy, job, area, spot and land number, the name the game shows for it (with `--no-cache` and `--rescan` controlling the index cache); the import ignores those names. |
| `import <in…> --out <dir> [--layout pc\|ps4]` | Writes each document back to its file, byte for byte, in its layout or `--layout`. |
| `check <in…> [--layout pc\|ps4]` | Writes each document in memory only and reports each problem with its place in the document, including a value the game's load would not take. Exits 1 on any. |
| `fields [<class>…] [--format json\|md] [--edits]` | Prints each class's field table: each field's name, type, offset and width in both layouts. `--edits` prints the [edit ledger](../../reference/glossary.md#edit-ledger) instead ([Check which classes can be edited](../how-to/check-editable-classes.md)). |

## Mods

A [mod](../../reference/glossary.md#mod) is a folder of edited files and its manifest `mod.json` ([your first edit](../tutorials/first-edit.md#5-write-the-mods-manifest-and-build-the-archive) writes one).

| Command | What it does |
| --- | --- |
| `mod build <mod> --client <rom> [--effect <mfx>] --out <dir>` | Reads each edited file through its import (a document, a glTF model, motion or camera list with its sidecar, or a PNG of a texture), checks the client's entry against the manifest's SHA-256, and writes each edited archive into `<dir>`. Writes nothing when anything is wrong. |
| `mod check <mod> <dir> --client <rom> [--effect <mfx>] [tolerances]` | Checks the archives `mod build` wrote: each edited entry against its file (a model's vertices within 0.01 cm, a motion's or camera list's rotations within 0.5 degrees and translations within 0.01 cm, a texture's texels within 32 of 255, a document by its bytes), and every other entry against the client's, byte for byte. |
| `mod diff <arc\|dir> --base <rom> [--archive <path>] --out <mod> --client-build <build> [--to json\|yaml]` | Writes the mod that rebuilds edited archives: each entry that differs from the client's as a document, and the manifest. For a single archive, `--archive` sets its path under `rom`. |

## Textures, fonts and sounds

| Command | What it does |
| --- | --- |
| `texture <in…> --to dds\|png [--mip <n>] [--coverage colour\|alpha] [--layout pc\|ps4] --out <dir>` | Converts textures to DDS, or one mip level (`0` by default) to PNG with a record of its pixels' hash beside it. |
| `texture <dds\|png…> --from dds\|png --like <tex> [--coverage colour\|alpha] [--layout pc\|ps4] --out <tex>` | Writes a texture with its pixels from a DDS or from PNG files; a PNG still equal to its recorded hash gives back the original's bytes ([Export and import a texture](../how-to/export-a-texture.md)). |
| `font export <gfd\|bft…> [--file 0\|1] [--pages] [--layout pc\|ps4] --out <dir>` / `font import <fnt> --sidecar <ddon.json> [--pages <dir>] [--layout pc\|ps4] --out <gfd\|dir>` | A GUI font (`.gfd`) or launcher browser font (`.bft`) as an AngelCode BMFont with PNG pages, and back ([Export and import a font](../how-to/export-a-font.md)). |
| `sound <in…> --to wav\|flac [--layout pc\|ps4] --out <dir>` | Converts sound waves (`.xsew`) and streams (`.sngw`) to WAV or FLAC. |
| `sound import <wav\|flac\|ogg> --like <original> [--layout pc\|ps4] --out <file>` | Writes a sound back in the original's format, keeping its chunks and key ([Replace a sound](../how-to/replace-a-sound.md)). |

## Models, scenes and animation

| Command | What it does |
| --- | --- |
| `model export <mod> [--effect <mfx>] [--mrl <mrl>] [--tex-root <dir>] [--client [<folder>]] [--arc <archive>] [--layout pc\|ps4] [--montage <dmt>] [--color <n>] [--model-parts <n>] [--edit <edt> [--edit-part <part>] [--palettes <arc>] [--palette-variants]] [--status own\|erosion\|stone\|freeze\|fire-damage\|blood-stain] [--strict \| --strict-applied] --out <gltf\|glb>` | Writes a model as glTF 2.0 with its skeleton, materials and textures, optional colour-set, character-edit palette or runtime status material presets, and a [sidecar](../../reference/glossary.md#sidecar). With `--client`, finds what the model needs in the client's archives and ends with a [completeness](../../reference/glossary.md#completeness) line ([Export a model to glTF](../how-to/export-a-model.md)). |
| `model import <gltf\|glb> --sidecar <ddon.json> [--effect <mfx>] --out <mod>` | Builds the model again, byte for byte where nothing was edited, with a `note` line for each change beyond the document's values. |
| `render <mod\|gltf\|glb> --out <png> [--size N] [--layout pc\|ps4] [--effect <mfx>] [--client [<folder>]] [--arc <archive>]` | Draws a model into a PNG image, through a camera fitted to it. |
| `motion export <lmt…> --model <gltf\|glb\|none> [--motions <i,j,…>] [--root travel\|in-place] [--layout pc\|ps4] --out <gltf\|glb>` / `motion import <gltf\|glb> --sidecar <ddon-motion.json> --out-dir <dir>` | Motion lists as glTF animations on a model's skeleton, and back ([Export and import a motion](../how-to/export-a-motion.md)). |
| `camera export <lcm…> [--layout pc\|ps4] --out <gltf\|glb>` / `camera import <gltf\|glb> --sidecar <ddon-camera.json> --out-dir <dir>` | Camera lists as animated glTF cameras, and back ([Export a camera or collision to glTF](../how-to/export-camera-and-collision.md)). |
| `collision export <sbc\|col> [--layout pc\|ps4] --out <gltf\|glb>` / `collision import <sbc\|col> <gltf\|glb> [--layout pc\|ps4] -o <sbc\|col>` | A collision mesh or object collision as glTF, a colour per collision material, and edited geometry back with updated bounds and BVH trees ([Export a camera or collision to glTF](../how-to/export-camera-and-collision.md)). |
| `stage deps <number>` / `stage export <number> --out <dir>` / `stage import <scene.gltf> --out <mod>` / `stage events <number> [--client <folder>] [--json]` | A stage's dependency tree; the stage as one glTF scene of its scenery, objects and collision; an edited scene back as a mod (objects and collision; [Export and import a stage](../how-to/export-a-stage.md)); and the events invoked by the stage's FSMs. |
| `npc export <id> [--look <n>] [--client <folder>] [--strict \| --strict-applied] --out <dir>` | A non-player character as the game draws one of its looks: each model, and one scene that puts them together ([Export an NPC or enemy to glTF](../how-to/export-an-npc-or-enemy.md)). |
| `enemy export <id> [--montage <n>] [--erosion idle\|active] [--client <folder>] [--strict \| --strict-applied] --out <dir>` | An enemy as the game draws it when it appears, with its motions and optional active-erosion scale ([Export an NPC or enemy to glTF](../how-to/export-an-npc-or-enemy.md)). |

## Screens, events and shaders

| Command | What it does |
| --- | --- |
| `gui deps <path> [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--language <xxx>] [--json] [--strict \| --strict-applied]` / `gui render <path> [--sequence <name>] [--frame <n>] [--size <W>x<H>] [--hide <instance>]... [--text <object>=<string>]... [--message <object>=<package>:<key>]... [--background <RRGGBBAA>] --out <png>` / `gui export <path> --out <dir> [--sprites] [--yaml]` / `gui import <gui> <doc> -o <gui>` | A screen's dependency tree, a rendered frame PNG, editable JSON/YAML screen documents (with optional atlas sprite PNG cuts) and compilation back to `.gui` ([Inspect and render a GUI screen](../how-to/inspect-and-render-a-screen.md)). |
| `event list [--rom <folder>]` / `event resolve [<event>] [--timeline <sdl>]... [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--json] [--strict \| --strict-applied]` / `event export [<event>] --out <dir\|gltf\|glb> [--client <folder>] [--archive <arc>]... [--timeline <sdl>]... [--stage] [--audio] [--strict \| --strict-applied]` | Lists the client's events; resolves an event's `.sdl` timelines and assets; or exports timeline JSON, animated glTF/GLB cutscenes (camera, actors, lights, optional stage), WebVTT subtitles and audio cues. |
| `shader extract <spkg> --out <dir> [--disasm] [--fxc <fxc>] [--layout pc\|ps4] [--client [<folder>]]` / `shader pack` / `shader replace` | A shader package's programs as files (optionally matching client material requests into `programs.json`), and back ([Inspect and translate shaders](../how-to/inspect-and-translate-shaders.md)). |
| `shader hlsl <spkg> [--program <n>] --out <dir> [--fxc <fxc>] [--layout pc\|ps4]` / `shader naga <spkg> [--out <dir>] [--layout pc\|ps4]` | The programs decompiled to HLSL, or translated and validated as WGSL. |
| `shader source <effect> --out <hlsl> [--layout pc\|ps4] [--dialect tree\|d3d9]` / `shader programs <effect> --out <dir> [--layout pc\|ps4] [--fxc <fxc>] [--package <spkg>]` | An effect file's (`.mfx`) structures and functions written as HLSL, or each pass stage's Shader Model 3 program compiled and matched against a package. |
| `shader reach <native> [--out <dir>] [--no-cache] [--rescan]` / `shader enumerate <mfx> <spkg> [--layout pc\|ps4] [--technique <name>]... [--tier small\|tier1\|tier2\|all-tractable] [--mode playout-bloom\|unfiltered-bitset] [--pass <n>]...` | Walks the client's materials and draw states against `root.spkg`, or enumerates request hashes from `.mfx` inputs against a shader package table. |

## For a game server

| Command | What it does |
| --- | --- |
| `catalog export <native> --out <dir> [--check] [--no-cache] [--rescan]` | Writes the [catalogue](../../reference/glossary.md#catalogue), the client's static tables, as one JSON file per table and `manifest.json`; `--check` compares a written catalogue with the client by value. |
| `names export <native> --out <dir> [--check] [--no-cache] [--rescan]` / `names compare <expected> <found>` | Writes the [names table](../../reference/glossary.md#names-table) `names.tsv`, or compares two of them. |

[Export the catalogue and names for a server](../../developers/how-to/server-catalogue.md) shows both in use.

## Exit codes

A command exits 0 when it did what it was asked, 1 when it found a problem it names (a file that does not round-trip, a refused document, a mod that does not hold its edit), and 2 on wrong arguments.
