Slots: none.

# Brief: plan-MODEL-EFFECT-PATH-1: the effect file found from the client folder whether it names `nativePC` or `rom` (037 B83)

Role: implementer, plan-MODEL-EFFECT-PATH-1. Time box: 2.5 hours (the effect path, then B114's alpha rule and B112's PC SCMP3N bytes below). At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: SCENE-EXPORT-RESEARCH-1 (report §5, side bug): with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`, `model export` looks for `D:/DDON_02030004\usershader/DDOShaderPackage.mfx` and fails; the file is `nativePC/usershader/DDOShaderPackage.mfx`. The cause is `crates/ddon-cli/src/model.rs`'s `effect_file`: `rom.parent().unwrap_or(rom).join(EFFECT)`, right only when the folder is `rom`. Every later export (TEXTURE-RESOLVE-1's index, `stage export`) reads the same client folder, so the rule belongs in one place.

## Where you work

The core lane, before TEXTURE-RESOLVE-1: `D:/ddon-client-explorer-wt/core-1` (MODEL-IBM-1 merged into main at 79c2df6; main is now 22abefd), `git switch -c model-effect-path-1 main` from its root; its in-worktree `target/` is warm. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-effect-path-1/`. The explorer's `AGENTS.md` is binding (the file system comes in through an argument; tests use `ClientFolder::resolve`'s fake). Gate: `cargo xtask check` (conformance is unchanged by this package; run it once with each form of the variable).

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

## Also in this package: the alpha rule (037 B114, added by the coordinator, 2026-12-02)

LEO-PREVIEW-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/leo-preview-1/report.md`, "Defect found") rendered the Rust export: materials with `alphatest` set, `alphatest_ref` 0, `alphatest_func` 4 and a blending state (the eyebrow, eye-shadow, crack and hair cards: `pl000000_00.mrl` materials 14-17, `hr101003.mrl` material 0) are written MASK at cutoff 0.0, so every texel passes and they draw opaque. MODEL-IBM-1 counted 10,719 materials with alphatest at ref 0 among 20,503 with alphatest. `crates/ddon-cli/src/model/export.rs` `fn alpha` decides MASK before it looks at the blend state.

**The rule (the coordinator's ruling; `nDraw::COMPARISON_FUNC` from DWARF: NEVER 0, LESS 1, EQUAL 2, LESS_EQUAL 3, GREATER 4, NOT_EQUAL 5, GREATER_EQUAL 6, ALWAYS 7; EQUIP-DISPLAY-EVIDENCE-1 §5):**
1. The blend state enables blending on the first render target → BLEND (the alpha test kept in the material's extras).
2. Otherwise `alphatest` set → MASK with the cutoff by the function: GREATER (4) `(ref + 1) / 255` (alpha must exceed ref in 8 bits), GREATER_EQUAL (6) `ref / 255`, ALWAYS (7) OPAQUE; any other function a warning in the sidecar and OPAQUE.
3. Otherwise OPAQUE.

Rows in `tests/model_skin.rs`'s alpha table: ref 0 with blending (BLEND), ref 0 without (MASK at 1/255), ref 120 GREATER (121/255), GREATER_EQUAL, ALWAYS, an unknown function. The conformance check counts the alpha modes again over the 14,048 models and names the change against 79c2df6's (MASK 20,503, BLEND 61, OPAQUE 28,701).

## Also in this package: the PC SCMP3N normals (037 B112, added by the coordinator, 2026-12-02)

SCMP3N-EVIDENCE-0 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scmp3n-evidence-0/report.md` §5): in a **PC** input layout, `IEF_SCMP3N` (11) is three unsigned bytes x, y, z at bits 0, 8, 16 of its 32-bit unit, each `(n - 127) / 127` exactly as `IEF_S8N`, with byte 3 (bits 24-31) 0xFF (0xFF in 1,319,029 of 1,319,029 sampled words); written as `(clamp(v, -1, 1) + 1) * 127` per byte, nearest rounding (it gives the bytes `read` produced for every value, so the round trip stays byte-identical), top byte 0xFF. `IEF_UCMP3N` (12) on PC: bytes x (1/255), top byte 0xFF on write (no PC layout uses it). The **PS4** rule stays: three 10-bit fields at bits 0, 10, 20, `(n - 511) / 511` (the Season 2 ELF's `nDraw::InputLayout::read` 0x115d190, `R10G10B10A2_UNORM`), so `format.rs` decides by `Layout::Pc` against the PS4 layout. Measured with the byte rule on every 25th PC model (562 models): mean |length - 1| 0.0070 (was 0.3139), corners more than 60 degrees off 11.7% (was 46.0%); the rest follows vertex-coloured content (IANonSkinBC 16.1%), not the format. Case rows in `ddon-client/tests/model_vertex.rs` (0, 127, 254, 255 per byte, the top byte, PS4 against PC); the conformance check asserts SCMP3N mean |length - 1| at most 0.01 and the off share at most 15%, beside S8N's 10%, and the round trip stays 14,048 of 14,048 byte for byte.
