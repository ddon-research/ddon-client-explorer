# ddon-client-explorer

A Rust library and command line for the files of the Dragon's Dogma Online client: read,
write, extract and export its archives and resources, in the shape of SaintCoinach for
Final Fantasy XIV. Windows first, pure Rust, no WSL.

**What works today:** the archive containers (E1). Every `.arc` of the PC client (18,918:
16,923 ARCC and 1,995 ARCS) reads and writes back byte for byte, and every entry (319,556)
inflates to its recorded size. `extract` inflates the entries into a folder; `verify` checks
every archive. The resource schemas come next (E2).

## The crates

| Crate | Purpose |
|---|---|
| `ddon-schema` | The resource file types, one module per class family, read and written in both client layouts (PC and PS4). |
| `ddon-container` | The ARC, ARCC and ARCS containers, their cipher and zlib layers: read, written back byte for byte, an entry recompressed at zlib level 6 bit for bit. |
| `ddon-explorer` | The library over a client folder: its archives, the DTI table (type id to class and extension), the check of every archive; later the export routes. |
| `ddon-cli` | The `ddon-client-explorer` binary. |
| `xtask` | The repository's checks (`cargo xtask check`). |

A GUI (`ddon-gui`) comes later.

## The command line

Today:

```
ddon-client-explorer client [--dir <folder>]   # the client folder a run would read, or why there is none
ddon-client-explorer layouts                   # the client layouts every reader and writer takes
ddon-client-explorer extract <rom> <out> [--filter glob]
                                               # every entry inflated to <out>/<archive>/<path>.<ext>
ddon-client-explorer verify <rom> [--recompress]
                                               # every archive read, written and compared; a report
                                               # per format; --recompress counts the entries a
                                               # level-6 rewrite reproduces
```

Planned, in this order of phases:

```
ddon-client-explorer
  extract  <rom> <out> [--keep-arc-layout]
  texture  <in…> --to dds|png [--mip 0]
  export   <in…> --to json|yaml
  import   <json|yaml…> --out <dir>      # back to binary, byte for byte
  sound    <in…> --to wav [--to flac]
  verify   <rom>                          # read, write and compare every resource file
```

## Building on Windows

Install Rust through [rustup](https://rustup.rs) with the MSVC toolchain (the Visual Studio
Build Tools' C++ workload provides the linker). `rust-toolchain.toml` selects the stable
channel and its components.

```
cargo build --release --locked
target\release\ddon-client-explorer.exe --help
```

The GNU target (`x86_64-pc-windows-gnu`) builds too; CI checks both.

**The checks** (what CI runs): `cargo xtask check` runs `lint` (rustfmt, clippy at
`-D warnings`, typos, no `.rs` file over 800 lines), `deny` (cargo-deny) and `coverage` (the
tests, with 80% of lines covered in each crate). They need three tools:

```
cargo install --locked cargo-deny cargo-llvm-cov typos-cli
```

## The data it needs

A Dragon's Dogma Online client folder, which this repository never contains: no game file is
committed, and the tests write their own synthetic files. The CLI takes the folder as an
argument or from the `DDON_CLIENT_DIR` environment variable, and so do the conformance tests,
which report `unavailable` when it is not set.

## Licence

MIT: see [LICENSE](LICENSE).
