# Cross-cutting concepts

Four ideas run through every crate: the document contract, the proof of the round trip, the edit ledger, and conformance against a real client.

The figure shows the document contract at the top, a file's bytes, its model and its document with the four calls between them, and below it the four kinds of [byte field](../../reference/glossary.md#byte-field) the edit ledger tells apart. Its colours are the legend's: an opaque field is the one kind that keeps a class from being editable.

![The document contract and the edit ledger](../../diagrams/architecture-concepts.svg)

## The document contract

Every class has a reader, a writer and a document:

- `read` takes a file's bytes in one [layout](../../reference/glossary.md#layout) to the class's model;
- `write` takes the model back to bytes, computing every [derived field](../../reference/glossary.md#derived-field);
- `export` writes the model as a [document](../../reference/glossary.md#document) that names its class and layout and holds every value under its field's name;
- `import` reads a document back to the model, refusing a value that does not fit and naming its place.

The contract is that `write(read(bytes)) == bytes` for every file of the client, and `import(export(model)) == model`, so an unedited document imports to the file's own bytes. A part of a file the model has no fields for stays in it as bytes, so the contract holds for every file of a class as soon as the class is read, before every part of it is named.

Each class's document has a JSON Schema (`crates/ddon-cli/schemas/<class>.schema.json`, written by `cargo xtask schemas`), for an editor to check a document as it is written.

## The round-trip proof

A round trip is checked byte for byte, never by a looser comparison, and a check that did not run is reported *unavailable*, never passed. It is checked at three scales, each a [quality scenario](quality.md#scenarios) with the check that holds it:

- each class's unit tests write synthetic files with the schema and compare;
- the [conformance](#conformance) rows read named client files and compare;
- `verify` reads, writes back and compares every known file and archive of the client, and with `--entries` every archive entry by its class; each class is reported as `load-deep` (read into its model) or `carried` (kept whole as bytes).

An interchange format that loses precision (a mesh's positions, a motion's or camera list's rotations and translations, a texture's texels) is checked with a stated tolerance instead, by `mod check`; where the interchange file still holds the original's values, the import writes the original's bytes.

## The edit ledger

A class can read and write back every file before every value in it can be edited. The [edit ledger](../../reference/glossary.md#edit-ledger) says how far each class is: it walks each class's document schema, finds each field that holds bytes, and reads its kind from the schema's `x-edit` keyword. A class is [editable](../../reference/glossary.md#editable-class) when each of its byte fields is a [payload](../../reference/glossary.md#payload) or derived. All 297 classes in the schema are editable (276 directly and 21 by files), with zero opaque classes. `fields --edits` prints it; [its reference](../reference/edit-ledger.md) lists the kinds.

## Conformance

The unit tests run anywhere, on synthetic files. The [conformance](../../reference/glossary.md#conformance) suite, a test binary of its own in each crate that has one, reads the client folder `DDON_CLIENT_DIR` names: each row reads one named file or a stated sample and checks the explorer against the client. A row that walks the whole client is marked for the [milestone run](../../reference/glossary.md#milestone-run). [Build and test](../how-to/build-and-test.md#conformance) gives the commands.

## Evidence for a layout

A type's layout cites its source, by the header or the function that defines it, beside the type. The [client data site](https://ddon-research.github.io/ddon-data-s2/) holds those sources and explains them; `cargo xtask docs-check` compares the schema's field tables with its class pages ([Add a typed field](../how-to/add-a-typed-field.md#1-find-the-layouts-source) shows it in use).
