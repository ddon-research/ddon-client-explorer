# Context and scope

This page draws the explorer's boundary: who uses it, what it reads and writes, and which systems lie outside it.

The figure shows the explorer in the middle and its neighbours around it. A solid arrow is a flow of commands or data; the dashed arrow is a reference only, from the code's layouts to the pages that document them.

![Context](../../diagrams/architecture-context.svg)

## The neighbours

| Neighbour | What passes |
| --- | --- |
| A player or modder | Commands and the window's selections in; listings, reports and exported files out. The [user manual](../../manual/index.md) is theirs. |
| A developer | Their program links the library crates: `ddon-client` for the storage and the schema, `ddon-export` for the exports, `ddon-client-fs` for a folder on disk. |
| The [client folder](../../reference/glossary.md#client-folder) | Read only: the archives under `rom` (and, when `nativePC` is opened, archives outside `rom` such as `sa/DX9/*.arc` and loose native files), and `dlinfo/versionlist` for the [client build](../../reference/glossary.md#client-build). The explorer writes new archives elsewhere, never into it. |
| Exports | Documents (JSON, YAML), glTF scenes, PNG and DDS pictures, WAV and FLAC sounds, BMFont fonts, each with its [sidecar](../../reference/glossary.md#sidecar) where the format has no place for something; each imports back to the client's form. |
| Editors | Blender, image and audio editors, a text editor: they edit the exports, and the explorer names the export options an editor must keep (Blender's glTF attributes, tangents and bone influences; a 30-frame scene rate for motions). |
| A game server | Takes the [catalogue](../../reference/glossary.md#catalogue) and the [names table](../../reference/glossary.md#names-table), or reads them in its own process through `ddon-client`. |
| The [client data site](https://ddon-research.github.io/ddon-data-s2/) | Documents the formats, the classes and the game's features. Each type in the code cites the header or function that defines its layout, and these pages link the data site's page of each class or format. |

## Scope

In scope: every file of the season 1 (`01010004` through `01020003`, PC) and season 2 (`02030004` through `02030010`, PC and PS4) clients; reading, writing back, exporting and importing them; the dependency trees between them (a model's materials and textures, a stage's layouts and objects, a screen's fonts and messages). Out of scope: running the game, the network protocol, and changing the client folder in place.
