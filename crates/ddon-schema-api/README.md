# ddon-schema-api

The kernel of Dragon's Dogma Online's resource schema: the `Resource` trait every class
implements, the client build a file belongs to (its platform and its eight-digit build number)
and the read context every read and write takes, the binary building blocks the classes'
records are made of, and the errors. Its derives (`#[resource]`, `#[model]`,
`#[derive(FieldTable)]`) are `ddon-schema-derive`'s, re-exported in `ddon_schema_api::core`.

The resource classes themselves are `ddon-schema`'s. The crate reads no file and starts no
process: bytes come in and bytes go out.

The repository: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
