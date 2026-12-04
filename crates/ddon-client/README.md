# ddon-client

The file formats of the Dragon's Dogma Online client: its archive containers and its resource
classes, read and written byte for byte in both client layouts (the PC client's 32-bit files
and the PS4 client's 64-bit ones), with each model's JSON Schema and field table.

The crate reads no file and starts no process: bytes come in and bytes go out. The client
folder on disk is `ddon-client-fs`'s; the command line is `ddon-cli`'s.

```rust
use ddon_client::Layout;
use ddon_client::ability_list::AbilityList;
use ddon_client::core::Resource;

fn round_trip(bytes: &[u8]) -> Result<Vec<u8>, ddon_client::Error> {
    AbilityList::read(bytes, Layout::Pc)?.write(Layout::Pc)
}
```

The API documentation is the crate's rustdoc (`cargo doc --open`); the repository's README
lists the commands: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
