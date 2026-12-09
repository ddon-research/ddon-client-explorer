# Building blocks

The explorer is a Cargo workspace of the crates below and `xtask`. This page names each crate, what it holds, and which crates it may use.

The figure shows the crates of the product and their dependencies, as `xtask/architecture/crates.tsv` allows them; an arrow points from a crate to one it depends on. The test kit and `xtask` are left out: [Architecture decisions](decisions.md) shows the layer rules that place them.

![The crates](../../diagrams/architecture-building-blocks.svg)

## The crates

| Crate | Layer | What it holds | Published |
| --- | --- | --- | --- |
| `ddon-schema-derive` | pure | The derives: a record's field table, and a class's read and write, from its binrw declaration. | yes |
| `ddon-schema-api` | pure | The schema's kernel: the `Resource` trait, the client build and the read context, the binary building blocks every class is made of, the errors. | yes |
| `ddon-schema` | pure | Every resource class: its model, read and write in both layouts; the catalog of classes; the class table that maps a [type id](../../reference/glossary.md#type-id) to a class. | yes |
| `ddon-client-api` | pure | The storage's [ports](../../reference/glossary.md#port): the byte source an archive or a loose file is read through, as a range or a stream, and the resource index a key is found in. | yes |
| `ddon-deflate` | pure | zlib's raw deflate at level 6, bit for bit: the stream the client's archives hold, so a recompressed entry gives back the client's bytes. | yes |
| `ddon-client` | pure | The client's storage over the schema it re-exports: the archives (`container`), the index of every archive's table (`index`), what a file names and where it is found (`deps`, `resolve`), the names of ids (`names`), the server's tables (`server_catalog`), a model posed by a motion (`pose`), a screen in one state (`gui_scene`). | yes |
| `ddon-export` | pure | The exports for readers, each a feature: `document` (including `mod_manifest` and the [edit ledger](../../reference/glossary.md#edit-ledger)), `model` (models, motions, cameras, collisions, stages, NPCs and enemies), `texture`, `sound`, `font`, `gui`, `shader`, and `modding` (which requires `document` and `model`). Reads the client through `ddon-client`, never the file system. | yes |
| `ddon-client-fs` | adapter | A client folder on disk: finding it, its byte source, listing its archives and their files, `verify`. | yes |
| `ddon-render` | adapter | Draws a glTF document into an offscreen image on the GPU (`Renderer`, `Scene`, `Uploaded`, `Target`, `Blit`) over a device-free planning module (`ddon_render::plan`: mipmaps, sampler slots, surface and frame uniforms, merged geometry batches and ordered draw steps) ([what runs where](deployment.md); [its tests without a GPU](risks.md#r3)). | no |
| `ddon-cli` | app | The command line, `ddon-client-explorer`: arguments, the environment, files, output. | no |
| `ddon-gui` | app | The window, `ddon-client-explorer-gui`: the tree, the panes, the palette. | no |
| `ddon-client-test` | test kit | What the tests share: schema-written fixtures, a synthetic client in memory, a counting byte source, the conformance support. | no |

`xtask` (tool) holds the checks and generators: the gate, the architecture tests, the class-table generators, the document schemas, and this site's checks.

## Inside the schema

A new format is a module of `ddon-schema`, not a crate: one module per class or family (the rTbl2 tables, the [XFS](../../reference/glossary.md#xfs) classes, the models, the sounds…). The catalog (`ddon_schema::catalog`) lists every class with its extension, family and versions, and gives each a `ClassInfo` whose `round_trip`, `convert` and `field_table` work on any class by name. The formats themselves are documented on the client data site: [archive](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/), [XFS](https://ddon-research.github.io/ddon-data-s2/reference/formats/xfs/), [rTbl2](https://ddon-research.github.io/ddon-data-s2/reference/formats/rtbl2/).
