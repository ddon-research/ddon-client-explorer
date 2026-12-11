Slots: none.

# Brief: plan-SCENERY-IMAGE-1: rGrass, rOccluder, rGrassWind and rSwingModel: raw stream images read byte for byte (4 classes, 860 files), in two packages (037 B103, B21)

Role: implementer, plan-SCENERY-IMAGE-1 (section 1) or plan-SCENERY-IMAGE-2 (section 2). Time box: 3 hours each. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user, 2026-12-02, wants every season 2 client file read (B21: 93 classes unread) and the stage 200 export (B81). Stage 200 holds three grass files (`stage/st0200/st0200/scr/lb/lb000/model/grass/lb000_0{0,1,2}.grs`) and eight occluders (`stage/st0200/st0200/scr/lb/lb000/etc/lb000_occ00_{0..7}.occ`), so section 1 takes those two classes. These loads read raw structures with `MtStream::read` (no `MtDataReader`): headers and arrays copied whole, offsets moved in place; the PS4 layout differs wherever a pointer or `uintptr` member sits in a record. On explorer main 1b85930 none of the four has a reader (measured: `research/reader-briefs-refresh/b/b_unread.out.txt`).

## Where you work

A new explorer worktree from main (1b85930 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/scenery-image-1 -b scenery-image-1 main` (section 2: from the same worktree's root after section 1 merges, `git switch -c scenery-image-2 main`). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/scenery-image-1` in every cargo and xtask call (never a target/ on D). Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/scenery-image-1/`. Work only in your worktree, with absolute paths; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; a layout cites its source by header or function (`rGrass::load`, `rGrass::HEADER`); comments state what the code is now; tests in `tests/`, rstest tables, through public entries; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`; no committed game file. Gate: `cargo xtask check` (with `DDON_CLIENT_DIR` unset until CHECK-CLIENT-RELEASE-1, B119, lands), then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

How a class is added (main 1b85930): a `#[resource(class = "...", ext = "...", magic = ..., ps4 = Ps4Route::..., season2 = V..)]` version enum over binrw records with `#[derive(FieldTable)]` (as `stage_adjoin.rs` writes it; the helpers in `ddon_client::core`: `Magic`, `Version16`, `Word`, `Zeros`, `Ps4Zeros`, `RelOffset`, `RelBounds`, `Rest`, `Align`, `Place`, `Placed`), one line in `crates/ddon-client/src/catalog.rs`'s `resources!` table, a module line in `lib.rs`, its `Ps4Route` (`ViaPc(&Crossing)` through a new `pc32/` module where DWARF shows a pointer, `Refused { what, why }` only where no rule is measured), its lines in the `stage` conformance family (`crates/ddon-cli/tests/conformance/stage.rs`). Shapes to copy: `montage.rs` with `pc32/montage.rs` (a PC image with in-place offsets crossed to the PS4: its `Format`, `CROSSING`, `to_ps4`/`to_pc`), `collision.rs` with `collision/records.rs` (whole arrays read and their counts computed on write).

Facts: the loads and saves in `D:/ddon-data-s2/recompilation/src/XFramework/` (read only), the class pages (`stage-and-map/rGrass.md`, `stage-and-map/rOccluder.md`, `effect/rGrassWind.md`, `model-and-mesh/rSwingModel.md` under `D:/ddon-data-s2/docs/reference/resource-classes/`), and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/` (`rGrass/rGrass.h`, `rOccluder/rOccluder.h`, `shared/rGrassWind.h`, `shared/rSwingModel.h`). A part with no source stays bytes and is named; a width is never guessed. A version is data, plus `Unknown`.

Registry lines are append-only one-liners other reader packages also add; the coordinator resolves them at merge. **The unread ratchet:** once VERIFY-UNREAD-1 (B93, running) has merged its constant in `crates/ddon-cli/tests/conformance/main.rs`, rebase and lower it by your class count; if not, give the count in the handoff.

## The classes (measured: `research/reader-briefs-refresh/b/b_headers.out.txt`; one magic and version per class)

| Class | Ext | Files | Bytes | Magic | Version (u16 at +4) | load (save) |
|---|---|---:|---:|---|---:|---|
| rGrass | grs | 429 | 57,568,654 | `GRS\0` | 4048 (0xFD0) | `rGrass.cpp:58` (112); load 0x11c7fe0 |
| rOccluder | occ | 46 | 6,857 | `OCC\0` | 3411 | `rOccluder.cpp:53` (save 41) |
| rGrassWind | grw | 179 | 39,917 | `GRW\0` | 3396 | `rGrassWind.cpp:48` (71) |
| rSwingModel | swm | 206 | 2,946,072 | `SWM\0` | 3805 | `rSwingModel.cpp:56` (save 52) |

**rGrass's header** (`rGrass::HEADER` in `merge974/rGrass/rGrass.h`): `u32 magic`, `u16 version`, `u16 dummy`. The `dummy` half-word is 0xCDCD in all 429 files (the u32 at +4 reads 0xCDCD0FD0 in every one): keep it as the file holds it, a named field, never a constant the writer invents.

# Section 1: plan-SCENERY-IMAGE-1: rGrass and rOccluder (2 classes, 475 files)

## Do

1. **Measure first** (a conformance print): grs 429, occ 46, 0 read today; for each class, the PC layout from the load's reads and the header structs, and on every file that the sections tile the file (no byte unread, no overlap), as GUI-READ-1's measure does.
2. **The readers** (`ddon_client::grass` for rGrass with its `cCluster`, `cSetting` and `cChainGrass` records where the header defines them; `ddon_client::occluder`): records typed where the header defines them, raw blocks kept and named, offsets as `RelOffset`.
3. **PS4:** a `pc32/grass.rs` (and `pc32/occluder.rs` if DWARF shows a pointer there) crossing; `Refused` with its reason only where no rule is measured, named in the handoff.
4. **Tests** (`crates/ddon-client/tests/{grass,occluder}.rs`): rstest tables: zero records, one, many; an offset out of the image refused by name; an unknown version; the header's `dummy` at 0 and at 0xCDCD written back as read.

## Done

- `.grs` 429 of 429, `.occ` 46 of 46 byte for byte (PC); the PS4 route each class takes, with its count; stage 200's three `.grs` and eight `.occ` named in the `stage` family.
- The ratchet lowered by 2; `cargo xtask check` green; conformance before and after (every earlier count identical or higher); the handoff with the tip.

# Section 2: plan-SCENERY-IMAGE-2: rGrassWind and rSwingModel (2 classes, 385 files)

## Do

1. **Measure first:** grw 179, swm 206; the tiling check per file.
2. **The readers** (`ddon_client::grass_wind`, `ddon_client::swing_model`) and their PS4 routes, as section 1.
3. Tests as section 1.

## Done

- `.grw` 179 of 179, `.swm` 206 of 206 byte for byte, the PS4 route with its count; the ratchet lowered by 2; `cargo xtask check` green; conformance before and after; the handoff.

## Files (both sections)

New `crates/ddon-client/src/{grass,occluder,grass_wind,swing_model}.rs`, their `pc32/` crossings and `pc32.rs` module lines, new tests under `crates/ddon-client/tests/`, registry lines in `lib.rs` and `catalog.rs`, the `stage` family's lines in `crates/ddon-cli/tests/conformance/stage.rs`, the ratchet constant in `conformance/main.rs`.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No edit to `pc32/montage.rs` or the other existing crossings (copy their shape, share a helper only by moving it down).
- No guessed width, no name heuristic, no Python.
- No claim that every client file round-trips: say how many classes with files are still unread beside the count.

Hand back the tip; the coordinator reviews and merges.
