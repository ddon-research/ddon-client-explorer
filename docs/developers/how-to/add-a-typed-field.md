# Add a typed field and prove its round trip

A class whose document holds an [opaque field](../../reference/glossary.md#opaque-field), raw bytes with no names, is not [editable](../../reference/glossary.md#editable-class). This guide turns such bytes into named fields: it declares their layout in the schema, marks what the writer computes, proves that every file still writes back the same, and checks that the [edit ledger](../../reference/glossary.md#edit-ledger) moved. You need a checkout that builds ([Build and test](build-and-test.md)) and, for the conformance row of step 4, a client folder.

## 1. Find the layout's source

A layout comes from a source that says so: the client's code, its headers, or a documented format, never a guess from sample files. The [client data site](https://ddon-research.github.io/ddon-data-s2/) gives each class's layout with the header that declares it: start from the class's page under its [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/). `cargo xtask docs-check --docs <ddon-data-s2>/docs` compares the schema's field tables with those pages and names each disagreement.

## 2. Declare the fields in the schema

Each class lives in a module of `crates/ddon-schema/src/`. A record is a Rust struct read and written with binrw, with the schema's derives. The example is the format chunk of a sound wave, whose class is on the data site's [sound classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/) page:

```rust
/// The `fmt ` chunk of a Microsoft ADPCM wave, `ADPCMWAVEFORMAT` (`mmreg.h`).
#[derive(FieldTable)]
#[field_table(record = "ADPCMWAVEFORMAT")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Format {
    /// `wFormatTag`, [`FORMAT_ADPCM`].
    #[field(name = "wFormatTag")]
    #[br(assert(format_tag == FORMAT_ADPCM))]
    pub format_tag: u16,
    /// `nChannels`.
    #[field(name = "nChannels")]
    pub channels: u16,
    // …
}
```

- `#[derive(FieldTable)]` and `#[field(name = …)]` give the record its field table under the names the source uses, which `fields` prints and the docs check compares.
- `#[model]` makes it a value of the class's [document](../../reference/glossary.md#document), with its JSON Schema.
- The doc comment cites the source of the layout by its header or function.

Replace the field that held the bytes with the new record. Where some files hold bytes the new layout does not read (another version, an unexpected tag), keep them as a variant of their own that holds the bytes, so that every file still reads and writes back the same.

## 3. Mark what the writer computes and what an import writes

Bytes that remain in the document say through the `x-edit` keyword what they are to an editor:

```rust
#[serde(with = "crate::bytes")]
#[schemars(extend("x-edit" = {"kind": "payload", "route": "sound import"}))]
bytes: Vec<u8>,
```

A size, a count or a padding the writer computes is not a field the document holds: the writer derives it, whatever the document says, and the schema marks a field it keeps for that reason `{"kind": "derived"}`. [The edit ledger's reference](../reference/edit-ledger.md) lists the four kinds.

## 4. Prove the round trip

Every layout change is proved at three levels, from synthetic unit fixtures to the whole client:

- **A unit row:** in the crate's `tests/it/`, a row of the class's `rstest` table that writes a synthetic file with the schema, reads it, writes it back and compares the bytes, and one row per refused shape. No game file is committed.
- **A conformance row:** a row of `tests/conformance` over one named client file, or a stated sample, that reads it, writes it back and compares byte for byte; it reports *unavailable* without a client folder. Run it with `cargo xtask conformance <family>`.
- **The whole client:** `ddon-client-explorer verify <rom> --entries` reads, writes back and compares every file of every class; it is part of the [milestone run](../../reference/glossary.md#milestone-run).

## 5. Check the ledger and the snapshots

```powershell
cargo run --release -p ddon-cli -- fields --edits <class>
cargo xtask schemas
cargo xtask public-api
```

`fields --edits` shows the class's byte fields after the change, and its last line, `classes editable N of M`, the count it moved. `cargo xtask schemas` writes the class's document schema into `crates/ddon-cli/schemas/`; `cargo xtask public-api` takes the new public items into the API snapshots. Then run the gate: [Build and test](build-and-test.md).
