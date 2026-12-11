# Spec 037 Whole-Spec C1 Review (`D:\ddon-client-explorer`, `bb2accf..7aaaab2`)

**Verdict:** 8 verified findings (4 major, 4 minor); 0 blockers. Repo `D:\ddon-client-explorer` left clean and unmodified.

## Findings

### 1. [major] `sound::encode_wav` panics on `sample_rate == 0`; `sound::encode_flac` emits unreadable stream on `sample_rate == 0` and silently drops trailing odd samples
- **Files:**
  - `crates/ddon-export/src/sound.rs:393-419` (`encode_wav`)
  - `crates/ddon-export/src/sound.rs:443-508` (`PcmSource::read_samples`, `encode_flac`)
- **Evidence:** Reproduced via standalone harness against `ddon-export`:
  - `encode_wav(&Pcm { encoding: "PCM16", channels: 1, sample_rate: 0, samples: vec![100, -100] })` panics at `hound-3.5.1/src/write.rs:332:34` (`attempt to divide by zero`).
  - `encode_flac` with `sample_rate: 0` returns `Ok(bytes)` that `claxon::FlacReader` rejects (`Err("Ill-formed FLAC stream: invalid sample rate")`).
  - `encode_flac` with `channels: 2, samples: vec![100, -100, 50]` silently drops the 3rd sample (`frames = available / self.channels`) and returns `Ok` with 2 decoded samples, while `encode_wav` returns `Err(Wav("The number of samples written is not a multiple of the number of channels."))`.
- **Minimal fix:** Reject `pcm.sample_rate == 0` and `!pcm.samples.len().is_multiple_of(usize::from(pcm.channels))` at entry to both `encode_wav` and `encode_flac` with typed `EncodeError` variants.

### 2. [major] `texture::Pixels::decode_mip` truncates 2D slices of volume textures (`depth > 1`) at `mip > 0`
- **Files:**
  - `crates/ddon-export/src/texture/format.rs:473-483` (`unpadded_2d_slice`)
  - `crates/ddon-export/src/texture/format.rs:582-596` (`Pixels::decode_mip`)
- **Evidence:** Reproduced on a `4×4×4` `R8G8B8A8_UNORM` volume `Image` with 3 mips:
  - `Pixels::of(&img, Layout::Pc).unwrap().images(1)` succeeds (`Ok((1, (2, 2)))`).
  - `Pixels::decode_mip(&img, Layout::Pc, 1, Coverage::Colour)` fails with `Err(Codec("expected surface to have at least 16 bytes but found 8"))`. Line 582 passes base `spec.depth` (`4`) rather than `image_dds::mip_dimension(spec.depth, mip)` (`2`), causing `unpadded_2d_slice` (`level.rows / depth.max(1)`) to compute `4 / 4 = 1` row instead of `2`.
- **Minimal fix:**
```diff
-        let depth = usize::try_from(spec.depth).unwrap_or(1);
+        let depth = usize::try_from(image_dds::mip_dimension(spec.depth, mip)).unwrap_or(1);
```

### 3. [major] `replace_archive_on_disk` overwrites an existing `.bak` backup and writes `.arc` non-atomically in place
- **Files:**
  - `crates/ddon-gui/src/platform.rs:183-209` (`replace_archive_on_disk`)
- **Evidence:** Verified by reading `platform.rs:195-202` (and `crates/ddon-gui/tests/window/edit.rs:374-380`, which substitutes inline test closures instead of exercising `platform.rs`):
  - Line 196 runs `std::fs::write(&backup, orig)` unconditionally whenever `plan.create_backup` is `true` (default `true`). On a second `Replace in Archive...` on the same archive, `<target>.bak` is overwritten with the already-modded archive, destroying the original backup.
  - Line 200 runs `std::fs::write(&target, patched)` directly over `&target` rather than writing a sibling temp file and renaming, risking truncated/corrupted archives on write failure.
- **Minimal fix:** Write `backup` only if `!backup.exists()` (using `OpenOptions::new().write(true).create_new(true)`), and write `patched` to a sibling temp file in `target.parent()` followed by `std::fs::rename`.

### 4. [major] `platform::write_relative` allows path-traversal / absolute-path writes outside the destination folder
- **Files:**
  - `crates/ddon-gui/src/platform.rs:233-239` (`write_relative`)
  - `crates/ddon-export/src/modding/archive.rs:441-475` (`export_mod_document_entry`)
- **Evidence:**
  - Reproduced: `export_mod_document_entry("obj/pack.arc", "../../outside/evil.ajp", "rAdjustParam", ...)` emits `"obj/pack/../../outside/evil.ajp.json"`.
  - In `platform.rs:234`, `write_relative` computes `root.join(relative)` with no validation (unlike `ddon-cli/src/modding.rs:154`, which calls `ddon_client_fs::relative_path`). Any `..`, leading `/` or `\`, or drive prefix escapes `root` in `Save Mod...`, `Build Modded Archives...`, and folder/sidecar exports.
- **Minimal fix:** Validate `relative` with `ddon_client_fs::relative_path(relative)` inside `platform::write_relative`, and reject `..` / rooted components in `export_mod_document_entry`.

### 5. [minor] `ReplaceCompleted` leaves an active draft open on the overwritten archive and skips rescan when `client.cache` is `None`
- **Files:**
  - `crates/ddon-gui/src/edit.rs:205-225` (`take_edit`)
  - `crates/ddon-gui/src/state.rs:375-383` (`State::rescan`)
- **Evidence:** Reproduced on `State`: opening a draft on `param/adjust.ajp` (`obj/pack.arc`) and delivering `ReplaceCompleted` clears `edits.stack` (`len == 0`) while `edits.draft.is_some()` stays `true`. Additionally, `self.rescan()` returns early when `client.cache.is_none()` (e.g. `LOCALAPPDATA`/`XDG_CACHE_HOME` unset), and `self.selected` is never refreshed to drop stale archive offsets.
- **Minimal fix:** In `ReplaceCompleted`, clear `self.edits.draft` when `draft.key.archive == archive` and refresh `self.selected` when `selected.archive == archive`.

### 6. [minor] `State::prepare_save_mod` fails if a loose-file edit is staged alongside archive edits
- **Files:**
  - `crates/ddon-gui/src/edit.rs:575-589` (`State::prepare_save_mod`)
- **Evidence:** Reproduced on `State` with 1 archive edit (`obj/pack.arc`) and 1 loose edit (`LOOSE`): `state.prepare_save_mod()` returns `Err(["param/loose_adj.ajp: loose files cannot be saved in a mod manifest"])` because it passes loose edits into `build_mod_folder_bundle(..., Some(LOOSE))`.
- **Minimal fix:** Exclude `edit.key.archive == LOOSE` in `prepare_save_mod` before calling `build_mod_folder_bundle` (matching `dirty_archives()`).

### 7. [minor] `apply_imported_file` and `handlers/table_ui.rs` drop `findings` and `round_trip_exceeded` details in error notices
- **Files:**
  - `crates/ddon-gui/src/edit.rs:248-253`
  - `crates/ddon-gui/src/handlers/table_ui.rs:277-281`
- **Evidence:** Verified by reading: both read only `validation.errors.first()` and fall back to `"validation failed"` whenever `validation.errors` is empty (e.g. load findings or round-trip mismatch).
- **Minimal fix:** Format the first message from `errors`, then `findings`, then `round_trip_exceeded`.

### 8. [minor] Guard bypasses in `.ast-grep/rules/no-test-module-in-src.yml` and `xtask::architecture`
- **Files:**
  - `.ast-grep/rules/no-test-module-in-src.yml:10,12`
  - `xtask/src/architecture.rs:366-421` (`pure_source`, `file_system_source`), `499-561` (`path_api`)
- **Evidence:** Reproduced:
  - `#[cfg(any(feature = "x", test))] mod tests {}` and `#[cfg(all(unix, test))] mod tests {}` both pass `ast-grep scan --rule .ast-grep/rules/no-test-module-in-src.yml --stdin` with 0 findings because the regex requires `test` immediately after `all(` or `any(`.
  - `xtask::architecture::pure_source("src/lib.rs", "use std::*; fn f() { let _ = fs::read(\"a\"); }")` and `"use std as s; fn f() { let _ = s::fs::read(\"a\"); }"` both return `Ok([])`.
  - `xtask::architecture::path_api("src/lib.rs", "pub type Bad = std::path::PathBuf;")` returns `Ok([])` because `PublicApi` does not visit `ItemType` / `ItemStatic` / `ItemConst`.
- **Minimal fix:** Update `no-test-module-in-src.yml` to match `\btest\b` inside `cfg(...)`; flag `std::*` / `use std as ...` in `naming` and add `visit_item_type` / `visit_item_static` / `visit_item_const` to `PublicApi` in `xtask/src/architecture.rs`.

## Ruled Out
- **`ddon-render` pure plan split, batching, lazy `edges`, `reopen()`, `draw_shot`:** `cargo test -q --locked -p ddon-render --test plan --test draw --test window_pass` passed all 38 tests (20 `plan`, 14 `draw`, 4 `window_pass` on live GPU adapter).
- **Empty and `< 16`-sample FLAC encoding (`ddon-export::sound::encode_flac`):** Reproduced with `Pcm { samples: vec![] }` and `Pcm { channels: 2, samples: vec![100, -100] }`; both decode cleanly via `claxon::FlacReader` (`0` and `2` samples).
- **Headless `rfd` blocking & unbounded worker/channel leaks (`ddon-gui`):** Ruled out by reading `crates/ddon-gui/src/ui.rs:88-114`, `crates/ddon-gui/src/main.rs:29-30,145-147`, `crates/ddon-gui/src/ux/jobs.rs:137-216`, and `crates/ddon-gui/src/stage_scene.rs:310-334` (`rfd` sits behind `Request` in `platform.rs` only; `JobQueue` is bounded and joined on `Drop`; `build_batch` uses bounded `std::thread::scope` <= 8).
- **Baseline `xtask` & `ast-grep` rule suites:** `cargo test -q --locked -p xtask` passed 401 tests (108 + 293) and `ast-grep test --skip-snapshot-tests --include-off` passed 15/15 rule test suites.
