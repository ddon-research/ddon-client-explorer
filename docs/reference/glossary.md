# Glossary

The words these pages use that a reader cannot assume: the client's own terms as the explorer meets them, and the explorer's terms for what it does with them. A page links a term here at its first use, and each row is also the term's hover on every page. Where a term names a part of the client's data, its row links the [client data site](https://ddon-research.github.io/ddon-data-s2/), which explains the format; this glossary says only what the explorer does with it.

## The client's files

| Term | Meaning | In depth |
| --- | --- | --- |
| <a id="client-folder"></a>Client folder | the folder of an installed client that holds its files: the native folder (`nativePC`) or the `rom` folder in it. The explorer reads it and never writes into it | [Commands](../manual/reference/commands.md#the-client-folder) |
| <a id="client-build"></a>Client build | the number that names a release of the client, such as `02030004`, as the client folder's `dlinfo/versionlist` records it | [Context and scope](../developers/architecture/context.md) |
| <a id="layout"></a>Layout | one of the two binary forms of the client's files: the PC client's 32-bit files and the PS4 client's 64-bit ones. Every reader and writer takes both | [Versions and extensions](https://ddon-research.github.io/ddon-data-s2/reference/versions-and-extensions/) |
| <a id="archive"></a>Archive | a file (`.arc`) that holds many of the client's files as compressed [entries](#archive-entry); an ARCC archive is also enciphered, an ARCS file lists ids of resources held elsewhere | [Archive (ARC, ARCC, ARCS)](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/) |
| <a id="archive-entry"></a>Archive entry, entry | one file inside an [archive](#archive): its path, its [class's](#class) type id, and its compressed bytes | [Archives](https://ddon-research.github.io/ddon-data-s2/explanation/resources/archives/) |
| <a id="class"></a>Class, resource class | the kind of a client file, such as a model (`rModel`) or a sound (`rSoundSourceMSADPCM`); the file's extension or its entry's type id names it, and its class decides how the explorer reads it | [Resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) |
| <a id="type-id"></a>Type id, DTI id | the 32-bit number an [archive entry](#archive-entry) carries to name its [class](#class); the client's class table maps each number to a class name | [The library's entry points](../developers/reference/library.md) |
| <a id="xfs"></a>XFS | a container format of the client that stores a tree of objects with their own class descriptions; many game data files are XFS files | [XFS](https://ddon-research.github.io/ddon-data-s2/reference/formats/xfs/) |
| <a id="rtbl2"></a>rTbl2 | a table format of the client's game data: a header and rows of fixed fields | [rTbl2](https://ddon-research.github.io/ddon-data-s2/reference/formats/rtbl2/) |

## What the explorer does

| Term | Meaning | In depth |
| --- | --- | --- |
| <a id="document"></a>Document | a client file written as JSON or YAML: its class, its [layout](#layout) and every value under its field's name. Editing the document and importing it gives the file back | [Your first edit](../manual/tutorials/first-edit.md) |
| <a id="round-trip"></a>Round trip | reading a file and writing it back unchanged. The explorer's guarantee is that a round trip gives the same bytes, checked byte for byte | [Cross-cutting concepts](../developers/architecture/concepts.md#the-document-contract) |
| <a id="sidecar"></a>Sidecar | a JSON file an export writes beside a glTF document, font or picture with what that format has no place for, so the import can rebuild the client file | [Export a model to glTF](../manual/how-to/export-a-model.md) |
| <a id="manifest"></a>Manifest | a JSON file that lists what to rebuild: an archive's manifest (`<archive>.arc.json`, from `extract`) lists its entries for `pack`; a mod's manifest (`mod.json`) lists each edited file for `mod build` | [Commands](../manual/reference/commands.md) |
| <a id="mod"></a>Mod | a folder of edited files and its [manifest](#manifest), from which `mod build` writes new archives and `mod check` checks them against the client | [Your first edit](../manual/tutorials/first-edit.md) |
| <a id="edit-buffer"></a>Edit buffer | the in-memory store of staged edits held by the window until exported as a [mod](#mod) or written back with explicit confirmation | [Modding and edit safety](../manual/features/modding-and-editing.md) |
| <a id="enrichment"></a>Enrichment | optional human-readable metadata (`enriched`) added beside raw [document](#document) fields from client tables and translations; import ignores it | [Documents, tables and game text](../manual/features/documents-tables-and-text.md) |
| <a id="montage"></a>Montage | a named combination of model parts, colour sets and material presets (`rDDOModelMontage`) applied when drawing or exporting a character or enemy | [Models and materials](../manual/features/models-and-materials.md) |
| <a id="navmesh"></a>Navmesh, navigation mesh | a stage polygon mesh (`rNavigationMesh`) marking walkable surfaces and links used for pathfinding | [Collisions and navmeshes](../manual/features/collisions-and-navmeshes.md) |
| <a id="byte-field"></a>Byte field | a field of a [document](#document) that holds raw bytes rather than named values; the [edit ledger](#edit-ledger) says what each one is to someone editing | [The edit ledger](../developers/reference/edit-ledger.md) |
| <a id="payload"></a>Payload | a [byte field](#byte-field) that an import writes from an editable file of its own, such as a sound's samples from a WAV file (`sound import`) | [The edit ledger](../developers/reference/edit-ledger.md#the-four-kinds) |
| <a id="derived-field"></a>Derived field | a [byte field](#byte-field) the writer computes from the other values, whatever the document holds, such as a size or a count | [The edit ledger](../developers/reference/edit-ledger.md#the-four-kinds) |
| <a id="by-files"></a>By-files | a [byte field](#byte-field) kept only for a value its readable form cannot express: the class is editable where no file needs it, which only its files tell | [The edit ledger](../developers/reference/edit-ledger.md#the-four-kinds) |
| <a id="opaque-field"></a>Opaque field | a [byte field](#byte-field) kept as the file holds it, with no named field or import for it; a class with one is not [editable](#editable-class) | [The edit ledger](../developers/reference/edit-ledger.md#the-four-kinds) |
| <a id="editable-class"></a>Editable class | a [class](#class) each of whose [byte fields](#byte-field) is a [payload](#payload) or [derived](#derived-field), so every value of its files can be edited by name | [Check which classes can be edited](../manual/how-to/check-editable-classes.md) |
| <a id="edit-ledger"></a>Edit ledger | the list `fields --edits` prints: each class's [byte fields](#byte-field) with their kind, and how many classes are [editable](#editable-class) | [The edit ledger](../developers/reference/edit-ledger.md) |
| <a id="completeness"></a>Completeness | the last line of a dependency export (`stage export`, `npc export`, `model export --client`): how many of the resources a file names were found and applied | [Commands](../manual/reference/commands.md) |
| <a id="catalogue"></a>Catalogue | the client's static tables, written by `catalog export` as one JSON file per table for a game server to load | [Export the catalogue for a server](../developers/how-to/server-catalogue.md) |
| <a id="names-table"></a>Names table | `names.tsv`, a row per stage, area, item, enemy, NPC, quest and other id with the message that names it, written by `names export` | [Export the catalogue for a server](../developers/how-to/server-catalogue.md) |
| <a id="conformance"></a>Conformance | the tests that read a real client folder and check the explorer against it; they report *unavailable* without one, never passed | [Build and test](../developers/how-to/build-and-test.md#conformance) |
| <a id="milestone-run"></a>Milestone run | every [conformance](#conformance) test and `verify` over the whole client folder: about an hour, run on the main line rather than for each change | [Build and test](../developers/how-to/build-and-test.md#the-milestone-run) |
| <a id="port"></a>Port | a trait through which pure code reads what lies outside it, such as a byte source an archive is read through; an adapter implements it | [Architecture decisions](../developers/architecture/decisions.md) |
| <a id="drawing-tests"></a>Drawing tests | the tests that draw a model on a graphics adapter; on a machine without a GPU they are skipped and reported *unavailable*, never passed | [Deployment](../developers/architecture/deployment.md#ci) |
| <a id="public-api-snapshot"></a>Public API snapshot | the list of a library crate's public items, kept in `xtask/public-api/`; a change that removes or alters an item listed there fails until the snapshot is written again on purpose | [Quality requirements](../developers/architecture/quality.md#q8) |
| <a id="quality-scenario"></a>Quality scenario | a quality goal made testable: what happens, how the explorer must respond, the measure that decides it, and the check that holds it | [Quality requirements](../developers/architecture/quality.md) |
