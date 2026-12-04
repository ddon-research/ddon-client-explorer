# ddon-schema-derive

The derives of the resource schema; `ddon-schema-api` re-exports them: `#[derive(FieldTable)]` lists a
record's fields with their offsets and widths in each client layout, `#[resource]` makes a
version enum a resource class, and `#[model]` gives a type its serde form and JSON Schema. Each
reads the binrw declaration that states the layout.

Use them through `ddon_schema_api::core`; the expansions name its paths.

The repository: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
