
Summary:
1. ddon-extractor gets its reuse from a `Resource` base, a header value with four shapes, a template-method read and write, a registry keyed by (extension, header), and model kept apart from parsing and output. In Rust: a `Resource` trait with associated constants, generic header types and a registry enum the macro writes. The inheritance chain does not carry over.
2. binrw covers the record shapes of rTbl2 (156 classes), the XFS header and database, the rZone frame and the rMotionList table. A version is data: one enum variant per version, with a raw `Unknown` fallback (§6). What binrw cannot do: the XFS value stream, writing offsets (no `BinWrite` for `FilePtr`), padding that must be zero, the trailing-byte check, and the four PC-image crossings. Each gets one shared helper.
3. One `Resource` trait, one `resources!` registry (replacing five parallel 20-arm matches) and one derive crate (field tables, the resource attribute) remove the repetition.
4. Target: one domain crate `ddon-client` (`core`, `container`, `resource::<category>`), a proc-macro crate, two adapters (`ddon-client-fs`, `ddon-cli`), and xtask for dev tooling (`docs_check` moves there). The zlib fork becomes a git dependency and `vendor/` goes.
5. Migration: the shared core first, with every class adapted behind the trait and no byte change. Then one category per package on disjoint files, conformance counts after each. Rewrite the flat classes; adapt the dynamic and pointer-heavy ones.

---

# EXPLORER-DESIGN-1: the explorer's target design (037 B24)

**Inputs:**
- `D:/ddon-client-explorer`, main at 621bce9.
- `D:/ddon-extractor`, its working tree.
- The binrw 0.15.2 and binrw_derive 0.15.2 sources in `~/.cargo/registry`.
- The scope research, `specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md`: its Comparison table and prototype results.

**Limits:** I only read. The brief allows only this report, so I compiled no prototype, and every sketch below is unverified as code (see "Not verified"). §6 holds the coordinator's two binding inputs (2026-11-30): a version is data, and zlib comes from git. §2, §3, decision 3, decision 10 and the package cut already follow §6.

## Measurements

| What | Command (input as named) | Count |
|---|---|---|
| Per-class `pub const MAGIC` | `rg -c 'pub const MAGIC' crates/ddon-schema/src crates/ddon-cli/src` | 21 files |
| Per-class `pub const VERSION` | same, `pub const VERSION` | 19 files |
| Hand `expect("magic"…)` checks | `rg -c 'expect\("(the )?magic"'` | 14 files |
| `reader.finish()` (trailing check) | `rg -c 'reader.finish\(\)'` | 20 files, 22 sites |
| `Writer::default()` (hand writer) | `rg -c 'Writer::default\(\)'` | 24 files, 25 sites |
| `pub fn field_table` | `rg -c 'pub fn field_table'` | 23 files, 24 sites |
| `pub fn read(bytes: &[u8], layout: Layout)` / `pub fn write(&self, layout: Layout)` | `rg -c` | 13 / 14 files |
| Parallel matches over the 20 `Single` classes | read of `catalog.rs`: `class()`, `extension()`, `widths_differ()`, `read()`, `field_table()`, `Model::single()`, `Model::write` | 5 or more 20-arm matches in one file |
| binrw users | `rg -n 'binrw' crates/*/src` | only `ddon-container/src/format.rs` (ARCHIVE_HDR, RESOURCE_INFO) |
| rTbl2 class shapes | Python over `tbl2/classes.rs` (inline `-c`, no file kept) | see the breakdown below the table |
| ddon-extractor size | `fd -e java . lib-api` / `lib-common` / `lib-season2` | 81 / 524 / 405 Java files |
| ddon-extractor registry entries | `rg -c 'new ClientResourceFile'` | 100 in `ClientResourceFileManager` (common), 81 in `ClientResourceFileManagerSeason2` |
| binrw `FilePtr` writing | `rg -n 'impl.*BinWrite for FilePtr\|impl.*BinRead for FilePtr' binrw-0.15.2/src/file_ptr.rs` | only `impl BinRead` (line 207); no `BinWrite` |
| binrw attribute keywords | `binrw_derive-0.15.2/src/binrw/parser/keywords.rs` | align_after/before, args, assert, calc, try_calc, count, magic, map/try_map, map_stream, offset, pad_after/before/size_to, parse_with/write_with, pre_assert, restore_position, seek_before, temp, import, err_context, dbg, … |
| binrw `magic =` | `parser/types/magic.rs` | takes a literal only (`Lit::ByteStr`, `Lit::Int`, …); a `const` path is refused |
| binrw `calc` can use later fields | `codegen/write_options/struct.rs:76-93` | the writer destructures every field (`let Name { .. } = self;`) before writing any, so a count written first can be computed from a later field |
| rStageAdjoinList | `rg -n -m3 rStageAdjoinList crates xtask` | only `ddon-explorer/src/dti_table.rs:30` (`0x09ec0f2e`, `sal`); `ddon-schema` does not read it |
| zlib fork references | `rg -n vendor Cargo.toml deny.toml typos.toml`; `rg -n 'allow-git\|unknown-git\|\[sources\]' deny.toml` | `Cargo.toml:10` (`exclude`), `:39-40`; `deny.toml:19` (comment), `[sources]` at 36 with `unknown-git = "deny"` at 38; `typos.toml:2` |

The rTbl2 class shapes, from that Python run:
- 156 classes in `CLASSES` and 5 in `UNREAD`.
- 36 read fields out of DWARF member order.
- 20 have fixed-array elements, and 13 have dotted (nested) paths.
- 6 hold counted lists, and 2 hold embedded tables.
- 8 have a `loadCore` head.
- 3 interleave two arrays, as `rAdjLimitParam`'s `Max[0], Min[0], Max[1]…` does.

## 1. ddon-extractor's architecture

### The modules (Gradle)

- **`lib-api`** holds the abstractions:
  - `io`: the `BufferReader` and `BufferWriter` interfaces, with `BinaryReader` and `BinaryWriter` over a `ByteBuffer`;
  - `entity`: `Resource` and `FileHeader`;
  - `logic.resource.deserialization`: `ClientResourceDeserializer<T>`, `ClientResourceFileDeserializer<T>`, `FileHeaderDeserializer` and `ReflectionDeserializer`;
  - `logic.resource.serialization`: `ClientResourceSerializer<T>`, `ClientResourceFileSerializer<T>` and the Jackson string serializers;
  - `datatype` (Vector3f, Matrix, AABB, …), `crypto` (Blowfish, zlib, CRC) and `error` (MagicValidationFailed, VersionValidationFailed, FileParsingIncomplete);
  - the `packet` side.
- **`lib-common`** holds the resources every season shares:
  - category packages, `entity/<category>` and `deserialization/<category>` (game_common 70 files, EM 50, stage 49, base 43, …);
  - closed sets as enums in `entity/<category>/meta/*`;
  - the registry base `ClientResourceFileManager`, the archive deserializers, and `inspection` (capabilities).
- **`lib-season1`, `lib-season2`, `lib-season3`** hold the season-only resources. Each has a `ClientResourceFileManagerSeasonN extends ClientResourceFileManager` that registers its own (extension, header) pairs.
- **`cli` and `desktop`** are the adapters and depend on every lib; **`lib-test`** holds the tests.

### Base types and what they share

- **`Resource`** is an abstract class holding `fileHeader` and `FileSize`. Every top-level model extends it, e.g. `AchievementDataList extends Resource { List<AchievementData> }`.
- **`FileHeader`** is the value `(magicString, magicBytesLength, versionNumber, versionBytesLength)`. It has four shapes, which `identifyFileHeaderCandidates` tries: magic4+ver2, magic4+ver4, ver4 and ver2. A class's magic and version are registry data (`new FileHeader("LMT\0"…)`, `new FileHeader(15, 4)`), never constants in its own code.
- **`ClientResourceFileDeserializer<T>`** is a template method:
  1. read the header the registry expects;
  2. call the abstract `parseClientResourceFile`;
  3. refuse leftover bytes;
  4. set the size and the header.

  `ClientResourceFileSerializer<T>` mirrors it: it writes the header, calls the abstract writer and checks the size.
- **`BufferReader`** offers generic combinators: `readArray(Function)` (u32-counted), `readFixedLengthArray`, `readArray(ToLongFunction count, …)`, `readMtString`, `readVector3f`. A record's own code is then only its field sequence: `AchievementDeserializer` is about 15 lines.
- **The registry** is a `Map<Pair<extension, FileHeader>, ClientResourceFile<T>>`. One extension with two versions resolves to two deserializers, which is how seasons coexist. This is version as data (§6).
- **`@MetaInformation`** marks derived fields (translations looked up in other files) apart from file data. `ResourceMetadataLookupUtil` fills them.
- **`ReflectionDeserializer`**, with `@DataType(u32…)` and `@ResourceHeader`, is an unfinished declarative route. Its TODO states the intent, "Replace a majority of manually crafted deserializer logic", which is binrw's role here.
- **`ResourceInspectionCapability`** `(extensionRecognized, headerMatched, deserializable, textSerializable, binarySerializable)` keeps capabilities as data.

### What translates to Rust

| ddon-extractor | Rust |
|---|---|
| The `Resource` base class | A trait with associated constants and provided `read` and `write`: the template method without inheritance |
| `FileHeader`'s four shapes | A `Magic<M>` zero-sized type, plus a version enum per class whose variants carry the version word (§6) |
| `readArray(fn)` combinators | binrw's `count =`, `args_iter` and `until_eof`, with `#[bw(calc)]` for the count |
| The (extension, header) registry | A `resources!` declarative macro that writes the closed `AnyResource` enum and its lookups once |
| `meta/*` enums | Rust enums with `#[brw(repr = u32)]` |
| Season subclasses | No subclassing: a `Layout` argument, and version variants in each resource type |
| `@MetaInformation` | Kept out of the domain model: an enrichment service in an application module, reading other files through the client-folder adapter |
| Capabilities | A `const` set of flags on the class info |

### What does not translate

- Storing `fileHeader` and `FileSize` in the model: the explorer computes both. The version stays in the model only as the variant it selects.
- Lombok's generated accessors.
- Jackson's `@class` polymorphism, which serde's externally tagged `AnyResource` covers.
- `ReflectionDeserializer`, whose work a proc macro does at compile time.
- The deep chain from `ClientResourceFileManager` to the season managers.

## 2. The schema with binrw

### Shared core (one module, every class uses it)

```rust
/// The read and write context every resource takes: binrw's `import`.
#[derive(Clone, Copy, Debug)]
pub struct Ctx { pub layout: Layout }

/// A magic word: zero-sized in the model, checked on read, written on write.
/// One definition replaces 21 `MAGIC` constants and 14 `expect("magic")` calls.
/// A magic mismatch means "not this class", so it stays a check; a version is never one (§6).
pub struct Magic<const M: u32>;          // BinRead: read u32, == M or Err(BadMagic{pos})

/// A pointer-sized word: u32 on PC, u64 on PS4; the PC write refuses > u32::MAX.
pub struct Word(pub u64);                // BinRead/BinWrite with Args = Ctx

/// Bytes no field holds, which must be zero (binrw's `pad_*` skips without checking).
pub struct Zeros<const N: usize>;        // and `ZerosW` sized by the layout: Args = Ctx

/// An offset relative to a base, `None` for zero (rMotionList's `pmotion`).
pub struct RelOffset(pub Option<u32>);   // Args = (base, end): checks it lands inside

pub trait Resource: Sized + Serialize + DeserializeOwned
where Self: for<'a> BinRead<Args<'a> = Ctx> + for<'a> BinWrite<Args<'a> = Ctx>
{
    const CLASS: &'static str;       // "rMotionList"
    const EXTENSION: &'static str;   // "lmt"
    const PS4: Ps4Route;             // Same | Direct | ViaPc(&'static Crossing) | Refused(&'static str)

    /// Template method: route, binrw read, EOF check (`Error::Trailing`), error mapping.
    fn read(bytes: &[u8], layout: Layout) -> Result<Self, Error> { core::read_file(bytes, layout) }
    fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> { core::write_file(self, layout) }
    /// The version the file holds, and whether it is the season 2 build's (§6).
    fn version_status(&self) -> VersionStatus;
}

/// Field rows: derived (`#[derive(FieldTable)]`) from the binrw type, never hand-written.
pub trait FieldTable { fn field_table(layout: Layout) -> Vec<FieldRow>; }
```

- `core::read_file` does once what each class does today: the 20 `reader.finish()` checks and the `CROSSING.read` calls.
- `Error` gets one `From<binrw::Error>` that keeps the position (binrw's error carries it) and the assert's text.
- A `Ps4Route::Refused` means the explorer cannot write that layout back identically. It is never a refusal because the game's load would refuse the file.

### Class 1: an rTbl2 class (`rAIPawnOrder`, `.pao`)

```rust
/// rTbl2<T>::loadRoot after the version: the class's head, the count, the records.
#[binrw]
#[brw(little, import(ctx: Ctx))]
pub struct Tbl2Body<R: Tbl2Record> {
    #[brw(args(ctx))]
    pub head: R::Head,                       // () for the default loadCore (148 of 156)
    #[br(temp)]
    #[bw(try_calc = u32::try_from(records.len()))]
    count: u32,
    #[br(count = count, args { inner: ctx })]
    #[bw(args(ctx))]
    pub records: Vec<R>,
}

pub trait Tbl2Record { type Head; }

/// Generated by `cargo xtask tbl2`: one record type per version the evidence cites. The
/// declaration order is loadData's read order (36 of 156 classes read out of member order);
/// DWARF's member offset rides on the field.
#[binrw] #[brw(little, import(_ctx: Ctx))]
#[derive(Serialize, Deserialize, FieldTable)]
pub struct CAIPawnOrderParamV15 {
    #[field(name = "mID", member_offset = 0x8)]           pub id: u32,
    #[field(name = "mOrderType", member_offset = 0xc)]    pub order_type: u32,
    // … mOrderGroup, mOrderCategory, mEnableFrame (f32), mOrderAttrFlag, mOrderSpID, mOrderAttrActID
    #[field(name = "mOrderAttrActGroup", member_offset = 0x28)] pub order_attr_act_group: BitSet, // u32 words count, calc on write
    #[field(name = "mActionCancelFlag", member_offset = 0x38)]  pub action_cancel_flag: u32,
}
impl Tbl2Record for CAIPawnOrderParamV15 { type Head = (); }

/// The resource: the version word selects the variant (§6).
#[binrw] #[brw(little, import(ctx: Ctx))]
#[derive(Serialize, Deserialize)]
pub enum AIPawnOrder {
    #[brw(magic = 15u32)] V15(#[brw(args(ctx))] Tbl2Body<CAIPawnOrderParamV15>), // season 2's getDataVersion()
    Unknown { version: u32, #[br(parse_with = binrw::helpers::until_eof)] bytes: Vec<u8> },
}
```

- **No version constant.** There is no single accepted version; this replaces the first report's `Tbl2Class::VERSION`. The generator emits the season 2 record type from the reconstruction. It writes another version's type only from a cited source, and until then that version reads as `Unknown` (§6).
- **The other shapes:**
  - fixed arrays (`elems[0..8]`) become `[u32; 9]`, and dotted paths become nested `#[binrw]` structs;
  - `MtString` becomes `NullString` wrapped as `Text`;
  - `res_ptr<T>` becomes a shared `ResRef { class: Text, #[br(if(!class.is_empty()))] path: Option<Text> }`;
  - a counted list becomes `#[br(temp)] n: u32` with `count = n`;
  - an embedded table is a field of that table's version enum type.
- **The one gap: interleaved arrays** (3 classes). One binrw field is one contiguous read, so `Max[0], Min[0], Max[1]…` cannot fill two array fields. Helper: `Interleaved<T, const K: usize, const N: usize>` reads `[[T; K]; N]`, with `column(k)` accessors and field rows named `mGuardAtkAdjMax[i]`.
- **Prior proof.** The scope prototype already rebuilt `rAIPawnOrder` byte-identical from 43 lines of binrw (scope.md, prototype table: 1 of 1 files, 43 records).

### Class 2: XFS (`MtSerializer`)

```rust
#[binrw] #[brw(little, magic = b"XFS\0", import(ctx: Ctx))]
pub struct XfsHeader {
    pub major_version: u16,     // data (§6): 15 in every file read so far; another is read, labelled, written back
    pub minor_version: u16,
    pub max_object_id: u32,
    pub reserved: u32,
    #[br(temp)] #[bw(calc = layout.object_num)] object_num: u32,       // from the layout pass
    #[br(temp)] #[bw(calc = layout.database_size)] database_size: u32,
}

#[binrw] #[brw(little, import(ctx: Ctx, pool: &Pool))]
pub struct PropertyData {
    #[brw(args(ctx))] name_offset: Word,                 // read: resolve in pool; write: pool.at(name)
    #[br(map = Param32::from_bytes)] #[bw(map = |p: &Param32| p.into_bytes())]
    pub param32: Param32,                                // modular-bitfield: type, attr, bytes:15, disable
    #[brw(args(ctx))] pad: ZerosW,                       // PS4 padding1
    pub offset: u32, pub count: u32,
    // setter/setcount low words at their per-layout offsets: a `PerLayout<…>` helper
}
```

What binrw cannot express here:

- **(a) The value stream.** Its shape comes from the database the file has just declared: each object's properties and their `MtProperty::TYPE`. Its reader is an interpreter, not a fixed type. It stays hand-written, as a manual `impl BinRead for Class` with `Args = (&[ObjectType], Ctx)` on binrw's reader and error types. The current `xfs/values.rs` (343 lines) is that code and moves over mostly unchanged.
- **(b) The offsets on write:** the object table, the pool offsets and `database_size`. binrw has no `BinWrite` for `FilePtr`, so a layout pass fills them:
  1. `fn layout(&self, ctx) -> XfsLayout` builds the pool (first-use order, padded to 4) and every offset from the model;
  2. the writer takes them through `#[bw(args(&layout))]` and `#[bw(calc = …)]`.

  `write_database` already computes the same values by hand; only where they come from changes.
- **(c) `bytes` equals the pointer width** for the four pointer types: a check after the read that uses the context, `#[br(assert(param32.bytes_ok(ctx.layout)))]`.

### Class 3: rZone (`.zon`, PC only today)

```rust
#[binrw] #[brw(little, magic = 7_237_498u32, import(ctx: Ctx))]
#[derive(Serialize, Deserialize)]
pub enum Zone {
    #[brw(magic = 2_016_020_100u32)] V2016020100(#[brw(args(ctx))] ZoneV1),   // season 2's DATA_VERSION
    Unknown { version: u32, #[br(parse_with = binrw::helpers::until_eof)] bytes: Vec<u8> },
}

#[binrw] #[brw(little, import(ctx: Ctx))]
#[br(assert(header == Header::of_parts(&layout_elements, &groups, &grid, …), "memory header does not match the parts"))]
pub struct ZoneV1 {
    pub broad_phase_mode: u32,
    #[br(temp, assert(name_len < 512))] #[bw(try_calc = u32::try_from(category_name.len()))] name_len: u32,
    #[br(count = name_len, map = Text::from)] #[bw(map = Text::as_bytes)]
    pub category_name: Text,
    pub category_dti_id: u32,
    pub category_attribute: u32,
    #[br(temp, args(broad_phase_mode))]
    #[bw(try_calc = Header::of_parts(&layout_elements, &groups, &grid, contents_list_num, …), args(*broad_phase_mode))]
    header: Header,                                       // counts written before the parts: calc sees later fields
    pub contents_list_num: u32,                           // kept (held inside Header on disk; see the note)
    #[brw(args(Ctx::PC))] pub contents_pool: Xfs,
    #[br(parse_with = args_iter(header.shape_types.iter().copied()))]
    pub layout_elements: Vec<LayoutElement>,              // each element's args: its shape type
    #[br(parse_with = args_iter(header.groups.iter().map(|g| (g.clone(), broad_phase_mode))))]
    pub groups: Vec<Group>,
    #[br(if(broad_phase_mode == 2 && header.whole_grid.cell_num != 0), args(layout_elements.len()))]
    pub grid: Option<Registered>,
    #[br(count = header.global_layout_index_num)] pub global_layout_indices: Vec<u32>,
    #[br(count = header.unique_id_num)]           pub unique_ids: Vec<u32>,
}
```

- **What maps directly:** every rZone shape. That covers:
  - the magic and the version variant;
  - the length-prefixed name;
  - `if` for the grids, and `args_iter` for per-element arguments;
  - `count` from a temporary header;
  - a header computed on write by `try_calc` from later fields (binrw destructures every field first).
- **The fail-closed check.** "The header equals the parts" becomes an assert on the struct. It is a round-trip condition, not a game-load condition.
- **Simplified in the sketch.** `contents_list_num` sits inside the header on disk, so the real type reads it in `Header` and exposes it with `map`.
- **The PS4 layout.** It stays `Ps4Route::Refused`, because no PS4 zone has been compared, so the explorer cannot yet write that layout identically.
- **What stays code:** `Header::of_parts`, about the size of the current `header()` (30 lines).

### rMotionList, in brief

- `Magic<LMT\0>`, then a version enum: `#[brw(magic = 67u16)] V67(…)` plus `Unknown`.
- The count is a temporary `u16` with `calc`, and the table is `Vec<RelOffset>` with `args(base = 8 + 4*n, end)`. `data` is read with `#[br(parse_with = until_eof)]`.
- The PS4 route is `Ps4Route::ViaPc(&motion::CROSSING)`. The existing pc32 code that widens and narrows whole images (material, scheduler, montage, motion) stays one shared mechanism behind the trait, outside binrw.

### The FilePtr write gap: the options

1. **A layout pass plus `#[bw(calc)]` or `args` (chosen).** It computes the offsets from the model before writing. It is deterministic, testable as a pure function, and already this crate's convention: lib.rs says "the writer's layout pass computes every offset".
2. **Backpatching in a `write_with` function.** binrw writers are `Write + Seek`, so a placeholder can be patched once its target's position is known. It is fine for one forward pointer, but it hides the layout in the order of I/O, so it is rejected as the default.
3. **Offsets kept in the model**, as `FilePtr`'s read does. Rejected: the model would hold values the writer must recompute anyway, and a stale offset breaks the round trip.

A web search ("binrw FilePtr BinWrite writing offsets backpatch issue") found no maintained third-party solution, so the design relies on none.

### What binrw cannot express, and the helper for each

| Gap | Helper (in `core`) |
|---|---|
| A magic as a named constant (`magic =` takes a literal) | `Magic<M>`, or the `#[resource]` attribute emitting the literal |
| Versions | Variant magics on the version enum, plus `Unknown` (§6) |
| Padding that must be zero (`pad_*` does not check) | `Zeros<N>`, `ZerosW` (sized by the layout) |
| Trailing bytes after the root | the EOF check in `core::read_file` |
| Pointer-sized words | `Word` (Args = Ctx) |
| Writing offsets | a layout pass + `calc`/`args` |
| Relative offsets with bounds | `RelOffset` |
| Interleaved arrays (3 rTbl2 classes) | `Interleaved<T, K, N>` |
| Streams the file describes (XFS values) | a manual `BinRead`/`BinWrite` impl whose args are the database |
| Translating whole images between PC and PS4 (4 classes) | `Ps4Route::ViaPc(&Crossing)` in `read_file`/`write_file` |
| Per-layout field offsets inside a record (XFS PROPERTYDATA) | `PerLayout<T>` reading at positions the context selects, or two record types under one enum |

## 3. Shared abstractions

- **The `Resource` trait** (§2) has the associated constants `CLASS`, `EXTENSION` and `PS4`, and provided `read`, `write` and `version_status`. The DTI id comes from the registry's table, not a per-class constant. Today that table is `ddon-explorer/src/dti_table.rs`, which moves into the domain as data.
- **The `resources!` registry macro** takes one line per class, with its versions (§6): `MotionList => "rMotionList", "lmt", season2 67;`. A `tables!` line does the same for the 156 generated rTbl2 types. From these lines it generates:
  - `enum AnyResource`, tagged for serde;
  - the `ClassInfo { class, extension, dti, ps4, season2_version, capabilities }` statics;
  - `by_extension`, `by_class` and `by_dti`;
  - `AnyResource::read(info, bytes, layout)`, `.write(layout)`, `.convert(from, to)`, `.field_table(layout)` and `.version_status()`.

  It removes `catalog.rs`'s hand matches (5 or more × 20 arms) and the split into `Format::{Tbl2, Xfs, Texture, Single}`. The 21 standalone XFS classes become one-line aliases of `XfsResource<const CLASS…>` (or a newtype each) in the same registry.
- **`#[derive(FieldTable)]`**, a proc macro in `ddon-client-derive`, walks a binrw struct's fields and emits `FieldRow`s:
  - each field's type gives its `FieldTable` or `FieldKind`: u32, f32, `[T; N]`, `Word` (the layout's width), `Vec` (variable);
  - `#[field(name = "mID", member_offset = 0x8)]` gives the source name and the DWARF offset;
  - one table per version variant.

  It replaces the 24 hand `field_table` functions and the hand `FIELDS` arrays, and the documentation check gets the same rows by construction.
- **`#[resource(class = "rMotionList", ext = "lmt", magic = b"LMT\0", ps4 = …)]`** is an attribute macro. It expands to `#[binrw] #[brw(little, magic = …, import(ctx: Ctx))]` and the `impl Resource`, and it checks that the type is a version enum ending in `Unknown`. A class module then holds only its struct declarations. An attribute macro is needed because a derive cannot add attributes.
- **The round trip as a capability, not a method per class.** One generic `round_trip::<R: Resource>(bytes, layout)` and one helper for test tables live in the crate's `tests/`. The document export is serde on `AnyResource`, written once.
- **What stays outside the macros:** the XFS interpreter, the pc32 crossings and the layout passes in the style of `Header::of_parts`. Each is domain logic with one implementation.

## 4. The target crate layout

```
crates/
  ddon-client/            domain library (pure: bytes in, models and bytes out; no fs, env, process)
    src/core/             Layout, Ctx, Error, Text, Word, Magic, Zeros, RelOffset, Interleaved, VersionStatus,
                          Resource, FieldTable, FieldRow, read_file/write_file, Ps4Route, Crossing
    src/container/        rArchive (from ddon-container): format, cipher (key as an argument), zlib
                          (zlib-bitexact-rs as a git dependency, §6)
    src/resource/
      table/              Tbl2Body<R>, the version enums + generated.rs (156 classes) + UNREAD
      xfs/                header, database, value interpreter, the 21 standalone classes
      texture/            rTexture, rRenderTargetTexture
      sound/              wave, sound_bank, sound_request, stream_request
      effect/             effect_anim, effect_list, effect_provider
      model/              model, material, collision, obj_collision
      motion/             motion_list, montage, scheduler (+ their crossings, from pc32/)
      stage/              zone, stage_layout
      text/               gui_message, msg_set, quest_text
    src/catalog.rs        resources! registry, DTI table (data)
    tests/                behaviour through the public API only (round trips, refusals, case tables)
  ddon-client-derive/     proc-macro: #[resource], #[derive(FieldTable)]  (a proc macro must be its own crate)
  ddon-client-fs/         adapter: client folder discovery (DDON_CLIENT_DIR), archive listing on disk, entry paths
  ddon-cli/               adapter: clap, export/import (serde_json, serde-saphyr), PNG/WAV/FLAC encoding
xtask/                    dev tooling: tbl2 generator, docs-check (moved out of ddon-cli), coverage, sizes
```

**Why each boundary:**
- **`ddon-client`** is one domain library because the formats nest: rZone holds XFS, and archives hold every class. Separate crates would push `pub(crate)` readers across crate lines, which is today's `read_from` problem.
- **`ddon-client-derive`** must be its own crate because Cargo requires that of a proc macro. It only generates code and has no runtime.
- **`ddon-client-fs`**: the file system and the environment are the edge. The domain takes bytes and a key, so it stays testable without a client folder.
- **`ddon-cli`**: argument wiring and the media encoders (image, hound, flacenc, symphonia) are output adapters. The domain does not pull them in.
- **`xtask`**: generators and documentation checks change no product output. `docs_check` (about 2,000 lines in `ddon-cli/src/docs_check*`) is dev tooling inside a product crate today.
- **No port trait yet.** The repository's rule asks for two real implementations first. A `FileSource` port (loose files versus archive entries) comes with the first feature that resolves `res_ptr` paths across files, such as the enrichment service.

**The domain library's public API:**
1. `Layout`, `Error`, `Text`, `VersionStatus`.
2. `trait Resource`: `R::read(&[u8], Layout)`, `r.write(Layout)`, `r.version_status()`.
3. `catalog::{by_extension, by_class, by_dti} -> Option<&'static ClassInfo>`, and `catalog::ALL`.
4. `AnyResource::read(&ClassInfo, &[u8], Layout)`, `.write(Layout)`, `.convert(from, to)`, and serde.
5. `trait FieldTable`, and `ClassInfo::field_table(Layout) -> Vec<FieldRow>`.
6. `container::Archive::{read(bytes, key), entries(), write(key)}`, and `container::Entry`.
7. The model types of each category module (`resource::stage::Zone`, …), all `pub` and serde.

## 5. The migration

**The invariant.** After every package, the conformance test over the client folder gives the same counts of files read and files identical. The test is `crates/ddon-cli/tests/conformance.rs`, which checks `write(read(f)) == f` byte for byte per class and layout. The count of files read may only grow, as versions that are refused today become readable (§6). Exported documents are compared as well, except where a package declares a change.

**Order:**
1. **CORE-1: the shared core and the registry; no format rewritten.**
   - Add `core/` (the helpers above, `VersionStatus`, `From<binrw::Error>`), `Resource`, `FieldTable` and the `resources!` registry.
   - Implement `Resource` for every existing class by adapting: the trait methods call the existing `read` and `write`.
   - Replace `catalog.rs`'s matches with the macro.
   - No byte can change, and conformance proves it.
   - Files: `lib.rs`, `stream.rs`, `catalog.rs`, the new `core/`, and the CLI's dispatch sites.
2. **DERIVE-1:** `ddon-client-derive` with `FieldTable` and `#[resource]`, proven on rMotionList rewritten in binrw as the canary (version enum included).
3. **One category per package.** Each rewrites its classes as binrw types with the derive, switches each class's version check to a version enum, and runs conformance after. The packages hold disjoint files and can run in parallel once steps 1 and 2 land:
   - TABLE-1 (`tbl2/*` + `xtask/src/tbl2*`): the generator emits typed records, one per cited version. This changes the document shape from a positional `Vec<Value>` to named fields: an intended output change, declared.
   - TEXT-1: gui_message, msg_set, quest_text.
   - SOUND-1: wave, sound_bank, sound_request, stream_request.
   - EFFECT-1: effect_anim, effect_list, effect_provider.
   - MOTION-1: montage, scheduler, `pc32/{motion,montage,scheduler}.rs`, `pc32.rs`.
   - MODEL-1: model, material, collision, obj_collision, `pc32/material*`.
   - XFS-1: `xfs/*`. The header and the database move to binrw; the value interpreter is adapted onto binrw's reader.
   - STAGE-1: zone, stage_layout. It runs after XFS-1 because zone embeds Xfs.
   - TEXTURE-1: texture, render_target, `image.rs`.
4. **CRATES-1, last, so the earlier packages keep their paths:**
   - fold `ddon-container` into `ddon-client::container`;
   - rename `ddon-schema` to `ddon-client` (mechanical);
   - split `ddon-explorer` into the fs adapter and the domain's DTI data;
   - move `docs_check` to xtask.
5. **Tests, inside each category package.** Each package moves its own `#[cfg(test)] mod tests` (e.g. `xfs/tests.rs`, `zone/tests.rs`, the inline tests in `motion_list.rs`) to `tests/`, against the public API.

**Rewrite or adapt?**
- **Rewrite** the flat and record-shaped classes: rTbl2, text, sound, effect, rZone's frame and rMotionList. Their read and write pairs collapse into one declaration each. Adapting them would keep both halves and the duplication.
- **Adapt** where binrw adds little: the XFS value stream, the four pc32 crossings and model's pointer-heavy layouts. Move them behind the trait, onto the shared helpers, without rewriting their logic.
- **Adapting everything first** (CORE-1) is cheap and safe. It gives a green baseline that each rewrite is compared against.

## Decisions

1. **binrw for every record shape.**
   - Why: it was the scope research's choice, and it declares magic, asserts, counts and layout arguments (proven by the prototype and the container).
   - Rejected: the hand `Reader`/`Writer` per class, which is the duplication the user named. Also rejected: deku, which matches binrw's capability and gives no reason to switch.
2. **Offsets from a layout pass plus `calc`/`args`.**
   - Why: it is pure, testable, and already the crate's convention.
   - Rejected: backpatching writers (the layout hides in I/O order), and offsets stored in the model (stale values break round trips).
3. **A magic as a const-generic zero-sized type or an attribute-macro literal; versions as enum variants.**
   - Why: each class has one source, and one code path does the checking.
   - Rejected: per-module constants (21 today), and ddon-extractor's runtime `FileHeader` values, which move the check from compile time to run time.
4. **A closed `AnyResource` enum that `resources!` generates.**
   - Why: exhaustive matches, serde tagging, and no hand-written arms.
   - Rejected: `dyn Resource` trait objects (no serde without `typetag`, no exhaustiveness), and `inventory` registration (it happens at link time and is unordered).
5. **rTbl2 as generated typed structs, one per cited version.**
   - Why: real APIs and named fields, with the field tables and binrw from one declaration.
   - Rejected: keeping the runtime interpreter over `&'static [Field]`, which exposes values only by position.
   - Cost: an intended change in the document shape.
6. **Our own proc macros, `FieldTable` and `#[resource]`.**
   - Why: field tables are the second-largest repetition, and only an attribute macro can add binrw's attributes.
   - Rejected: declarative macros wrapping whole structs, which cannot sit cleanly beside binrw's derive attributes.
7. **The crossing between PC and PS4 images as a `Ps4Route` on the trait.**
   - Why: one shared mechanism for four classes.
   - Rejected: binrw's `map_stream`, which would hide a two-way, fail-closed translation inside I/O.
8. **One domain crate with category modules, a proc-macro crate, fs and CLI adapters, and dev tooling in xtask.**
   - Why: the formats nest, and the edges are the file system, the environment and the media encoders.
   - Rejected: a crate per format family (readers cross crate lines), and `docs_check` inside the product.
9. **Adapt first, then rewrite per category.**
   - Why: a green baseline exists before any byte can move.
   - Rejected: a big-bang rewrite, which leaves no baseline to bisect against.
10. **A version selects a variant (binrw `magic` on the version enum), with a raw `Unknown { version, bytes }` variant last.**
    - Why: the explorer reads every version its client files hold and writes each back byte for byte. The game's own version check is reported (`VersionStatus`), never enforced (the user, through the coordinator, 2026-11-30).
    - Rejected: one accepted version per class (today's `expect("version")`, which refuses real files such as rStageAdjoinList's later version), and a version field with a hand `match` per class (duplication).
11. **zlib-bitexact-rs as a git dependency at tag `v0.131.1-level6`; `vendor/` deleted.**
    - Why: the user's input (2026-11-30). The fork's README states what it patches.
    - Rejected: keeping the vendored copy.

## The package cut (disjoint files)

| Package | Files | After |
|---|---|---|
| ZLIB-GIT-1 | `Cargo.toml` (lines 10, 38-40), `deny.toml` (`[sources]`, comment line 19), `typos.toml` line 2, `vendor/` (deleted), `Cargo.lock` | none (land first) |
| CORE-1 | `ddon-schema/src/{lib,stream,catalog}.rs`, new `src/core/`, the CLI's dispatch sites in `ddon-cli/src/{lib,document,fields,verify}.rs` | none |
| DERIVE-1 | new `crates/ddon-client-derive/`, `motion_list.rs` (canary) | CORE-1 |
| TABLE-1 | `tbl2.rs`, `tbl2/*`, `xtask/src/tbl2*` | DERIVE-1 |
| TEXT-1 | `gui_message*`, `msg_set*`, `quest_text.rs` | DERIVE-1 |
| SOUND-1 | `wave*`, `sound_bank*`, `sound_request*`, `stream_request*` | DERIVE-1 |
| EFFECT-1 | `effect_anim*`, `effect_list*`, `effect_provider.rs` | DERIVE-1 |
| MOTION-1 | `montage.rs`, `scheduler.rs`, `pc32.rs`, `pc32/{motion,montage,scheduler}.rs` | DERIVE-1 |
| MODEL-1 | `model*`, `material*`, `collision*`, `obj_collision.rs`, `pc32/material*` | MOTION-1 (shares `pc32.rs`) |
| XFS-1 | `xfs.rs`, `xfs/*` | DERIVE-1 |
| STAGE-1 | `zone*`, `stage_layout*` | XFS-1 |
| TEXTURE-1 | `texture*`, `render_target.rs`, `image.rs` | DERIVE-1 |
| CRATES-1 | crate renames, the `ddon-container` fold, the `ddon-explorer` split, `ddon-cli/src/docs_check*` → xtask | all above |

rStageAdjoinList (`.sal`) is not read today. Its versions go to TABLE-1, or to a later table batch if it falls in `UNREAD`'s territory.

## 6. The coordinator's binding inputs (2026-11-30)

### A. A version is data

**The rule.** The explorer is not the reconstructor. A reader refuses only a file its writer could not give back byte for byte: truncation, a non-zero byte no field holds, or trailing bytes it does not keep. The game's `getDataVersion()` check is a fact about the file, never a reason to refuse it.

**The pattern.** Magic on enum variants is what `ddon-container`'s `ArcKind` already does, and `until_eof` is in `binrw::helpers`.

```rust
/// rStageAdjoinList (`.sal`): every version the client folder holds.
#[binrw] #[brw(little, import(ctx: Ctx))]
#[derive(Serialize, Deserialize)]
pub enum StageAdjoinList {
    /// The season 2 build's version (`getDataVersion()`, cited to its load).
    #[brw(magic = 2u32)] V2(#[brw(args(ctx))] Tbl2Body<CStageAdjoinV2>),
    /// The later version some files hold; its layout cited to a source (an older or later
    /// build's load, or a measured census), never guessed.
    #[brw(magic = 3u32)] V3(#[brw(args(ctx))] Tbl2Body<CStageAdjoinV3>),
    /// A version with no cited layout yet: read and written as bytes, so the round trip holds.
    Unknown { version: u32, #[br(parse_with = binrw::helpers::until_eof)] bytes: Vec<u8> },
}
```

- binrw tries the variants in order, so `Unknown` comes last.
- For a header of magic plus version (`LMT\0` + u16), the type keeps `Magic<…>` first and the version enum inside it.
- **The trait.** There is no `Tbl2Class::VERSION` or any `const VERSION`. Each per-version record type implements `Tbl2Record`. Each registry line names the season 2 version, which gives `ClassInfo.season2_version`. `version_status()` returns `VersionStatus { Season2, Other(u32), Unknown(u32) }`, which the CLI reports. Conformance counts each status apart, and it lists the files read as `Unknown`, so a layout can be cited for them.
- **The generator.** `xtask tbl2` emits the season 2 record from the reconstruction. It writes another version's record only from a cited source. ddon-extractor's season-1 and season-3 registries key the same classes by version, which is a lead to check, not a fact. Without a cited source, a version stays `Unknown`.
- **What changes.** `Resource::read`'s template method stays the same. The dispatch lives in the type, so the 21 hand `expect("version")` checks go away rather than move.

### B. zlib-bitexact-rs as a git dependency

- **`Cargo.toml`:**
  - line 40 becomes `zlib-bitexact-rs = { git = "https://github.com/ddon-research/zlib-bitexact-rs", tag = "v0.131.1-level6" }`;
  - the comment at lines 38-39 points to the fork's README;
  - delete `exclude = ["vendor"]` (line 10) and its comment.
- **`deny.toml`:**
  - `[sources]` has `unknown-git = "deny"` at line 38, so add `allow-git = ["https://github.com/ddon-research/zlib-bitexact-rs"]` (or `allow-org = { github = ["ddon-research"] }`);
  - update the comment at line 19.
- **`typos.toml`** line 2: drop `"vendor"` from `extend-exclude`.
- **Then:** delete `vendor/`, refresh `Cargo.lock`, and check once that recompression is still bit-exact: the container's level-6 test and the archive rebuild in conformance.
- **Where it lives.** In the target layout the dependency belongs to `ddon-client`'s `container` module (today `ddon-container/Cargo.toml:19`), and CRATES-1 carries it over.

## Not verified

- **No binrw sketch here was compiled**, because the brief allows only the report. In particular:
  - the generic `Tbl2Body<R: Tbl2Record>` with an associated `Head` and `import` arguments;
  - the version enums combining variant `magic`, `import` and a generic payload;
  - `args_iter` with a tuple of a cloned group info and the mode;
  - `try_calc` of the rZone header from later fields. binrw_derive's source shows every field destructured first, but this was not compiled.
- **rStageAdjoinList:** that its 8 later files are version 3, and their layout. No `.sal` reader exists, and I counted no client files.
- **The DTI id:** it comes from `dti_table.rs`; whether it can be derived from the class name was not checked.
- **Speed:** binrw against the hand `Reader` was not measured.
- **FilePtr writing:** no third-party fix was confirmed (one web search).
- **docs_check's size** is approximate, from the `wc -l` listing: `docs_check.rs` 520, `diff.rs` 495, `pages.rs` 446, `tests.rs` 539.
- **The "8 with a head" and "3 interleaved" rTbl2 counts** come from a regex over `classes.rs`, not a parser.

## Summary (at most 300 words)

**The problem.** The explorer's schema is flat:
- 21 modules define their own `MAGIC`;
- 24 hand-write a `Writer`, and 24 hand-write a field table;
- `catalog.rs` repeats five or more 20-arm matches.

ddon-extractor avoids this with:
- a `Resource` base and a header value with four shapes;
- template-method read and write that check the header and trailing bytes once;
- generic array readers;
- a registry keyed by (extension, header);
- model kept apart from parsing and output.

**The target:**
- **One domain crate**, `ddon-client`, with `core`, `container` and `resource::<category>` modules.
- **A `Resource` trait** with provided `read` and `write` that do the routing and the EOF check once.
- **binrw types for every record**, with:
  - the magic as a zero-sized type;
  - each version as an enum variant, plus a raw `Unknown` fallback, so every client file reads and writes back whatever its version;
  - counts by `calc`, and the layout as an `import`;
  - offsets from a layout pass, through `args` and `calc`.
- **A `resources!` macro** that generates `AnyResource` and its lookups.
- **Our own `#[derive(FieldTable)]` and `#[resource(...)]`.**

**The fit.** On rTbl2, XFS, rZone and rMotionList, binrw covers every record shape. Three things remain code:
- the XFS value stream, which the file describes;
- writing offsets (binrw 0.15.2 has no `BinWrite` for `FilePtr`);
- the four PC-image crossings.

Each is one shared helper or an adapted module. The adapters are the client-folder crate and the CLI. `docs_check` and the generators move to xtask, and zlib becomes a git dependency.

**The migration:**
1. ZLIB-GIT-1.
2. CORE-1, which adapts every class behind the trait with no byte change.
3. DERIVE-1, with rMotionList as the canary.
4. Eight category packages on disjoint files, each followed by conformance.
5. The crate renames last.

Rewriting is cheaper than adapting for the flat classes. Adapting is cheaper for the XFS values, the crossings and the model.

## Sources

- [binrw 0.15.1 file_ptr.rs source on docs.rs](https://docs.rs/crate/binrw/0.15.1/source/src/file_ptr.rs)
- [binrw docs.rs](https://docs.rs/binrw/latest/binrw/)
