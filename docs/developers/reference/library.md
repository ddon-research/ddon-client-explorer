# The library's entry points

The calls a program starts from, per crate. Each crate's API documentation lists every item; this page names the entry points. The crates and their layers are on [Building blocks](../architecture/building-blocks.md).

## ddon-client: the storage and the schema

`ddon-client` re-exports the whole resource schema (`ddon-schema`), so every class's module is reachable as `ddon_client::<module>`.

| Entry | What it does |
| --- | --- |
| `container::Archive::read(bytes, &cipher)` / `Archive::write(&cipher)` | An [archive](../../reference/glossary.md#archive) taken apart and written again; `Archive::Resources` holds the entries, `Archive::Ids` an ARCS file's ids. |
| `container::Cipher::pc()` | The PC client's archive key. |
| `container::Entry::inflate` / `set_content` / `info` | An entry's file, a new file for it, and its record (path, [type id](../../reference/glossary.md#type-id), sizes). |
| `container::ResourceArchive::new` / `relayout` | A new archive, laid out afresh. |
| `catalog::all` / `by_class` / `by_extension` / `by_file_extension` | The classes the schema reads, as `ClassInfo`. |
| `ClassInfo::round_trip(bytes, layout)` / `convert(bytes, from, to)` / `field_table(layout)` / `findings(bytes, layout)` | Any class by name: read and write back, convert between the PC and PS4 [layouts](../../reference/glossary.md#layout), the field table, and what the game's load would not take. |
| `dti::class_of(type_id)` / `dti::type_id_of(extension)` | The class a type id names, and back. |
| `index::ArchiveIndex::build(&source, &names, &cipher, build)` | Every archive's table, by path and by key, read through a byte source; `resolve` and `open_entry` find and read an entry. `SourceName::NativeArchive` indexes archives outside `rom` (such as `sa/DX9/*.arc`) when the native folder is opened. |
| `deps` / `resolve` | The resources a file names, and where each is found: the dependency trees `stage deps`, `gui deps`, `model export --client`, `npc export` and `enemy export` walk ([the export and resolution view](../architecture/runtime-export.md)). |
| `server_catalog::read_all` / `manifest` / `TABLES` | The [catalogue](../../reference/glossary.md#catalogue) of the client's static tables. |
| `names` | The [names table](../../reference/glossary.md#names-table): a row per id with the message that names it. |
| `source` | Archives and loose files held in memory, as a byte source. |

## ddon-client-fs: a client folder on disk

| Entry | What it does |
| --- | --- |
| `ClientFolder::resolve(named, is_dir)` / `ClientFolder::from_env()` | The [client folder](../../reference/glossary.md#client-folder) from an argument or `DDON_CLIENT_DIR`, or why there is none. |
| `FsSource::client(&dirs)` | The folder as a byte source for `ArchiveIndex` (`rom` archives, native archives outside `rom` via `SourceName::NativeArchive`, and loose native files). |
| `verify` | Every known file and archive read, written back and compared. |

## ddon-export: exports for readers

Each format is a feature, none on by default.

| Feature | Entry | What it does |
| --- | --- | --- |
| `document` | `document::export` / `export_viewed` / `import`, `mod_manifest`, `edit_ledger`, `convo_graph` | A model as a JSON or YAML [document](../../reference/glossary.md#document), with the names of its ids where a reader is given, and back; `json_schemas` gives each class's document schema, `mod_manifest` reads and writes `mod.json`, `edit_ledger` builds the [edit ledger](edit-ledger.md), and `convo_graph` builds `rScheduler` timelines and `rAIFSM` / `rScenario` / `rPawnQuestTalk` node graphs. |
| `model` | `model::export` / `model::import`, `motion`, `camera`, `collision`, `navmesh`, `stage`, `npc`, `enemy`, `event` | A model as glTF with its textures and a [sidecar](../../reference/glossary.md#sidecar), and back; motion lists (`motion::export` / `import`), camera lists (`camera::export` / `import`), collisions (`collision::export` / `import`), navigation meshes (`navmesh::export` / `import`), stages (`stage::export` / `import`), NPCs (`npc::export`), enemies (`enemy::export`) and cutscenes (`event::export`) as glTF. |
| `document`, `model` | `modding::{archive, buffer, diff, references, validate}` | In-memory atomic archive patching, field-level JSON diffs, reference integrity checks and round-trip tolerance validation (`Tolerances`, `judge`). |
| `texture` | `texture::import` and the conversions | A texture as DDS, RGBA levels or PNG, and a texture from them. |
| `sound` | `sound::decode` / `decode_stream`, `sound::encode_wav` / `encode_flac`, `sound::import_wave` / `import_stream` / `rewrap_stream`, `WaveBlocks`, `StreamBlocks`, `SngwReader` | A sound's samples as 16-bit PCM (whole or block by block), encoded to WAV or FLAC, and imported back into `.xsew` or `.sngw`. |
| `font` | `font::export` / `font::import` | A GUI or browser font as BMFont with PNG pages, and back. |
| `gui` | `gui_raster::render`, `gui`, `map_stitch` | A screen's draw list drawn into an RGBA image, editable `.gui` JSON/YAML document conversion (`gui::export_document` / `import_document`), and stitched 2D floor map PNG generation (`map_stitch::stitch_floor_png`). |
| `shader` | `shader::translate` / `Translation::wgsl` / `ShaderError` | A Direct3D 9 shader model 3 program translated into a naga module, validated and written as WGSL. |

An export writes its files through a `sink::Sink`: a folder the caller writes, or `sink::MemorySink` in memory.

## ddon-render: offscreen rendering and planning

| Entry | What it does |
| --- | --- |
| `Scene::read` / `Camera::fit` / `MaterialPatch` | Reads a glTF or GLB document on the CPU into a scene of draws, materials, textures and bounds, supports live material overrides (`MaterialPatch`), and fits a camera to it. |
| `Renderer::new` / `Renderer::draw` | Opens a wgpu adapter and draws a `Scene` into an sRGB image (`Shot`, `View`, `Look`, `Shading`, `Fill`). |
| `Renderer::on_device` / `upload` / `encode` / `Target` / `Blit` | Embeds the renderer on an existing wgpu device (used by the window), uploads a scene once, encodes frames into an offscreen `Target` (with optional `wire::WireOverlay` and `billboard::BillboardBatch` overlays), and blits to a render pass. |
| `plan::{ScenePlan, BatchData, BatchLimits, MeshSlice}` | Device-free render planning: image mipmaps, sampler slots, packed surface and frame uniforms, merged geometry batches and ordered draw steps. |

## Errors

Every library returns typed errors (`thiserror`) and never panics on a file's content: a file that does not read is an error naming where it stopped.
