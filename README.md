# ddon-client-explorer

A Rust library and command line for the files of the Dragon's Dogma Online client: it reads
and writes its archives and resources byte for byte, in both client layouts (the PC client's
32-bit files and the PS4 client's 64-bit ones), extracts archives, converts textures and
sounds, and exports each resource as a JSON or YAML document that imports back to the same
bytes. Windows first, pure Rust.

## Build

Install Rust through [rustup](https://rustup.rs) with the MSVC toolchain (the Visual Studio
Build Tools' C++ workload provides the linker); `rust-toolchain.toml` selects the toolchain and
its components.

```
cargo build --release --locked
target\release\ddon-client-explorer.exe --help
```

The checks CI runs are `cargo xtask check`; they need `cargo install --locked cargo-deny
cargo-llvm-cov ast-grep`. The API documentation and the public API snapshots (`cargo xtask
doc`, which needs `cargo-public-api`) are checked by `cargo xtask release-check` and the
milestone run. `check` reads no client folder. With `DDON_CLIENT_DIR` naming one,
`cargo xtask conformance <family>...` runs the conformance rows of the families a change
touched, in seconds; a change's gate is `check` and that. `cargo xtask conformance` with no
filter runs every row, those that walk the whole client included, and with `verify` over the
client folder it is the milestone run, about an hour.

Each class's document has a JSON Schema in `crates/ddon-cli/schemas/<class>.schema.json`, for an
editor to check a document as it is written; `cargo xtask schemas` writes them.

The documentation site (`docs/`: a user manual and a developer guide) is published at
<https://ddon-research.github.io/ddon-client-explorer/>; the `docs` workflow builds and deploys
it on each push to main that changes it. Locally it is checked and built by
`bash tools/docs/check.sh`: `cargo xtask site` checks its diagrams, glossary and links, then
Zensical builds it, run through `uv` from `tools/docs`.

For whoever maintains the client docs, `cargo xtask docs-check --docs <docs> [--sources <data>]
[--json] [<class>…]` compares each class's field table with the docs' class pages and the
headers they name, and lists each disagreement with the side the header supports.

`cargo xtask compare-png <a> <b>` prints how far two pictures differ: their sizes, the pixels
that differ, and the mean and largest difference per channel.

## Commands

The client folder comes from an argument or from `DDON_CLIENT_DIR`: the native folder
(`nativePC`, which also indexes archives outside `rom` such as `sa/DX9/*.arc` and loose native
files) or the `rom` folder in it, either works. No game file is part of this repository.

| Command | What it does |
|---|---|
| `client [--dir <folder>]` | Prints the client folder a run would read, or why there is none. |
| `layouts` | Prints the client layouts every reader and writer takes. |
| `extract <rom\|arc> <out> [--filter <glob>]` | Inflates every archive entry, one folder per archive; unfiltered, each archive's manifest (`<archive>.arc.json`) goes beside its folder: its magic and version, each entry's path, type id and quality, the offsets of an archive not laid out afresh, the stored stream of an entry that zlib's level 6 does not give back (with its content's SHA-256), and an ARCS file's ids as 16-digit hex. |
| `pack <folder> --manifest <arc.json> --out <arc>` | Writes an archive from an extracted folder and its manifest alone, byte for byte for an unchanged extraction; an edited file is compressed afresh, an entry with no `type_id` takes its class from its file's extension, and a manifest without offsets lays the archive out afresh. |
| `replace <arc> <entry> <file> --out <arc>` | Writes an archive with one entry's content replaced, its cipher kept. |
| `mod build <mod> --client <rom> [--effect <mfx>] --out <dir>` | Reads each edited file a mod's manifest names through its own importer: a JSON or YAML document, a glTF document of a model, collision mesh, object collision, motion list or a camera list with the sidecar its export wrote (beside it, or named by the manifest's `sidecar`), or a PNG of a texture. Verifies the client's entry against the manifest's SHA-256 and writes each edited archive into `<dir>`, with a `note` line for each thing an import changed beyond its file's values; exits 1 naming each problem, an importer's refusal among them, writing nothing. |
| `mod check <mod> <dir> --client <rom> [--effect <mfx>] [--position-tolerance <cm>] [--rotation-tolerance <degrees>] [--translation-tolerance <cm>] [--texel-tolerance <levels>]` | Checks the archives `mod build` wrote into `<dir>`. Each entry the mod names is exported again and set beside its edited file: a model by the largest distance between a vertex's two positions (0.01 cm allowed), a motion or camera list by the largest rotation and translation between the two at a frame (0.5 degrees, 0.01 cm), a texture by the largest difference of a texel's channel (32 of 255), a document by its bytes. Then every entry of each archive is read back and checked as `check` checks a document, each file an edited entry names that the client's entry does not is looked up in the client's archives, and every entry the mod does not name is compared with the client's, byte for byte. Exits 1 naming each entry past its tolerance, each that does not read back or that `check` refuses, each file an edited entry names that the client lacks (a layout record's object with no object parameter record or no model), and each unnamed entry that differs. |
| `mod diff <arc\|dir> --base <rom> [--archive <path>] --out <mod> --client-build <build> [--to json\|yaml]` | Writes the mod that rebuilds edited archives: each entry that differs from the client's as a document, and the manifest (`mod.json`; its schema is `crates/ddon-cli/schemas/mod.schema.json`). `--archive` names a single edited archive's path under `rom`. |
| `index [--dir <folder>] [--cache <file> [--rescan]]` | Indexes every archive's table, reading each archive's first bytes only, and prints the archives, the records, the records a resource tree lists (those whose extension a class the schema reads has) and each extension it leaves out with its count. With `--cache`, a table whose archive kept its size and time comes from the cache file, the archives are those the cache lists unless `--rescan` walks the folder, and the file is written back. |
| `verify <folder> [--layout pc\|ps4] [--recompress] [--entries]` | Reads, writes back and compares every known file and archive: the client's native folder or its `rom` folder walks `rom` and the folders beside it, a folder under `rom` that folder alone; exits 1 when one does not round-trip. Each class's line has its level: `carried` when a file is kept whole as bytes, `load-deep` otherwise. Beside them it lists each extension whose class has no reader, with its files and bytes (unread files never fail the run). `--entries` also reads every archive entry by its class. The last line holds the lead numbers: the classes read of those with files, the classes writing back, and the files kept whole. |
| `texture <in…> --to dds\|png [--mip <n>] [--coverage colour\|alpha] [--layout pc\|ps4] --out <dir>` | Converts rTexture files to DDS, or one mip (`0` by default) to PNG; each PNG gets `<png>.json`, the SHA-256 of its decoded pixels (`pixels_sha256`). `--coverage alpha` shows a `BCX_YCCA` font page as white with its coverage in alpha. |
| `texture <dds\|png…> --from dds\|png --like <tex> [--coverage colour\|alpha] [--layout pc\|ps4] --out <tex>` | Writes the `--like` texture with its pixels from a DDS (its blocks byte for byte) or from one PNG per layer (encoded to its format with its mips generated: lossy, and through an inferred channel transform for the `BCX_*` formats). When every PNG still decodes to the hash recorded beside it and to the texture's own pixels, the `--like` texture's bytes are written unchanged. |
| `font export <gfd> [--layout pc\|ps4] --out <dir>` | Writes a GUI font (rGUIFont) as an AngelCode BMFont: the descriptor as text (`<name>.fnt`) and as XML (`<name>.xml.fnt`), each texture page from the font's folder as a PNG (a `BCX_YCCA` page white with its coverage in alpha, every page padded to the largest), and `<name>.ddon.json` with what BMFont has no place for: the header, the exact ascent and descent bits, the descent table, each character's flags and each page's size and pixel hash. `yoffset` is inferred from the descents. |
| `font import <fnt> --sidecar <ddon.json> [--pages <dir>] [--layout pc\|ps4] --out <gfd>` | Writes the font from a descriptor (text or XML) and its sidecar, characters sorted by code, and its pages beside it: a page whose PNG still decodes to its recorded hash keeps its texture's bytes (read from `--pages`, by default the output's folder), a changed or new page is encoded to the page format. A negative `xoffset` is written as 0 and kerning pairs are dropped, each with a warning; a value past its bit field, a 17th descent, more than 255 pages and a changed page in a format with no encoder are refused by name. |
| `font export <bft> [<bft>] [--file 0\|1] [--pages] [--layout pc\|ps4] --out <dir>` | Writes the launcher browser's font (rBrowserFont), one file or both, as one AngelCode BMFont: four 1024 by 1024 PNG pages per file, white with each glyph's coverage (0 to 15) in alpha at 17 steps, and each glyph a character whose `id` is the Unicode character its Shift-JIS code decodes to, from the first code in slot order that decodes to it, at its cell, 30 by 30 (`xadvance` 30, inferred). A file's place in the font is its name's (`fontjpn00`, `fontjpn01`) or `--file`'s. `<name>.ddon.json` holds the version, the files, each page's coverage hash and each code with no `id` (no character, or an earlier code's) with its slot. `--pages` writes the pages alone. |
| `font import <fnt> --sidecar <ddon.json> [--layout pc\|ps4] --out <dir>` | With a browser font's sidecar, writes each of its `.bft` files into `<dir>` from its pages' alpha, exactly; an alpha that is not a multiple of 17, a character away from its code's cell or of no code in the files, a code away from its slot and more than four pages a file are refused by name. |
| `event list [--rom <folder>]` | Prints each event of the client's register (`base/event/event_list.evp`), one tab-separated line each: its id (the record's index, the one the game's lookup finds by stage and number), its name `stNNNNevMMM`, its type and flags by their enumerators' names, its file path, and whether its archive `event/stNNNN/stNNNNevMMM.arc` is there; then a warning for each record an earlier one with the same stage and number hides, each event archive no record names, and the totals. |
| `event resolve [<event>] [--timeline <sdl>]... [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--json] [--strict \| --strict-applied]` | Resolves an event's `.sdl` timelines, units, and resource dependencies through the client's archives and native folder, with a completeness report (or JSON with `--json`). |
| `event export [<event>] --out <dir\|gltf\|glb> [--client <folder>] [--archive <arc>]... [--timeline <sdl>]... [--stage] [--audio] [--strict \| --strict-applied]` | Exports an event's timeline JSON sidecar, animated glTF/GLB cutscene (`uOfsMotionCamera`, actor models/motions, `KHR_lights_punctual` lights, optional `--stage`), WebVTT subtitles (`.vtt`), and audio cue list (plus 16-bit PCM WAVs with `--audio`). |
| `stage deps <number> [--client <folder>] [--json] [--strict \| --strict-applied]` | Prints a stage's dependency tree through the client's archive index: the stage by its number in the stage list (`scr\stage_list`) and its name, the stage info whose `mStageNo` it is, what the stage info names (schedulers and their units' resources, collision meshes, navigation mesh, zones, weather files…), and each entry of the `lot` archives beside the stage's archive with the object units its layouts place, each a record of the object parameter table (`obj\om\pmparam`) and the resources the record names by id. A line for each node missing or not applied (non-player characters, enemies and quest flags are placed and not followed; a class with no reader is found and not applied), then the `completeness` line; `--json` prints the tree. `--strict` exits 1 on each missing node but one drawn at run time, `--strict-applied` also on each node not applied. |
| `stage events <number> [--client <folder>] [--json]` | Prints the events invoked by a stage's FSMs (`cFSMOrderParamCallEvent` in `rAIFSM`), or as JSON with `--json`. |
| `gui deps <path> [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--language <xxx>] [--json] [--strict \| --strict-applied]` | Prints a screen's dependency tree through the client's archive index: the rGUI entry at `<path>` in `--archive` (else the first archive that holds it), its textures (a render target drawn at run time), its fonts with their texture pages, its messages, the screens it includes and its general resources. Each is looked for first at the path's loaded variant (the language token replaced by `--language`'s, then for a texture or a font the platform token by `win`), then as written; in the screen's own archive, then each `--loaded` archive in order, then the rest in sorted order. A `differing` line names each node whose path other archives hold with other content (the archive taken and the others), then a line for each node missing or not applied and the `completeness` line; `--json` prints the tree. `--strict` exits 1 on each missing node but one drawn at run time, `--strict-applied` also on each node not applied. |
| `gui render <path> [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--language <xxx>] [--sequence <name>] [--frame <n>] [--size <W>x<H>] [--hide <instance>]... [--text <object>=<string>]... [--message <object>=<package>:<key>]... [--background <RRGGBBAA>] --out <png>` | Draws the screen `gui deps` finds at one frame of a sequence (`DEFAULT` unless named) to a PNG, by the game's rules: the instances and objects in ascending priority, depth first; each one's position, rotation, scale, alignment and resolution adjustment from its parent; its keyed state at the frame, by each key's curve; texture sets from the screen's vertices; stencil and alpha masks; text objects showing the strings `--text` or `--message` gives (code sets them at run time) in their fonts' glyphs; and each draw's blend state read from the client's shader package. Beside the PNG, `<png>.report.json` lists each drawn node with its blend state and bounds, each node skipped and why, the strings drawn, and each feature not read or inferred (font filters, colour adjusts, the text layout…), which the closing line counts. |
| `gui export <path> [--archive <arc>] [--client <folder>] [--loaded <arc>]... [--language <xxx>] --out <dir> [--sprites] [--yaml]` / `gui import <gui> <doc> -o <gui>` | Writes an editable JSON or YAML screen document (with optional atlas sprite PNG cuts under `sprites/`), and builds the edited `.gui` binary back using `<gui>` as its template (rebuilding sequence pools and resource counters on count changes). |
| `stage export <number> [--client <folder>] [--strict \| --strict-applied] --out <dir>` | Writes the tree `stage deps` resolves as one glTF scene, `<dir>/st<NNNN>.gltf`, from the client's archives alone. Each distinct model goes into a folder under `--out` named by its path in the archives, as `model export --client` writes it, and is drawn at each place that names it: the scheduler units' models at the stage's origin (`scenery`), each object record of the layouts with its unit's model at the record's position, angle (Z, then X, then Y) and scale (`objects`), and the unit's object collision shapes at the same place (`object collision`). The stage info's collision meshes are the `scroll collision` and the `effect collision`. Each layer is a glTF scene of its own, which Blender imports as a collection, under a root node in metres. Beside the scene, `st<NNNN>.ddon-stage.json` names each layout whose records the objects layer places and each file drawn, with its entry and the SHA-256 of what was written, for `stage import`. Lists each file drawn with its places and each layer's counts, then each resource missing or not applied (what no layer draws, and each placement whose model or record is missing) and the `completeness` line. |
| `stage import <scene.gltf> --client <rom> --client-build <build> --out <mod>` | Writes an edited scene of `stage export` as a mod for `mod build`: each object node of the `objects` layer whose matrix moved, turned or scaled sets that record's `mPosition`, `mAngle` or `mScale` (the others kept as the layout holds them; a translation within the larger of 0.001 cm and four `f32` steps of the position is the record's, since Blender rounds a place it writes through its parent by a step) and its layout goes into the mod as a document; each scenery, object, or collision file whose glTF document or buffer changed goes into the mod (with its sidecar for a model) for `model import` or `collision import`. A layout no node changes is written in memory and must give its entry's bytes back. Exits 1, writing nothing, on a node that names no record the export placed (a new object), a placed record with no node (a deleted one), a record placed by two nodes, a record moved in a parts layout (`scr\pd\…`, which a parts group places at an offset set when the stage is built; the export names each in a `not-applied` line, and a stage's own groups place their objects at their records' places), a model's mesh edited in the scene document rather than in the model's own document (a skinned mesh is not compared), or a client entry that is not the one the scene was exported from. |
| `npc export <id> [--look <n>] [--client <folder>] [--strict \| --strict-applied] --out <dir>` | Writes a non-player character as the game draws one of its looks, from the client's archives alone: the NPC by its id in the NPC ledger, the look's equipment and character edit (`n<id>_<look>`), each item's model and montage through the item list and the weapon resource table, the hair and beard through the edit's palettes. Each model goes into a folder of its own under `--out` as `model export --client` writes it (its montage's colour set picked by the item, the edit's colours on the body, hair and beard), so each imports alone with its sidecar; `n<id>_<look>.gltf` is the whole character on the body's skeleton, each part drawing only the parts the hide words and montages leave shown, each weapon attached at its weapon offset's joint. Lists each part with what it draws, each inferred rule, each resource missing or not applied (the face shape is not applied), and the `completeness` line. An NPC the ledger does not hold, a look no file holds and a model no route finds are refused by name. |
| `enemy export <id> [--montage <n>] [--erosion idle\|active] [--client <folder>] [--strict \| --strict-applied] --out <dir>` | Writes an enemy as the game draws it when it appears, from the client's archives alone: the id (`0x010100`, `em010100` or decimal) names the tag `EM%06X` of an archive list, whose nodes name the enemy's model, montage, montage bit table, status changes and motion lists in its archive. The model goes into a folder of its own under `--out` as `model export --client` writes it, so it imports alone with its sidecar; `em<id>.gltf` is the model drawing only the parts its montages show (the spawn montage `--montage`, 0 by default, and the montage status changes that apply at once, plus active erosion scale with `--erosion active`) with every motion list as animations, beside its `.ddon-motion.json` sidecar. Lists the montages and the parts drawn, each rule taken on a run-time value, each motion list, each resource missing or not applied, and the `completeness` line. An id no archive list holds, a tag with no model and a spawn montage past the montage table are refused by name. |
| `sound <in…> --to wav\|flac [--layout pc\|ps4] --out <dir>` | Converts sound waves (`.xsew`) and streams (`.sngw`) to WAV or FLAC. |
| `sound import <wav\|flac\|ogg> --like <original> [--layout pc\|ps4] --out <file>` | Writes a sound back in the original's format, keeping its chunks and key (unchanged bytes when the decoded samples still match, else re-encoded ADPCM or rewrapped Ogg stream). |
| `model export <mod> [--effect <mfx>] [--mrl <mrl>] [--tex-root <dir>] [--client [<folder>]] [--arc <archive>] [--layout pc\|ps4] [--montage <dmt>] [--color <n>] [--model-parts <n>] [--edit <edt> [--edit-part <part>] [--palettes <arc>] [--palette-variants]] [--status own\|erosion\|stone\|freeze\|fire-damage\|blood-stain] [--strict \| --strict-applied] --out <gltf\|glb>` | Writes a model as glTF 2.0 with its skeleton as a skin, its materials' alpha test or blending, their albedo, normal and emission maps as PNG, their colour mask baked into the base colour with each of the montage's colour sets a `KHR_materials_variants` variant (the one `--color` picks the default, character-edit palette colours with `--edit` / `--edit-part` / `--palettes` / `--palette-variants`, or status overlays with `--status`), their specular (`KHR_materials_specular`) and roughness, and a `.ddon.json` sidecar. A texture is a loose `.tex` under `--tex-root` (or a folder above the material file), else, with `--client`, an entry of the client's archives found through their index, the model's own archive `--arc` first; the sidecar names each texture's route, and a render target is reported as drawn at run time. With `--client`, a model file of the client needs no `--effect`, `--mrl` or `--montage`: the export finds them at the model's path, lists each resource of the model's dependency tree that is missing or not applied with a `completeness` line, and records the tree in the sidecar; `--strict` exits 1 on a missing resource other than a render target, `--strict-applied` also on one not applied. The primitives the normal view does not draw (shadow casters, lower levels of detail) keep their meshes with no node, and the sidecar holds their vertices and indices as stored. |
| `model import <gltf\|glb> --sidecar <ddon.json> [--effect <mfx>] --out <mod>` | Builds the model again from the two, byte for byte where neither was edited, and lists what the import changed beyond the document's values, a `note` line each. A document written by Blender needs three options of its glTF export that are off by default: `export_attributes` (Attributes), `export_tangents` (Tangents) and `export_all_influences` (Include All Bone Influences); a document that lacks what one of them writes is refused with the option named. A primitive the normal view does not draw has no node, so Blender writes the document without it: the import keeps it as the model stores it, from the sidecar, with a note, and refuses a sidecar that holds no bytes of it. Any other primitive with no mesh in the document is left out of the model, with a note. |
| `render <mod\|gltf\|glb> --out <png> [--size N] [--layout pc\|ps4] [--effect <mfx>] [--client [<folder>]] [--arc <archive>]` | Draws a model or glTF document into a PNG image (512 by 512 unless `--size` sets another), through a camera fitted to its bounds under a fixed key light. |
| `motion export <lmt…> --model <gltf\|glb\|none> [--motions <i,j,…>] [--root travel\|in-place] [--layout pc\|ps4] --out <gltf\|glb>` | Writes motion lists as glTF animations named `<list>_<index>` on the skeleton of a document `model export` wrote, each motion's pose baked at every frame (30 to a second) with its limbs solved and the placement on a `root_motion` node; with `--model none`, each track as its channel as stored on one node per joint number. A `.ddon-motion.json` sidecar goes beside it. |
| `motion import <gltf\|glb> --sidecar <ddon-motion.json> --out-dir <dir>` | Builds each list again, byte for byte where the document's values did not change; an edited track is encoded again in its codec, or laid out again where its keys were added, moved or removed or a constant changed (key times on the 30-to-a-second grid), or where another motion or track shares its records (the edited motion gets its own copy of them and the others keep theirs), and each track is listed `kept`, `re-encoded`, `relaid` or `not-applied` with why. The document's nodes are found by the names the export gave them, so an editor may write them back in another order; a limb's tracks are written together or not at all. A document written by Blender needs the scene's frame rate at 30 before the document is read (`scene.render.fps`, Frame Rate): at Blender's default of 24 its keys lie off the grid, which is refused by name. |
| `camera export <lcm…> [--layout pc\|ps4] --out <gltf\|glb>` | Writes camera lists as glTF cameras: per cut, a perspective camera on a node at the eye, turned at every frame (30 to a second) to look at a second node at the target with the list's up vector, in an animation named `<list>_<slot>`; the field of view per frame goes in the animation's `extras` (`yfov`, radians). A `.ddon-camera.json` sidecar goes beside it. |
| `camera import <gltf\|glb> --sidecar <ddon-camera.json> --out-dir <dir>` | Builds each camera list again, byte for byte where the document's values did not change; an edited eye, target or field of view is encoded again in its codec, and each track is listed `kept`, `re-encoded` or `not-applied` with why. |
| `collision export <sbc\|col> [--layout pc\|ps4] --out <gltf\|glb>` / `collision import <sbc\|col> <gltf\|glb> [--layout pc\|ps4] -o <sbc\|col>` | Writes a collision mesh or object collision as glTF in `model export`'s frame (centimetres, y up): a mesh per part, a primitive per collision material with a flat colour, each triangle's corners its own vertices carrying `_MATERIAL` and `_ATTRIBUTE` (floats; the attribute word as its low and high `u16` halves), and `adjustParam` codes in primitive `extras` (or node `extras` shapes for `.col`); `collision import` writes edited geometry back using the original file as its template, rebuilding bounds and BVH trees when geometry changes while keeping unedited `.sbc` files byte-identical. |
| `shader extract <spkg> --out <dir> [--disasm] [--fxc <fxc>] [--layout pc\|ps4] [--client [<folder>]]` | Writes each program of a shader package as a file (`.vso`/`.pso`, a Direct3D 9 token stream on the PC) and `programs.json` with each one's stage, offset and constant table; with `--disasm`, `fxc /dumpbin`'s listing beside each (or `unavailable` without an fxc); with `--client`, resolves material requests against the package table in `programs.json`. |
| `shader pack <spkg> <dir> --out <spkg> [--layout pc\|ps4]` / `shader replace <spkg> <index> <file> --out <spkg> [--layout pc\|ps4]` | Writes the package again with its programs read from the folder, or one program replaced; a file that is not a token stream of the program's stage is refused. |
| `shader hlsl <spkg> [--program <n>] --out <dir> [--fxc <fxc>] [--layout pc\|ps4]` | Decompiles each program to HLSL (`<index>_<stage>_<offset>.hlsl`), its constants and samplers declared with their constant-table names and registers; with an fxc, compiles each back with `/Zpr` and lists in `hlsl.json` whether it is byte-identical, instruction-identical or differs, and where. |
| `shader naga <spkg> [--out <dir>] [--layout pc\|ps4]` | Translates each vertex and pixel program into a naga module and checks it with naga's validator; prints `naga validates N of M` and the refusals by cause, each naming its instruction; with `--out`, writes each validated module as WGSL (`<index>_<stage>_<offset>.wgsl`). |
| `shader source <effect> --out <hlsl> [--layout pc\|ps4] [--dialect tree\|d3d9]` | Writes every structure and function of an effect file (`.mfx`) as HLSL from its statement tree in one file (`tree` reads constant buffers and texture methods as stored; `d3d9` writes Shader Model 3 packed constants, combined samplers and `tex*` calls), and lists each function refused. |
| `shader programs <effect> --out <dir> [--layout pc\|ps4] [--fxc <fxc>] [--package <spkg>]` | Writes each pass's vertex and pixel stage of an effect file (`.mfx`) as a Shader Model 3 HLSL file beside `programs.tsv`; with an `fxc`, compiles each with `/Zpr` and writes `compiled.tsv`, and with `--package`, matches each compiled program against `.spkg` programs on whole bytes and instructions alone. |
| `export <in…> --to json\|yaml --out <dir> [--layout pc\|ps4] [--effect <mfx>] [--enrich <rom> [--translation <csv>] [--no-cache] [--rescan]]` | Writes each file of a known class as a document naming its class and layout (`--effect` names `rMaterial` states beside their values). With `--enrich`, each stage number, each quest, item, NPC, enemy, job, area, spot and land id and each message index among the values is named from that client folder's tables and message files (a class whose message file is named after its own file, such as a job's `normal_skill_data_<job>.nsd`, only for a file in that folder), each value of a field declared as an enum by its enumerator, and each `cResPath` by the class, path and document (`<archive folder>/<entry file>.json`) of the archive entry that has its id, in the document's `enriched` section, keyed by the value's place (`data.tbl2.event_param.V18.records[0].stage`), with the translation CSV's Japanese and English beside the name; the import ignores the section. `--no-cache` bypasses the index cache and `--rescan` updates it with added archives. Prints `enriched` with the number of values named and an `unnamed` line for each value no file or enum names. `cargo xtask enums --source <ddon-data-s2>` writes the enum table from `recompilation/src`'s headers. |
| `import <in…> --out <dir> [--layout pc\|ps4]` | Writes each document back to its file, byte for byte. |
| `check <in…> [--layout pc\|ps4]` | Reads each document and writes its file in memory only; exits 1 naming each problem and the place in the document it is at, and each value the game's load would not take as written: a layout's records of a kind past the count `mSetInfoNeedNums` reserves for it. |
| `fields [<class>…] [--format json\|md] [--edits]` | Prints each class's field table: name, type, offset and width in both layouts. With `--edits`, each class's byte fields instead, each a payload with its import route, derived or opaque, and `classes editable N of M`. |
| `catalog export <native> --out <dir> [--check] [--no-cache] [--rescan]` | Writes the server's catalogue of the client's static tables (`<table>.json` + `manifest.json`); `--check` compares against an existing folder by value. |
| `names export <native> --out <dir> [--check] [--no-cache] [--rescan]` / `names compare <expected> <found>` | Writes `names.tsv` (stage, area, spot, land, job, item, enemy group, enemy, NPC and quest ids with message names), or compares two TSV files. |

`ddon-client-explorer <command> --help` gives each command's options.

## A mod from an edit in Blender

A model and a motion, from the client's files to archives checked against the edit. `<rom>` is
the client's `rom` folder and `<files>` a folder `extract <rom> <files>` wrote; the editor is
Blender 5.3.

1. Export the model, and the motion on the model it moves. A character by its NPC id is one
   command: `npc export 5 --client <rom> --out work/n0005` writes each of its models in a
   folder of its own (`work/n0005/armorarm_aa200000_00/armorarm_aa200000_00.gltf` with its
   sidecar, for step 3) and `work/n0005/n0005_00.gltf`, the whole character to open in
   Blender. A single model:

   ```
   ddon-client-explorer model export <files>/armor/aa200000_00/obj/aa/aa200000/model/aa200000_00.mod --client <rom> --out work/aa200000_00.gltf
   ddon-client-explorer model export <files>/Human/obj/pl/pl000000/model/pl000000_00.mod --client <rom> --out work/body/pl000000_00.gltf
   ddon-client-explorer motion export <files>/npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt --model work/body/pl000000_00.gltf --motions 6 --out work/np400000_co.gltf
   ```

2. Edit each in Blender. For a motion, set the scene's Frame Rate to 30 before importing the
   document. Export as glTF into the mod's folder; for a model, with Attributes, Tangents and
   Include All Bone Influences on.
   - A stage scene (`stage export`): Blender includes only the scenery layer and excludes the
     other layers' collections, so tick each in the Outliner before editing: an excluded
     object's move is not written. Move objects in the scene and export it over the scene's
     own file (glTF Separate) with Custom Properties on, which keeps each object's record in
     its extras. A mesh is edited by exporting its model's objects alone (Selected Objects,
     with the model options above) over the model's own document, `<folder>/<name>.gltf`
     beside its sidecar; `stage import` refuses a mesh edited only in the scene document, by
     the model's name (a skinned mesh, which Blender writes in its armature's space, is not
     compared). Then `stage import` writes the mod and its manifest for step 4.

3. Put each export's sidecar beside its edited document under the name the export gave it
   (`aa200000_00.ddon.json`, `np400000_co.gltf.ddon-motion.json`), or name it with `sidecar`,
   and write the manifest `mod.json`. `base_sha256` is the SHA-256 of the entry's file as
   `extract` wrote it (`sha256sum`, or PowerShell's `Get-FileHash`):

   ```json
   {
     "client": "02030004",
     "files": [
       {
         "document": "aa200000_00.gltf",
         "archive": "armor/aa200000_00.arc",
         "entry": "obj/aa/aa200000/model/aa200000_00.mod",
         "base_sha256": "<the SHA-256 of aa200000_00.mod>"
       },
       {
         "document": "np400000_co.gltf",
         "archive": "npc/npc_co_full.arc",
         "entry": "obj/np/np400000/motion/np400000_co/np400000_co.lmt",
         "base_sha256": "<the SHA-256 of np400000_co.lmt>"
       }
     ]
   }
   ```

4. Build the archives, then check them:

   ```
   ddon-client-explorer mod build mod --client <rom> --out built
   ddon-client-explorer mod check mod built --client <rom>
   ```

   `mod build` lists what each import changed as `note` lines. `mod check` prints, per edited
   file, how far the built entry lies from it, and per archive how many entries read back and
   how many of the others are the client's byte for byte:

   ```
   model	armor/aa200000_00.arc	obj/aa/aa200000/model/aa200000_00.mod	primitives 5	vertices 1358	largest position distance 0.0007 cm	tolerance 0.01 cm
   read-back	armor/aa200000_00.arc	9 of 9 entries
   unchanged	armor/aa200000_00.arc	8 of 8 entries byte for byte
   motion	npc/npc_co_full.arc	obj/np/np400000/motion/np400000_co/np400000_co.lmt	animations 1	channels 60	largest rotation 0.1312 degrees	tolerance 0.5 degrees	largest translation 0.0000 cm	tolerance 0.01 cm
   read-back	npc/npc_co_full.arc	18 of 18 entries
   unchanged	npc/npc_co_full.arc	17 of 17 entries byte for byte
   checked	2 archives	2 files
   ```

   A built archive that does not hold the edit exits 1 with a `finding` line naming the entry
   and how far it lies from the edited file.

## Licence

MIT: see [LICENSE](LICENSE).
