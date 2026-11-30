# ddon-client-explorer

A Rust library and command line for the files of the Dragon's Dogma Online client: read,
write, extract and export its archives and resources, in the shape of SaintCoinach for
Final Fantasy XIV. Windows first, pure Rust, no WSL.

**What works today:** the archive containers (E1), the schema framework (E2),
rTexture (E5), the first E3 classes, the JSON and YAML documents (E5B) and `sound` (E5C).

- Every `.arc` of the PC client (18,918: 16,923 ARCC and 1,995 ARCS) reads and writes back byte
  for byte, and every entry (319,556) inflates to its recorded size; `extract` inflates the
  entries into a folder.
- `ddon-schema` reads and writes the generic `rTbl2` table (156 classes, 153 of them with loose
  files; 5 more listed unread, each with its reason) and `MtSerializer`'s XFS (21 standalone
  classes) in both client layouts: 16,375 of 16,375 loose files of those classes (11,694 rTbl2,
  4,681 XFS) round-trip byte for byte, and every XFS file also through the PS4 layout and back.
- rTexture: 81,927 of 81,927 `.tex` files round-trip byte for byte, and each also through the
  PS4 layout (64-bit subresource offsets, moved by the table's growth) and back. `texture`
  writes them as DDS, or as PNG with the channel transform MT's own `BCX_*` formats need.
- E3's first batch, each class every one of its loose files byte for byte: rSoundSourceMSADPCM
  (90,483 `.xsew` RIFF waves), rEffectList (17,181 `.efl`), rEffectAnim (11,125 `.ean`),
  rSoundBank (7,175 `.sbkr`), rGUIMessage (6,840 `.gmd`), rSoundRequest (5,811 `.srqr`),
  rMsgSet (4,655 `.mss`), rCollision (3,350 `.sbc`), rRenderTargetTexture (1,773 `.rtex`) and
  rQuestTextData (1,355 `.qtd`), 149,748 files; the four whose PS4 layout differs (rGUIMessage,
  rSoundBank, rSoundRequest, rCollision) also through it and back; and rSoundStreamRequest
  (1,323 `.stqr`), also through the PS4 layout and back.
- E3's second batch, the same way: rMaterial (14,122 `.mrl`), rModel (14,048 `.mod`), rLayout
  (13,648 `.lot`), rZone (3,141 `.zon`), rScheduler (2,476 `.sdl`), rDDOModelMontage (2,038
  `.dmt`), rEffectProvider (1,882 `.epv`), rMotionList (1,818 `.lmt`) and rObjCollision (1,383
  `.col`), 54,556 files. rModel, rMaterial, rScheduler and rDDOModelMontage also through the PS4
  layout and back, every file (the last three by the reconstructor's host translations, their
  data kept as PC bytes), and rMotionList's 1,273 of 1,818: the PS4 writer refuses the other
  545, whose four zeros before a record the PS4 layout cannot tell from its padding. rZone reads
  its whole body by fields (the memory header, the XFS contents pool and extensions, the layout
  elements and their shapes, the groups and the grids) and the PC layout only.
- `export` writes every file of a class the schema reads as a JSON or YAML document naming its
  class and layout (a texture's pixels in a sidecar `.pixels` file), and `import` writes it back:
  303,929 of 303,929 loose files (11,694 rTbl2 of 153 classes, 4,681 XFS of 21, 81,927 rTexture,
  205,627 of E3's twenty) come back byte for byte through each form, floats with their exact bits
  and byte buffers as base64.
- `sound` writes the rSoundSourceMSADPCM waves as WAV or FLAC (16-bit PCM, the same
  samples ffmpeg's decoder gives); the PC's 19,274 `.sngw` streams
  (rSoundSourceOggVorbis) are refused, since no source states their container.
- `verify` reports all of them: a line per schema class and per archive format, and exits 1
  when a file does not round-trip.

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
ddon-client-explorer verify <rom> [--layout pc|ps4] [--recompress]
                                               # round-trip each known class's loose files and every
                                               # archive, a line per class and per archive format;
                                               # --recompress counts the entries a level-6 rewrite
                                               # reproduces; exits 1 when a file fails
ddon-client-explorer texture <in…> --to dds|png [--mip 0] --out <dir> [--layout pc|ps4]
                                               # .tex files (or folders of them) as DDS, or one
                                               # mip as PNG, a line per format converted
ddon-client-explorer export <in…> --to json|yaml --out <dir> [--layout pc|ps4]
                                               # each file of a known class as <file>.json or
                                               # <file>.yaml, a texture's pixels in <file>.pixels
ddon-client-explorer import <in…> --out <dir> [--layout pc|ps4]
                                               # each document back to its file, byte for byte, in
                                               # the document's layout or the one named
ddon-client-explorer sound <in…> --to wav|flac --out <dir> [--layout pc|ps4]
                                               # .xsew waves (or folders of them) as 16-bit WAV or
                                               # FLAC, a line per encoding converted
```

Planned, in this order of phases:

```
ddon-client-explorer
  extract  <rom> <out> [--keep-arc-layout]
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
