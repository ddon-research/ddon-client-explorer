Slots: none.

# Brief: plan-MODEL-EFFECT-PATH-1: the effect file found from the client folder whether it names `nativePC` or `rom` (037 B83)

Role: implementer, plan-MODEL-EFFECT-PATH-1. Time box: 1 hour. At 0.75 hours, commit and end with a handoff.

IDA: none.

Usage: SCENE-EXPORT-RESEARCH-1 (report §5, side bug): with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`, `model export` looks for `D:/DDON_02030004\usershader/DDOShaderPackage.mfx` and fails; the file is `nativePC/usershader/DDOShaderPackage.mfx`. The cause is `crates/ddon-cli/src/model.rs`'s `effect_file`: `rom.parent().unwrap_or(rom).join(EFFECT)`, right only when the folder is `rom`. Every later export (TEXTURE-RESOLVE-1's index, `stage export`) reads the same client folder, so the rule belongs in one place.

## Where you work

The core lane, by reuse, right after MODEL-IBM-1 merges and before TEXTURE-RESOLVE-1: `D:/ddon-client-explorer-wt/core-1`, `git switch -c model-effect-path-1 main` from its root; its target rule. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-effect-path-1/`. The explorer's `AGENTS.md` is binding (the file system comes in through an argument; tests use `ClientFolder::resolve`'s fake). Gate: `cargo xtask check` (conformance is unchanged by this package; run it once with each form of the variable).

## Do

1. **`ddon-client-fs`:** `ClientFolder` resolves a named folder to `{ native, rom }`: a folder with a `rom` child is the native folder; a folder named `rom` (or holding the archives) is the rom, its parent the native folder. `ClientFolder::effect_file()` = `native/usershader/DDOShaderPackage.mfx`. The rule is one function over an `is_dir` fake, as `resolve` already takes.
2. **`model.rs`:** `effect_file` uses it; `--effect` still wins. The README and `model.rs`'s module doc say both forms work.
3. **Tests:** rstest rows in `crates/ddon-client-fs/tests/`: the variable names `nativePC`; names `rom`; names a folder with neither (refused, naming both tried paths); empty.

## Files

`crates/ddon-client-fs/src/lib.rs`, `crates/ddon-client-fs/tests/` (rows), `crates/ddon-cli/src/model.rs` (`effect_file` only), the README's client-folder line.

## Done

- `model export` of `stage/st0200/st0200/scr/lb/lb000/model/lb000_00_md00.mod` with no `--effect` succeeds under `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC` and under `…/nativePC/rom`.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
