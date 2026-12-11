# Performance Profiling & Bottleneck Audit: `ddon-client-explorer` (`332c05f`)

- **Target:** `D:\ddon-client-explorer` at `332c05f` (release profile, `ddon-cli` + `ddon-gui`)
- **Dataset:** `D:\DDON_02030004\nativePC` — 336,551 files under `rom` (79.4 GB); 18,918 `.arc` files (16,923 resource archives + 1,995 `ARCS` id lists), 19,277 loose indexed files, 319,556 indexed records
- **Hardware / OS:** Windows 11, 32 hardware threads, NVIDIA GeForce RTX 5070 Ti (DX12)
- **Tools:** `Measure-Command` wall timings on release binaries, `ddon-client-explorer-gui.exe` built-in startup timer (`first frame` / `tree shown`), and `samply record --save-only --unstable-presymbolicate` (`1000 Hz`, Windows ETW + PDB/OS symbols)

All profile artifacts and logs are stored under `C:\ddon-dwarf-reconstructor-rust\specs\037-client-explorer\research\perf-audit-1\logs\`.

---

## Top 5 Ranked Optimization Opportunities

| Rank | Opportunity | Measured Bottleneck | Expected Speedup | Effort |
|---|---|---|---|---|
| **1** | **Share `TableCache` across CLI `lookup::client()` & `export`, and cache decoded records instead of raw ciphered bytes** | Uncached `index` takes **4.77 s** (`91.1%` main-thread `WalkDir`); `stage deps 100` spends **4.77 s** of **5.52 s** re-indexing; `npc export 1` spends **4.18 s** indexing before failing; warm `TableCache` still spends **0.77 s** (re-deciphering Blowfish + `binrw`-parsing 319,556 records + 38k sequential/sync `stat`s) | **10–40×** on CLI lookup commands (`~5.5 s` -> `~0.2–0.8 s`); **2–4×** on warm GUI/CLI cache load | **M** |
| **2** | **Parallelize `verify_archives` / `entries::census` across entries, eliminate double read/decipher/inflate + `unread_extensions` full-file reads, and optimize `ddon-deflate::longest_match`** | `verify rom\stage\edit --recompress` takes **13.36 s** at **6.8% CPU utilization** (27/32 cores idle on 5 archives; one thread runs `13.0 s` solo; `ddon_deflate` is **59.6%** of all worker samples); `verify movie` reads **1.94 GB** of `.wmv` into RAM just for `.len()` (**0.66 s**); `verify --entries` reads/deciphers/inflates every `.arc` twice | **4–10×** on `verify --recompress` (`13.36 s` -> `~1.5–3 s` on `edit`); **>10×** on unread-heavy folders; **~1.5–2×** on `verify --entries` | **M** |
| **3** | **Fix `ddon-gui` per-frame `status()` O(N) scan, parallelize `stamps`, deduplicate `Tree::of`, and fix stage 3D incremental re-combine/re-upload** | Warm GUI start takes **1,275 ms** vs **774 ms** CLI (`stamps` sequential on 38k files; `Tree::of` re-scans DTI/catalog twice); `status()` walks all **319,556** `by_path` entries and allocates a 16,923-elem `Vec` **every frame**; stage 3D re-clones `StagePlan`, re-transforms all vertices on CPU, and re-uploads all textures/buffers to GPU after every single asset build | **~2×** faster GUI warm tree (`1.28 s` -> `<0.6 s`); eliminates per-frame O(320k) UI stall and O(N²) GPU re-uploads during stage loading | **S–M** |
| **4** | **Speed up `sound --to flac` (avoid `Vec<i32>` copy, tune `flacenc`, parallelize/balance) and `texture --to png` (decode only requested mip/layer, avoid per-pixel `Vec` hash copy)** | `sound 100 sngw --to flac` takes **15.21 s** (**155.5 s** CPU; **16.0%** kernel page-table/fault overhead `MiFastLockLeafPageTable` + `6.8%` `memcpy`); `texture edit --to png` takes **1.64 s** vs **0.49 s** for DDS (3.4× slower; copies all mips before decoding mip 0, allocates extra SHA-256 buffer per image) | **2–4×** on `sound --to flac` (`15.21 s` -> `~4–6 s`); **1.5–2×** on `texture --to png` | **S–M** |
| **5** | **Batch `ddon-render` GPU buffers/samplers, generate mipmaps on GPU or SIMD/parallel, and avoid `serde_json::Value` deep-cloning in `scene::placed`** | `render st0100.gltf` takes **0.87 s** (**43.7%** DX12/wgpu setup, **40.6%** scene/CPU mip/upload, **8.2%** synchronous `ZwGdiDdDDIWaitForSynchronizationObjectFromCpu`); `stage export 100` writes **3.18 GB** / 4,269 files in **9.74 s** (`placed.rs` clones JSON `Value` trees per instance) | **2–3×** on `render` CPU/upload path & stage GPU uploads; **1.5–2×** on `stage export` scene assembly | **M–L** |

---

## 1. Client Indexing & Archive Scanning (`ddon-client-fs`, `ddon-client::index`)

### Measured Timings (`D:\DDON_02030004\nativePC`)

| Command | Wall Time | Key Output / Notes |
|---|---|---|
| `index --dir nativePC` (uncached) | **4.77 s** | 16,923 archives, 1,995 id lists, 19,277 loose, 319,556 records |
| `index --dir nativePC --cache idx.cache` (cold) | **5.48 s** | Writes `27,739,014` bytes (`27.7 MB`) cache file |
| `index --dir nativePC --cache idx.cache` (warm) | **0.77 s** | `18,918 cached`, `0 read` |
| `index --dir nativePC --cache idx.cache --rescan` | **5.15 s** | `18,918 cached`, `0 read` |
| `stage deps 100` (uses `lookup::client()`) | **5.52 s** | 32,691 resolved nodes (~4.77 s indexing + ~0.75 s tree resolve) |
| `npc export 1` (fails: missing look) | **4.18 s** | Spends ~4.1 s indexing before checking NPC lookup |
| `gui render <btn_emphasis.gui> --client ...` | **4.36 s** | Spends ~4.3 s indexing |

### `samply` Profile Findings

- **`index-uncached.json.gz`** (main thread `4,371` samples ≈ `4.37 s`; 32 workers `5,426` samples ≈ `0.17 s` wall):
  - **91.1%** of main thread (`3,982 / 4,371` samples) is spent inside single-threaded directory walking (`walkdir::WalkDir::new(root).sort_by_file_name()`): `kernelbase!FindFirstFileExW` (**57.8%** incl.) and `ntdll!NtOpenFile` (**46.5%** incl.).
  - `FsSource::names()` (`crates/ddon-client-fs/src/source.rs:109-120`) walks `rom` (`archive_paths`, `crates/ddon-client-fs/src/archives.rs:18-32`) across all **336,551** files sequentially and sorts every directory, then walks `nativePC` (excluding `rom`) via `self.loose()` (`source.rs:73-96`) sequentially, then sorts the combined list again (`source.rs:118`), and `ArchiveIndex::build` (`crates/ddon-client/src/index.rs:437-448`) splits and sorts `archives` a third time!
- **`index-warm.json.gz`** (main thread `476` samples; 32 workers `11,917` samples):
  - **95.9%** of worker time (`7,120` self samples `NtCreateFile` + `2,828` self samples `NtClose`, `67.9%` + `28.0%` incl.) is `stamps()` (`crates/ddon-client-fs/src/source.rs:141-146`) issuing `CreateFileW` + `NtClose` via `std::fs::metadata()` on all **38,195** cached paths (`18,918` archives + `19,277` loose files).
  - Even on a 100% cache hit, `ArchiveIndex::build_cached` (`crates/ddon-client/src/index/cache.rs:151-166`) stores **raw enciphered prefix bytes** (`Cached { stamp, table: Vec<u8> }` at `cache.rs:16-20`) and calls `ArchiveTable::read(&cached.table, cipher)` for every archive — re-running Blowfish ECB decryption and `binrw` parsing on all **319,556** records every run.
  - On the main thread (`476` samples), **45.0%** (`214` samples) builds the index and writes the cache (`24.4%` `RtlAllocateHeap`, `23.5%` `RtlFreeHeap`):
    - `ArchiveIndex::add` (`crates/ddon-client/src/index.rs:179-197`) inserts 319,556 entries into two `BTreeMap`s (`by_path: BTreeMap<(String, u32), Vec<Holder>>` allocating a lowercased `String` + `Vec` per entry, and `by_key: BTreeMap<ResPathId, Vec<Holder>>`), followed by `find_collisions` (`index.rs:199-212`) allocating & sorting another `Vec<String>` for every key.
    - `ddon-cli/src/index.rs:70-74` unconditionally re-serializes and re-writes the **27.7 MB** cache file even when `built.read == 0` and nothing changed.
- **Uncached CLI callers:** `lookup::client()` (`crates/ddon-cli/src/model/lookup.rs:59-79`) and `export::archive_index()` (`crates/ddon-cli/src/export.rs:223-228`) never read or write `TableCache`, incurring the full **4.77 s** cold index on every `stage`, `npc`, `enemy`, `gui`, `model`, `names`, `catalog`, `event`, and `export --enrich` invocation.

### Optimization Opportunities (Area 1)
1. **Use `TableCache` in `lookup::client()` and `export --enrich`** (e.g., default cache under `%LOCALAPPDATA%\ddon-client-explorer\index\`, same path `ddon-gui` uses, with optional `--no-cache`/`--rescan`). Speedup: **~6×** (`5.52 s` -> `~0.9 s`, or `~0.2 s` with decoded cache). Effort: **S**.
2. **Cache decoded/parsed `ArchiveTable` records (or compact flat table + pre-lowercased path/key table) in `TableCache`, and skip rewriting cache when unchanged**: eliminates 18,918 Blowfish + `binrw` parses and 27.7 MB write on warm hit. Speedup: **2–4×** on warm load (`0.77 s` -> `<0.25 s`). Effort: **M**.
3. **Parallel directory traversal for `archive_paths` / `FsSource::names()` (e.g., `rayon` over subdirectories under `rom`, or `jwalk`-style parallel walk without per-directory `sort_by_file_name`, sorting once at the end)**, plus `ArchiveIndex` using a flat `Vec<Holder>` / sorted slice or compact arena instead of 2 `BTreeMap`s + 640k heap `Vec`s. Speedup: **3–5×** on cold index & `--rescan` (`4.77 s` -> `~1–1.5 s`). Effort: **M**.

---

## 2. `verify` & Schema Read/Write Hot Loops (`ddon-schema`, `ddon-client`, `ddon-deflate`)

### Measured Timings (`ddon-client-explorer verify`)

| Folder | Files / Archives / Size | `plain` | `--entries` | `--recompress` |
|---|---|---|---|---|
| `rom\npc` | 4,109 files (580 ARCC), 71.6 MB | **0.41 s** | **0.38 s** | **0.45 s** |
| `rom\quest` | 8,515 files (1,380 ARCC), 53.1 MB | **0.57 s** | **0.47 s** | — |
| `rom\ui` | 11,851 files (4,733 ARCC, 4 ARCS), 1,465.6 MB | **1.39 s** | **1.70 s** | **2.52 s** |
| `rom\stage\st0100` | 9,525 files (535 ARCC), 1,362.3 MB | **1.63 s** | **2.09 s** | **5.34 s** |
| `rom\stage\edit` | 1,404 files (5 ARCC, 1,399 loose), 1,007.0 MB | **2.48 s** | **3.81 s** | **13.36 s** |
| `nativePC\sound` | 19,950 files (all loose), 1,967.1 MB | **1.62 s** | — | — |
| `nativePC\movie` | 13 files (11 unread `.wmv`), 1,850.4 MB | **0.66 s** | — | — |

### Root Causes & `samply` Profile Findings (`verify-edit-recomp.json.gz`)

1. **Coarse archive-level parallelism (`28.9 s` CPU in `13.36 s` wall = 6.8% utilization on 32 cores):**
   - `verify_archives` (`crates/ddon-client-fs/src/archives.rs:202-207`) calls `archives.par_iter()`. On `rom\stage\edit`, there are only **5** `.arc` files; one thread ran **13.0 s** CPU (`13,173` samples), four threads ran `2.1–6.1 s`, and **27 threads sat idle** (`4,854` wait samples in `ZwWaitForAlertByThreadId`).
   - `entries::census` (`crates/ddon-client-fs/src/verify/entries.rs:74-83`) likewise parallelizes only by archive (`archives.par_iter()`).
2. **`ddon_deflate` hot loop (`59.6%` self time across all worker samples):**
   - In `verify-edit-recomp.json.gz`, `fun_5cdf3b0` (`longest_match` / `match_length` in `crates/ddon-deflate/src/matcher.rs:235-294`) accounts for **21,034 / 35,298** total worker samples (>85% of active CPU).
   - `Deflater::new` (`matcher.rs:63-80`) allocates `window: vec![0; 65536]`, `prev: vec![0; 32768]`, and `head: vec![0; 32768]` (**192 KB zeroed heap allocations per entry**) on every `deflate_raw_level6` call (`entry.recompresses_to_stored`).
   - `match_length` (`matcher.rs:282-294`) scans byte-by-byte with bounds-checked `window[s] != window[t]` inside a loop instead of comparing `u64` / `u32` chunks (`XOR` + `trailing_zeros() / 8`) while remaining bit-identical to zlib 1.3.1.
3. **Redundant I/O, deciphering, and inflation in `verify::report`:**
   - **Full-file reads for unread file sizes:** `unread_extensions` (`crates/ddon-client-fs/src/verify.rs:335-353`) calls `(files.read)(path)` (`std::fs::read`) on every non-archive, non-schema file solely to compute `bytes.len()`. On `nativePC\movie`, this read **1.94 GB** of `.wmv` files in **0.66 s**.
   - **Double pass on `--entries`:** `verify::report` (`verify.rs:318-325`) calls `verify_archives(...)` and then `entries::census(...)` separately. When `--entries` is enabled, every `.arc` file is read from disk **twice** (`archives.rs:205` and `entries.rs:78`), deciphered **twice**, and every entry is inflated **twice** (`container/verify.rs:106` and `entries.rs:127`).
   - **Full-archive re-encipher & allocation in `container::check`:** `Archive::read` (`crates/ddon-client/src/container/archive.rs:156-180`) deciphers every entry into `Vec<u8>`, then `archive.write(cipher)` (`archive.rs:225-240`) re-enciphers every entry and allocates a full-archive `Vec<u8>` just to compare `written == bytes`.

### Optimization Opportunities (Area 2)
1. **Parallelize within archives (`par_iter` over entries for inflate / recompress / entry class check) or flatten `(archive, entry)` jobs** (`archives.rs:202`, `entries.rs:74`): eliminates the 27-idle-core tail on large archives. Speedup: **4–8×** on `verify --recompress` / `entries` for stage folders (`13.36 s` -> `~2 s`). Effort: **M**.
2. **Use `std::fs::metadata(path).map(|m| m.len())` in `unread_extensions` (`verify.rs:348`)** (adding a `size` / `metadata` fn to `Files` or falling back when virtual): avoids reading multi-GB `.wmv`/unread files. Speedup: **>10×** on unread-heavy trees. Effort: **S**.
3. **Merge `verify_archives` + `entries::census` single pass** when `Entries::ReadByClass` is active (check class round-trip on the already-inflated `content.data` inside the archive pass): cuts archive reads, Blowfish deciphers, and zlib inflates in half. Speedup: **~1.5–2×** on `verify --entries`. Effort: **S–M**.
4. **Optimize `ddon-deflate::matcher::Deflater`** (reuse `window`/`prev`/`head` workspace across entries; `u64` chunk comparison in `match_length` with safe slice chunks): preserves exact zlib 1.3.1 output. Speedup: **~1.5–2×** on `deflate_raw_level6`. Effort: **S**.

---

## 3. Texture Decoding & Asset Export (`ddon-export`)

### Measured Timings

| Command | Input / Output | Wall Time | CPU / Notes |
|---|---|---|---|
| `texture rom\stage\edit --to dds` | 819 `.tex` -> `.dds` | **0.49 s** | Direct copy of subresources + DDS header |
| `texture rom\stage\edit --to png` | 819 `.tex` -> `.png` + `.png.json` | **1.64 s** | `27.0 s` CPU across 32 threads (`3.4×` slower than DDS) |
| `sound <100 sngw> --to wav` | 100 `.sngw` -> `.wav` | **4.34 s** | Vorbis decode + WAV write |
| `sound <100 sngw> --to flac` | 100 `.sngw` -> `.flac` | **15.21 s** | `155.5 s` CPU across 32 threads (`3.5×` slower than WAV) |
| `export rom\quest --to json` | 7,135 loose files -> JSON | **1.82 s** | (`check`: **0.70 s**; `import`: **1.80 s**) |
| `export rom\quest --to yaml` | 7,135 loose files -> YAML | **1.59 s** | `serde-saphyr` faster than JSON pretty? |
| `export rom\quest --to json --enrich ...` | 7,135 files (`19,624` enriched) | **1.62 s** | `OnceLock` skips `ArchiveIndex` when no `cResPath` is hit |
| `stage export 100 --out ...` | 4,269 files, **3.18 GB** (`st0100.gltf` **37.7 MB**) | **9.74 s** | ~4.77 s uncached `ArchiveIndex::build` + ~4.97 s export |

### Root Causes & `samply` Profile Findings

1. **`sound --to flac` (`sound-flac.json.gz`, `223,189` samples, `155.5 s` CPU):**
   - **22.9%** (`51,079` samples) in `ZwWaitForAlertByThreadId`: Rayon schedules 1 file per task; large BGM `.sngw` files dominate the tail.
   - **16.0%** in kernel virtual-memory page faults/locks (`MiFastLockLeafPageTable` **8.3%** + `MiLockStandbyLookasidePage` **7.7%**) + **6.8%** `memcpy_avx512`:
     - `decode_stream` (`crates/ddon-export/src/sound.rs:341-352`) repeatedly grows `samples: Vec<i16>` with `samples.extend_from_slice(&packet_samples)` without pre-allocating capacity.
     - `ddon-cli/src/sound.rs:143-150` allocates a second `Vec<i32>` (`2×` memory of `Vec<i16>`) to widen every `i16` sample before passing to `flacenc::source::MemSource::from_samples` (which holds/copies into its own buffers).
   - `flac()` (`ddon-cli/src/sound.rs:140, 151`) uses `flacenc::config::Encoder::default()` and `encode_with_fixed_block_size` single-threaded per track.
2. **`texture --to png` (`tex-edit-png.json.gz`, `41,754` samples, `27.0 s` CPU):**
   - `Pixels::of` (`crates/ddon-export/src/texture/format.rs:426-439`) iterates and flattens **all** mip levels and array layers into `data: Vec<u8>` (using `Vec::new()` with incremental growth), even when `to_png` only decodes `mip 0` (`images_as(0, ...)`).
   - `images_as` (`format.rs:476-478`) runs a scalar per-pixel `view()` transform (with `f32::round().clamp()` per channel for `YCoCg` and `sqrt()` for `NormalXy`), then `encode_png` runs `image::write_to(..., ImageFormat::Png)` (default `png` compression level).
   - `ddon-cli/src/texture.rs:235-238` then computes `PixelHash::of(&image)` (`crates/ddon-export/src/texture.rs:91-97`), which allocates another `8 + width*height*4` `Vec<u8>` copy of the RGBA image just to run `Sha256::digest` (instead of streaming `Sha256::update`!) and writes a separate `.png.json` file per image.
3. **`stage export` / `scene::placed` (`crates/ddon-export/src/scene/placed.rs:58-156`):**
   - For every placed object instance, `Scene::place_instances` / `Scene::copy` clones `serde_json::Value` AST nodes and runs `json!()` allocations per node/skin/index remap, producing a **37.7 MB** `st0100.gltf` in memory before writing.

### Optimization Opportunities (Area 3)
1. **Stream `Sha256::new().chain_update(...)` in `PixelHash::of` (`texture.rs:91-97`), decode only the requested mip slice in `Pixels::images_as` without copying lower mips, and use fast PNG compression (`CompressionType::Fast`) for export**: Effort **S**, expected **1.5–2×** speedup on `texture --to png` and faster model/stage texture exports.
2. **Avoid `Vec<i32>` full-track allocation & pre-reserve `decode_stream` in `sound` (`sound.rs:143, 341`), and tune `flacenc` config / enable `flacenc` par / faster preset**: Effort **S–M**, expected **2–4×** speedup on `sound --to flac`.
3. **Replace `serde_json::Value` DOM manipulation in `ddon-export/src/scene` with typed `gltf::json::Root` structs**: avoids millions of `serde_json::Map` heap allocations on large stages. Effort: **M–L**, expected **1.5–2×** on `stage export` assembly.

---

## 4. GPU Upload / Render & GUI Startup / Responsiveness (`ddon-render`, `ddon-gui`)

### Measured Timings

| Workload | Measured Time | Breakdown / Notes |
|---|---|---|
| `render st0100.gltf --size 1024` | **0.87 s** | 23 primitives, 26,181 tris, 8 materials, 7 images (`RTX 5070 Ti (Dx12)`) |
| `render om500040.gltf --size 1024` | **0.44 s** | 3 primitives, 3,326 tris, 3 materials, 3 images |
| `ddon-client-explorer-gui.exe` (warm cache) | **`first frame: 2 ms`**, **`tree shown: 1,275 ms`** | 336,835 records; `501 ms` slower than CLI warm `index` (`774 ms`) |

### `samply` Profile (`render-st100.json.gz`, `631` main-thread samples) & Code Findings

1. **`ddon-render` (`render-st100.json.gz`):**
   - **43.7% inclusive** (`276 / 631` samples) in `Renderer::new` (`crates/ddon-render/src/gpu.rs:131-206`): enumerates DX12/Vulkan adapters, opens device, and compiles `shader.wgsl` via `naga`.
   - **40.6% inclusive** (`256 / 631` samples) in `Scene::read` + PNG decode + `upload` + `draw`.
   - **8.2% self** (`52` samples) in `win32u!ZwGdiDdDDIWaitForSynchronizationObjectFromCpu`: synchronous `device.poll(PollType::wait_indefinitely())` during `read_back` (`frame.rs:355-358`).
   - **CPU mipmap generation & per-draw buffer churn (`crates/ddon-render/src/gpu/upload.rs:9-89, 174-225`, `frame.rs:122-156`):**
     - `upload::mips` + `half` (`upload.rs:9-45`) computes all mip levels **on the CPU** using nested loops (`for y`, `for x`, `for channel`) calling `image.pixel(...)` (bounds-checked `get` per corner) and allocating a `Vec<u8>` per mip level.
     - `upload_with` (`frame.rs:122-156`) creates **3 separate GPU buffers** per primitive (`vertices`, `triangles`, AND `edges` — building the 6-index-per-triangle wireframe buffer upfront even if `Fill::Edges` is never enabled!), allocating an extra padded `Vec<u8>` copy for every buffer (`upload.rs:215`), plus creating a fresh `wgpu::Sampler` and uniform `Buffer` per material (`upload.rs:135-136`).
     - In `ddon-render/src/scene/build.rs:175-200`, `Scene::read` transforms all vertices/normals on CPU (`vertices` cloned/transformed again in `stage_scene::combine`).

2. **`ddon-gui` Startup, Frame Loop, and Stage 3D Responsiveness:**
   - **Startup gap (`1,275 ms` GUI vs `774 ms` CLI):**
     1. `ddon-gui/src/client.rs:244-247` stamps all **38,195** cached files **sequentially** on one thread (`names.iter().filter_map(...)`) instead of using `ddon_client_fs::stamps()` (`par_iter`).
     2. `ddon-gui/src/tree.rs:60-102` (`Tree::of`) calls `index.tree_entries()` (iterating 319,556 records and calling `dti::extension_of` + `catalog::by_extension`), then loops a **second time** over all 317,558 `kept` records calling `dti::extension_of` + `catalog::by_extension` again, cloning `path` and `extension` `String`s, sorting 336,835 `Entry` structs, and inserting 317k items into `BTreeMap<(usize, usize), usize>`.
   - **Per-frame O(320k) UI stall (`crates/ddon-gui/src/ui.rs:219-223`):**
     - `status()` executes **every frame** and calls `records.index.records()` (`ddon-client/src/index.rs:246-248`, which sums `Vec::len` across all ~300k `by_path` BTreeMap entries) AND `records.index.archives().len()` (`ddon-client/src/index.rs:226-231`, which allocates a `Vec<&str>` of 16,923 archive names only to read `.len()`).
   - **Stage 3D loading stutter & O(N²) GPU re-uploads (`crates/ddon-gui/src/state/game.rs:335-366`, `stage_scene.rs:302-381`, `view3d.rs:132-142`):**
     - `build_layers()` processes each layer's files sequentially (`for (at, file) in files`) on one worker per layer, sending `Message::StageBuilt` after **every single file** and setting `stage.stale = true`.
     - On every frame where `stage.stale` is true, `combine_stage()` clones the entire `StagePlan` (`stage.plan.clone()`), runs `stage_scene::combine()` (cloning and CPU-transforming vertices/normals for **every** already-built placed object across the whole stage, plus hashing every texture's full pixel `Vec<u8>` in `Images::add`), and returns a new `Arc<Mesh>` whose allocation pointer (`mesh_key`) changed.
     - `view3d::Viewport::prepare` (`view3d.rs:132-142`) sees `self.uploaded.at != key`, **drops the entire stage from VRAM**, and **re-uploads every texture (with CPU `mips()`), every vertex buffer, and every index buffer** repeatedly as files finish building!

### Optimization Opportunities (Area 4)
1. **Cache `record_count` and `archive_count()` (`usize`) on `ArchiveIndex`, parallelize `client::build` via `ddon_client_fs::stamps()`, and eliminate duplicate `Tree::of` DTI/catalog lookups**: fixes the per-frame O(320k) `status()` work and cuts GUI warm tree startup (`1,275 ms` -> `<600 ms`). Effort: **S**.
2. **Debounce/batch `StageBuilt` combines (or upload per-`StageFile` GPU resources once and draw instances via per-instance transform/push/uniforms instead of rebuilding and re-uploading one monolithic `Mesh` per file)**: eliminates O(N²) CPU vertex transforms and repeated full-stage GPU texture/buffer re-uploads when viewing stages in 3D. Effort: **M**.
3. **In `ddon-render`, build wireframe `edges` buffers lazily only when `Fill::Edges` is requested, merge vertex/index buffers into one buffer per `Uploaded`, deduplicate `Sampler` objects (max ~12 states), and vectorize/blit `upload::half` mip generation** (or generate mips via compute/render pass). Effort: **M**.
