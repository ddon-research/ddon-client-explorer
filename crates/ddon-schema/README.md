# ddon-schema

The resource classes of the Dragon's Dogma Online client, read and written byte for byte in
both client layouts (the PC client's 32-bit files and the PS4 client's 64-bit ones), with each
model's JSON Schema and field table, the catalog of classes and the DTI class table. Each class
cites the builds its versions' layouts hold for.

The crate reads no file and starts no process: bytes come in and bytes go out. Archives are
`ddon-client`'s, the client folder on disk `ddon-client-fs`'s.

```rust
use ddon_schema::Layout;
use ddon_schema::ability_list::AbilityList;
use ddon_schema::core::Resource;

fn round_trip(bytes: &[u8]) -> Result<Vec<u8>, ddon_schema::Error> {
    AbilityList::read(bytes, Layout::Pc)?.write(Layout::Pc)
}
```

The repository: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
