# Runtime: an edit and its write-back

This view follows one [archive entry](../../reference/glossary.md#archive-entry) from the client's archive to an edited document and back into a new archive: the path every edit takes, whether it starts at the command line (`extract`, `export`, `import`, `mod build`) or at the library.

The figure shows the steps in order. A box is bytes or a file, or a value in memory; an arrow is the call or the program that turns one into the next.

![An edit and its write-back](../../diagrams/architecture-runtime-edit.svg)

## The steps

1. **The archive is taken apart.** `container::Archive::read` reads the archive's header and table and, for an ARCC archive, deciphers it with the client's key (the data site's [archive page](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/) gives the format). Each entry keeps its stored bytes as the archive holds them.
2. **The entry is inflated.** `Entry::inflate` gives the entry's file. Where zlib's level 6 does not give back the stored stream, the archive's manifest records the stored stream, so `pack` can write it unchanged.
3. **The file is read into its model.** The entry's [type id](../../reference/glossary.md#type-id) names its [class](../../reference/glossary.md#class), and the class's reader reads the file in its [layout](../../reference/glossary.md#layout) into a model: named fields, and bytes where no layout is known.
4. **The model is exported.** `ddon-export`'s `document` writes the model as a JSON or YAML [document](../../reference/glossary.md#document) naming its class and layout; with enrichment, the names of ids go beside them in a document for reading, which the import refuses. A model, texture, sound or font goes to its own interchange format with a [sidecar](../../reference/glossary.md#sidecar).
5. **An editor changes the document.**
6. **The document is imported.** The import reads the document against the class's schema and refuses a value that does not fit, naming its place in the document; `check` runs this step and writes nothing.
7. **The model is written.** The class's writer writes the model, computing every [derived field](../../reference/glossary.md#derived-field), such as a size or a count.
8. **The archive is written again.** `Entry::set_content` compresses the file the client's way (`ddon-deflate`, bit for bit), and `Archive::write` lays the archive out again under its cipher.

Without an edit, steps 3 to 7 give back the file's own bytes: that is the [round trip](../../reference/glossary.md#round-trip) every class is held to, and `mod check` checks it for every entry a mod does not name. [Cross-cutting concepts](concepts.md) says how it is proved.

## Where the bytes come from

The library reads no file. At the command line `ddon-client-fs` gives the bytes: a client folder through its byte source, and the index of every archive's table, which finds an entry by path or by key without reading the rest of the archive. In the window the same index is built from a cache, so only the archives that changed are read again.
