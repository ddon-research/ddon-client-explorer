Slots: none.

# Brief: plan-FX-SOUND-1: the effect and sound classes still unread (9 classes, 731 files) (037 B21)

Role: implementer, plan-FX-SOUND-1. Time box: 6 hours. At 5.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: Effect and sound formats beside the families already read; most are raw images with in-place offsets (`fixup` in their loads).

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/fx-sound-1 -b fx-sound-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/fx-sound-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/fx-sound-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** rSoundReverb (`revr` 354, REVR 1, `XFramework/rSoundReverb.cpp` 51), rVibration (`vib` 165, 0x20110824, `rVibration.cpp` 31), rEffect2D (`e2d` 92, 0x20120306, `rEffect2D.cpp` 39), rEffectStrip (`efs` 72, 0x20080912, `rEffectStrip.cpp` 32), rSoundSubMixer (`smxr` 28, SMXR 1, `DD_ONLINE/prog/rSoundSubMixer.cpp` 161), rSoundHitInfo (`shi` 17, 5, 0x6ee3bb), rSoundEQ (`equr` 1, EQUR 1, a u8 version), rSoundBossBgm (`sbb` 1, 1), rLanguageResIDConverter (`lrc` 1, u32@0 1).
2. **The readers**, each from its load and save; raw images as typed headers plus named blocks; offsets as `RelOffset`.
3. **PS4:** DWARF widths per record; a crossing where they differ, `Refused` with its reason only where no rule is measured.
4. **Tests:** rstest tables per class: zero entries, one, many; an unknown version; an offset outside the image.

## Files

New modules under `crates/ddon-client/src/` (`sound_reverb.rs`, `vibration.rs`, `effect_2d.rs`, `effect_strip.rs`, `sound_mix.rs`, …), their `pc32/` crossings if any, new tests, registry lines, the `sound` and `effect` conformance families' lines.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: each class N of N (731 files), or the classes left named.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
