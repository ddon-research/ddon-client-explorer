# Runtime: an export and its resolution

This view follows an interchange export (`model export --client`, `stage export`, `npc export`, `enemy export`, `gui deps`, `gui render`) from its root resource through dependency discovery and resolution to its exported files and sidecar, and then back through `mod build` and `mod check`.

The figure shows the resolver's lookup order on the left, the tree statuses in the middle, and the export and verification stages on the right. A solid arrow is data flow or lookup order; a dashed arrow is a verification comparison.

![An export and its resolution](../../diagrams/architecture-runtime-export.svg)

## Keys and references

`ddon_client::deps::references` reads each resource into its model and emits each outgoing [`Reference`](../reference/library.md) as an `Edge`, a `Need` (`Required` or `WherePresent`) and a `ResourceKey`:

- **`Path { type_id, path }`:** a resource named by its [class's](../../reference/glossary.md#class) [type id](../../reference/glossary.md#type-id) and archive path without its extension;
- **`Id(ResPathId)`:** a `cResPath` 64-bit id combining a type id hash and a path hash;
- **`File(path)`:** a file under the client's native folder outside the [archives](../../reference/glossary.md#archive), such as `usershader/DDOShaderPackage.mfx`;
- **`Record { table, id }`:** a numbered record inside a table resource, such as an object unit in `obj\om\pmparam` (`OM_PARAM`).

For GUI screens, fonts and messages, `deps::loaded_variant` substitutes the active language short name (`--language`) and, for textures and fonts, the platform token (`win`) before falling back to the path as written.

## The resolver's lookup order

`ddon_client::resolve::Resolver` resolves each `ResourceKey` through four layers in fixed priority:

1. **Pinned entries (`pinned`):** caller-supplied files keyed directly to a `ResourceKey`, overriding every other route.
2. **Loose folders (`roots`):** `<folder>/<path>.<extension>` under each loose root folder in order (such as `--tex-root` or parent folders above a material file).
3. **Native folder (`native`):** loose files under the client's native folder outside `rom`.
4. **Indexed archives (`archives`):** looked up in `ArchiveIndex` in order: the root file's own archive (`own`), then any archives named as already loaded (`loaded`, such as `ui/gui_cmn.arc` or `--loaded` arguments), then every remaining archive in sorted path order. When the native folder (`nativePC`) is opened rather than `rom` alone, `ArchiveIndex` also indexes archives outside `rom` (`SourceName::NativeArchive`, such as `sa/DX9/*.arc`).

## Origins, statuses and strictness

Each lookup returns an `Origin` recording where the bytes came from or why none were found:

| Origin | Meaning |
| --- | --- |
| `Loose` | Read from a pinned file, loose root folder or native folder. |
| `OwnArchive` | Read from the root resource's own archive. |
| `Indexed` | Read from a loaded archive or the first matching archive in sorted order; `differing` lists any other archive holding the same path with different bytes (checked for screens and fonts). |
| `RunTimeOnly` | A render target (`rRenderTargetTexture`) drawn at run time with no file on disk. |
| `Absent` | Found on no route; records `tried` routes and `held_as` if the archives hold the path under another class. |

Walking the graph with `Resolver::tree` or `Resolver::tree_with` builds a tree of `Node`s, preventing cycles over ancestor keys and omitting `WherePresent` edges that are `Absent`. Each `Node` reports a `Status`:

- **`Resolved`:** found, readable and wholly applied;
- **`RunTimeOnly`:** a render target drawn at run time (missing on disk, expected);
- **`Absent`:** missing from every route tried;
- **`Unreadable`:** found, but failed to parse or hit a reference cycle;
- **`NotApplied`:** found and read, with parts the export did not apply (for example, a parts layout's run-time group offset or an NPC's face shape).

`Completeness` sums those counts into the closing `completeness` line. Exports judge `Completeness` under `Strictness`: `Lenient` reports findings without failing, `Missing` exits 1 on any `Absent` or `Unreadable` node (ignoring `RunTimeOnly`), and `MissingAndNotApplied` (`--strict-applied`) also exits 1 on any `NotApplied` node.

## Exports, sidecars and tolerance checks

The `ddon-export` modules (`model`, `motion`, `camera`, `collision`, `stage`, `npc`, `enemy`, `gui_raster`, `shader`, `modding`) turn resolved resources into interchange files and record what those formats cannot express in a [sidecar](../../reference/glossary.md#sidecar):

- `model export` writes `<name>.gltf` or `.glb`, decoded PNG textures and `<name>.ddon.json` (the dependency tree, vertex layouts, shader bindings and unexported LOD or shadow-caster primitives).
- `motion export` writes `<name>.ddon-motion.json` (list metadata, codec kinds, shared record topology and joint mappings).
- `camera export` writes `<name>.ddon-camera.json` (list metadata, cut slots and codecs).
- `stage export` writes `st<NNNN>.ddon-stage.json` (placed layout records and entry SHA-256 hashes, linking each per-model folder's own `.ddon.json`).
- `texture --to png` writes `<png>.json` with `pixels_sha256`.

When importing back into a [mod](../../reference/glossary.md#mod), `mod build` verifies each client entry's `base_sha256` against `mod.json` and runs each importer in memory through `ddon_export::modding`. `mod check` then exports every edited entry back out and verifies both round-trip tolerances (`ddon_export::modding::validate::judge`) and unmodified entries:

| Kind | Measured against edited input | Default tolerance |
| --- | --- | --- |
| Model (`rModel`) | Largest vertex position distance | `0.01 cm` (`--position-tolerance`) |
| Motion (`rMotionList`) | Largest joint rotation and translation delta per frame | `0.5 degrees` (`--rotation-tolerance`), `0.01 cm` (`--translation-tolerance`) |
| Camera (`rCameraList`) | Largest eye/target rotation and translation delta per frame | `0.5 degrees`, `0.01 cm` |
| Texture (`rTexture`) | Largest per-channel texel delta | `32` of `255` (`--texel-tolerance`) |
| Document | Decoded bytes | Exact byte match |

Every entry a mod does not name is compared against the client archive byte for byte, and every entry in each built archive is read back and checked against the schema.
