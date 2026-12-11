Slots: none.

# Brief: plan-MATERIAL-STATES-1: every material's states named: its class, function choices, textures, samplers and constant-buffer values by member (037 B69)

Role: implementer, plan-MATERIAL-STATES-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff. MATERIAL-TRANSLATE-1 follows you in this worktree.

IDA: none.

Usage: the user, 2026-12-02: the armour is colourless and the chains show black rectangles. The export can translate a material only once its states are named: `FAlbedo=FAlbedoMapAddColorMask`, `tColorMaskMap`, `CBColorMask.fColorMaskRate`, `$Globals.fShininess`. SHADER-APPLY-RESEARCH-1 did this in Python (`research/scripts/shader-apply-research-1/census.py`); the explorer does it in Rust.

## Where you work

The core lane's kept worktree, `D:/ddon-client-explorer-wt/core-1` (MODEL-EFFECT-PATH-1 merged there as main 062746f): `git -C D:/ddon-client-explorer-wt/core-1 switch -c material-states-1 main`. Its target stays in the worktree (`core-1/target`, a warm release build; D must keep over 20 GB free, so check `df -h /d` before a full debug or coverage build and say so in a message to main if it would go under). Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/material-states-1/`.

Since this brief was written, main gained MODEL-EFFECT-PATH-1: `MaterialInfo`'s alpha test now decides glTF's alpha mode in `model_skin.rs` (BLEND when the blend state blends, else MASK by the test's function, with `MaterialMap::alpha_warning`), and the client folder resolves both `nativePC` and `rom` (`ClientDirs`, `effect_file()`). Build on those; do not move the alpha rule.

The explorer's `AGENTS.md` is binding (domain on bytes; layouts cited by header or function: `nDrawMaterial.h`, `rMaterial::loadEnd`, `sShader2::remapObjectHandle`; comments as the code is now, no provenance; tests in `tests/` as rstest tables; no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## What exists

- `crates/ddon-client/src/material/state.rs`: `State { kind, group, index, value, handle }`, `State::object()` (the handle's low 12 bits, the effect file's object index), `State::texture()`, `Materials::states(material)`, `name_hash`.
- `crates/ddon-client/src/shader.rs` and `shader/records.rs`: the effect file's objects, `Object::kind_name()`, `ConstantBuffer { id, variables, initial_values }`, `Variable { name, offset (in words), size, … }`.
- `MaterialInfo` (`material.rs`) decodes `alphatest`, `alphatest_ref`, `alphatest_func` and the state handles.

## Do

1. **Measure first:** a conformance test reproduces the census over every PC `.mod` and its `.mrl` (`research/scripts/shader-apply-research-1/census.out.txt`): 14,049 models, 188,920 primitives, 188,920 resolved (measured: that file, 2026-12-02); primitives by material class (DDMrlStdEstScr 80,213, Vfx 55,760, Obj 35,910, MaterialNull 12,357, `dti 0x17ebebb4` 3,581, ScrWater 1,095, MaterialStd 4, same source), and the texture slots and function choices per class. Equal counts are the test's first assertion. Primitive weighting needs the model's material numbers; read them through `ddon_client::model` (no change to its files).
2. **Named states** in a new `crates/ddon-client/src/material/named.rs` (state.rs extended only where a type must move): `Materials::named(material, &Effect) -> NamedMaterial` with
   - `class`: the material's DTI by `jamcrc("nDraw::<class>") & 0x7fffffff`, named from the effect file's technique objects; an unnamed id kept as `Unnamed(u32)`;
   - `functions: BTreeMap<String, String>`: each `STATE_FUNCTION`'s switch object name → chosen object name;
   - `textures: BTreeMap<String, TextureRef>`: slot object name → the texture path (or the shader's default);
   - `samplers: BTreeMap<String, String>`: slot → sampler state object name;
   - `constants: BTreeMap<String, Vec<f32>>`: `<buffer>.<member>` → values, read from the state block's constant buffer at each `Variable`'s offset and size, named by the effect file's CBUFFER member table;
   - `raw`: the states as they are, for a value no name covers.
   Effect-file lookups (object by index, a buffer's member by offset) go into `shader.rs` as public accessors if missing.
3. **A view:** `export --to json` (or the existing document path for `.mrl`) shows the named states beside the raw ones; the import ignores the named view, so 14,122 `.mrl` (measured: PREP4-NPC-EXPORT `counts.sh`) still read and write byte for byte.
4. **Data checks reported as warnings** (`conformance:` lines): the class id `0x17ebebb4` (no technique name found; 775 files (measured: census.out.txt)) named or counted; a constant-buffer state whose offset and size lie past its block; a handle whose object is not of the state's kind.
5. **Tests:** synthetic `.mrl` and effect files in an rstest table, one row per state kind (function, cbuffer, sampler, texture, procedural, other), a member at the buffer's last word, a state past the block (refused by name), an unnamed class.

## Files

New `crates/ddon-client/src/material/named.rs`, `crates/ddon-client/src/material.rs` (its `mod`/`pub use` lines), `crates/ddon-client/src/material/state.rs` (only if a type moves), `crates/ddon-client/src/shader.rs` (accessors only), the `.mrl` document view in `crates/ddon-cli/src/document*` if the JSON view lives there, new `crates/ddon-client/tests/material_named.rs`, a new `crates/ddon-cli/tests/conformance/material.rs` and its `families!` line. Not `crates/ddon-cli/src/model*`.

## Done

- The census counts reproduced in Rust (step 1), equal to the research's.
- ab210000's material 0 (`armor/ab210000_00/obj/ab/ab210000/model/ab210000_00.mrl`) named: `FAlbedo` choice, `tAlbedoMap` = its `_NUKI` map, `tColorMaskMap`, `CBColorMask.fColorMaskRate` and `fColorMaskThreshold`, `$Globals.fShininess`, `fSpecularColor`, `fAlbedoBlendColor` (0.2, 0.2, 0.2, 1) (measured: `research/shader-apply-research-1/report.md` §2), `alphatest_ref` 120.
- Every PC material's states named, or the unnamed counted by class; 14,122 `.mrl` still byte for byte.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
