# ddon-client-explorer

A Rust library, command line (`ddon-client-explorer`) and desktop window (`ddon-client-explorer-gui`) for the files of the Dragon's Dogma Online client: it reads and writes its archives and resources byte for byte, in both client layouts (the PC client's 32-bit files and the PS4 client's 64-bit ones), extracts archives, converts textures, models, motions, cameras, collisions, navmeshes, maps, fonts, GUI screens, shaders and sounds, and exports each resource as a JSON or YAML document that imports back to the same bytes. Windows first, pure Rust.

The user manual and developer guide are published at <https://ddon-research.github.io/ddon-client-explorer/>.

## Download

The [latest release](https://github.com/ddon-research/ddon-client-explorer/releases/latest)
holds the programs ready to run, one archive a system:

- **Windows x64** (`…-x86_64-pc-windows-msvc.zip`): the window, `ddon-client-explorer-gui.exe`,
  and the command line, `ddon-client-explorer.exe`. Unpack the archive and start either;
  nothing is installed.
- **Linux x64** (`…-x86_64-unknown-linux-gnu.tar.gz`): the command line.

`sha256sum -c --ignore-missing SHA256SUMS` checks a download. The programs are not signed, so
Windows may ask before the first start. No file of the game is included: you need your own
client folder.

## Build

Install Rust through [rustup](https://rustup.rs) with the MSVC toolchain (the Visual Studio
Build Tools' C++ workload provides the linker); `rust-toolchain.toml` selects the toolchain and
its components.

```
cargo build --release --locked
target\release\ddon-client-explorer.exe --help
target\release\ddon-client-explorer-gui.exe
```

The checks CI runs are `cargo xtask check`; they need `cargo install --locked cargo-deny
cargo-llvm-cov ast-grep cargo-hakari`. The API documentation and the public API snapshots (`cargo xtask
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
| `find [<pattern>] [--class <name>] [--archive <glob>] [--client <dir>] [--limit <n>] [--no-cache] [--rescan]` | Searches the client's archive index (`list` alias) and prints `<archive>\t<entry>\t<class>\t<size>`. |
| `extract <rom\|arc> <out> [--filter <glob>]` | Inflates every archive entry, one folder per archive; unfiltered, each archive's manifest (`<archive>.arc.json`) goes beside its folder: its magic and version, each entry's path, type id and quality, the offsets of an archive not laid out afresh, the stored stream of an entry that zlib's level 6 does not give back (with its content's SHA-256), and an ARCS file's ids as 16-digit hex. |
| `pack <folder> --manifest <arc.json> -o <arc>` | Writes an archive from an extracted folder and its manifest alone, byte for byte for an unchanged extraction; an edited file is compressed afresh, an entry with no `type_id` takes its class from its file's extension, and a manifest without offsets lays the archive out afresh. |
| `replace <arc> <entry> <file> -o <arc>` | Writes an archive with one entry's content replaced, its cipher kept. |
| `mod init [--client <dir>] -o <out>` / `mod add <folder> --archive <arc> --entry <entry> --file <file>` | Creates or updates `mod.json` with the client build, and adds or updates an edited entry with its `base_sha256`. |
| `mod build <mod> --client <rom> [--effect <mfx>] -o <dir>` | Reads each edited file a mod's manifest names through its own importer: a JSON or YAML document, a `.gui.json`/`.gui.yaml` screen document, a glTF/GLB document of a model, collision mesh, object collision, motion list or camera list with its sidecar, a PNG or DDS texture, a WAV/FLAC/OGG sound, a BMFont descriptor with its sidecar, or an extracted shader package folder (`programs.json`). Verifies the client's entry against the manifest's SHA-256 and writes each edited archive into `<dir>`, with a `note` line for each thing an import changed beyond its file's values; exits 1 naming each problem, writing nothing. |
| `mod check <mod> <dir> --client <rom> [--effect <mfx>] [--position-tolerance <cm>] [--rotation-tolerance <degrees>] [--translation-tolerance <cm>] [--texel-tolerance <levels>]` | Checks the archives `mod build` wrote into `<dir>` against each edited file (by position/rotation/translation/texel tolerances or read-back) and compares every unnamed entry with the client's, byte for byte. |
| `mod diff <arc\|dir> --base <rom> [--archive <path>] -o <mod> --client-build <build> [--to json\|yaml]` | Writes the mod that rebuilds edited archives: each entry that differs from the client's as a document, and the manifest (`mod.json`; its schema is `crates/ddon-cli/schemas/mod.schema.json`). `--archive` names a single edited archive's path under `rom`. |
| `index [--dir <folder>] [--cache <file> [--rescan]]` | Indexes every archive's table, reading each archive's first bytes only, and prints the archives, the records, the records a resource tree lists and each extension it leaves out with its count. |
| `verify <folder> [--layout pc\|ps4] [--recompress] [--entries]` | Reads, writes back and compares every known file and archive under the folder; exits 1 when one does not round-trip. |
| `texture <in…> --to dds\|png [--mip <n>] [--coverage colour\|alpha] [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <dir>` / `texture <dds\|png…> --from dds\|png --like <tex> -o <tex>` | Converts `rTexture` files (local or archived with `--client`) to DDS or PNG (with `<png>.json` pixel hash sidecar), and back from DDS or per-layer PNGs. |
| `font export <gfd\|bft…> [--file 0\|1] [--pages] [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <dir>` / `font import <fnt> --sidecar <ddon.json> [--pages <dir>] -o <gfd\|dir>` | Converts `rGUIFont` or `rBrowserFont` fonts (local or archived with `--client`) to AngelCode BMFont descriptors with PNG pages, and back. |
| `event list [--rom <folder>]` / `event resolve [<event>]` / `event export [<event>] -o <dir\|gltf\|glb> [--stage] [--audio]` | Lists events, resolves `.sdl` timelines and assets, or exports timeline JSON, animated glTF/GLB cutscenes, WebVTT subtitles and audio cues/WAVs. |
| `stage deps <number>` / `stage export <number> -o <dir>` / `stage import <scene.gltf> --client <rom> --client-build <build> -o <mod>` / `stage events <number>` | Inspects stage dependencies and FSM event calls, exports a stage as one glTF scene (`st<NNNN>.ddon-stage.json` sidecar), and writes moved objects and edited models/collisions back as a mod. |
| `gui deps <path>` / `gui render <path> -o <png>` / `gui export <path> -o <dir> [--sprites] [--yaml]` / `gui import <gui> <doc> -o <gui>` | Inspects screen dependencies, renders frames to PNG, exports editable JSON/YAML screen documents, and compiles edited `.gui` files back. |
| `map export <target> [-c|--client [<folder>]] [--floor <n>] [--variant <n>] [--markers] [-o <png>]` | Stitches a stage or map floor's tiles into a PNG image with optional spot and point markers. |
| `npc export <id> [--look <n>] [--client <folder>] -o <dir>` / `enemy export <id> [--montage <n>] [--erosion idle\|active] [--client <folder>] -o <dir>` | Exports an NPC look or an enemy with its motions and optional erosion scale directly from the client's archives. |
| `sound <in…> --to wav\|flac [--layout pc\|ps4] [--client [<folder>]] [--archive <arc>] -o <dir>` / `sound import <wav\|flac\|ogg> --like <original> -o <file>` | Converts sound waves (`.xsew`) and streams (`.sngw`) (local or archived with `--client`) to WAV or FLAC, and writes edited WAV/FLAC/OGG audio back. |
| `model export <mod> [--client [<folder>]] [--status <preset>] -o <gltf\|glb>` / `model import <gltf\|glb> --sidecar <ddon.json> -o <mod>` / `render <mod\|gltf\|glb> -o <png>` | Converts models (local or archived with `--client`) to glTF 2.0 and back, or renders a preview PNG. |
| `motion export <lmt…> --model <gltf\|glb\|none> [--client [<folder>]] -o <gltf\|glb>` / `motion import <gltf\|glb> --sidecar <ddon-motion.json> --out-dir <dir>` | Converts motion lists (local or archived with `--client`) to glTF animations and back. |
| `camera export <lcm…> [--client [<folder>]] -o <gltf\|glb>` / `camera import <gltf\|glb> --sidecar <ddon-camera.json> --out-dir <dir>` | Converts camera lists (local or archived with `--client`) to animated glTF cameras and back. |
| `collision export <sbc\|col> -o <gltf\|glb>` / `collision import <sbc\|col> <gltf\|glb> -o <sbc\|col>` | Converts collision meshes and object collisions to glTF and back with rebuilt bounds and BVH trees. |
| `navmesh export <nav> [-c|--client [<folder>]] [--glb] [-o <gltf\|glb>]` / `navmesh import <gltf\|glb> [--like <nav>] [--sidecar <ddon-navmesh.json>] -o <nav>` | Converts navigation meshes (`rNavigationMesh`, local or archived) to glTF/GLB and back. |
| `shader extract <spkg> -o <dir> [--disasm] [--client [<folder>]]` / `shader pack` / `shader replace` / `shader hlsl` / `shader naga` / `shader source` / `shader programs` | Extracts, packs, replaces, decompiles (HLSL), and validates (WGSL) shader package programs and effect files (`.mfx`). |
| `export <in…> --to json\|yaml -o <dir> [--effect <mfx>] [--enrich <rom> [--translation <csv>]]` / `import <in…> -o <dir>` / `check <in…>` / `fields [<class>…] [--edits]` | Exports schema-readable files as JSON/YAML documents (with `--enrich` naming ids, enum values and `cResPath` targets), imports them back byte for byte, checks documents in memory, and prints field tables or the edit ledger. |
| `savedata export <file> -o <json>` / `savedata import <json> -o <file>` | Writes the PC client's local save files (`savedata.dat`, `editdata<n>.dat`) as JSON documents decoded field by field, and back byte for byte. |
| `catalog export <native> -o <dir> [--check]` / `names export <native> -o <dir> [--check]` / `names compare <expected> <found>` | Writes the server's catalogue of static tables (`<table>.json` + `manifest.json`) and `names.tsv`, or compares them. |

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
