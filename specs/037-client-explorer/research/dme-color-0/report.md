
- Handle `0x7B2C216E` is the `$Globals` cbuffer. Its top 20 bits are `JAMCRC("$Globals") & 0xFFFFF`, and its low 12 bits are object index 366.
- Floats [1..3] are `$Globals.fAlbedoColor` and floats [40..42] are `$Globals.fSpecularColor`.
- The two `getVector3F` handles are those same two variables: `0x5B828801` is `fSpecularColor` and `0x5B801801` is `fAlbedoColor`.
- The game applies every record of the set: the test only skips a material when a pointer distance squared is at most FLT_EPSILON.
- The explorer already turns both constants into glTF. The package writes the set over each material's constants before the bake: about 150-250 lines in 5 files.

## 1. The cbuffer and how the handle is made
- **The hash:** `sShader2::initObjectTable` (0x127c1a0) sets `OBJECT_INFO.id = MtCRC::getCRC(name, 0xFFFFFFFF) & 0xFFFFF`. `getObjectHandle` (0x12807b0) returns `index | id << 12`.
- **Tested on known names** (`scripts/check_crc20.py`): the rule matches 26 of 26 handles. That is the 25 named PC slot handles plus `0x7B2C216E`.
- **The name and index:** in the PC `DDOShaderPackage.mfx.json`, object 366 is `$Globals`, kind 0 (constant buffer), with 36 variables (`scripts/globals_vars.out.txt`).
- **Why ENEMY-EXPORT-1 missed it:** it compared the full 32-bit CRC. Only the low 20 bits are kept: `JAMCRC("$Globals")` is 0xDA67B2C2.

## 2. The constants and their explorer parameters
| Floats | `$Globals` variable | What the explorer does with it |
|---|---|---|
| [1..3] | `fAlbedoColor` | `edit_colors::bake` multiplies it into the `FAlbedoMap` base-colour texture; `colors::constant` reads it for colour-mask materials |
| [40..42] | `fSpecularColor` | `materials::specular` → `set_specular_color` → `KHR_materials_specular` `specularColorFactor` |

## 3. The two `getVector3F` handles
- **The handle's bits** (read in `getVector3F` 0x116ad30 and `setVectorF` 0x116ac60):
  - bits 22-31: cbuffer index, 0x16E = 366;
  - bits 12-21: float offset;
  - bits 10-11: component count minus 1.
- **The two handles:**
  - `0x5B828801` is offset 40, 3 floats: `fSpecularColor`, compared with `e.specular`.
  - `0x5B801801` is offset 1, 3 floats: `fAlbedoColor`, compared with `e.albedo`.
- **The test always passes:** the threshold `dword_1F2C7DC` is 0x34000000, which is FLT_EPSILON. A material is skipped only when both pointer distances are exactly 0.

Not checked: what bits 0-9 hold (`0x001` in both handles), and the PS4 shader package's own index for `$Globals` (366 is from the PC package).

## 4. How `.dmt` colour sets are applied today
- `model::colors::colour` applies a set only to materials whose `FAlbedo` is `FAlbedoMapAddColorMask`.
- `Colors` holds a `.dmt` `Montage`, and enemy `write_model` passes `montage: None`.
- The character edit's route already fits the enemy's set: `edit_colors::write` writes constants over `NamedMaterial.constants`, and the bakes run after it.

## The package that applies the colour set
1. **`crates/ddon-client/src/montage_em.rs`:** turn `ColorInfo` into `MaterialColor` values, with `specular` going to `$Globals.fSpecularColor` and `albedo` to `$Globals.fAlbedoColor`.
2. **`crates/ddon-cli/src/model/client.rs`:** `ClientModel` gets a field for the constant overrides.
3. **`crates/ddon-cli/src/model/materials.rs`:** in `build`, write each override over `named.constants` for the record's `index` slot, before `bake` and `specular`.
4. **`crates/ddon-cli/src/enemy.rs`:** `write_model` passes `color_set(model_color)`, and `colour_line` is dropped.
5. **A conformance test:** one enemy whose base colour and specular factor change.

Expected effect on the route count: +1, to 15 of 24.

Files are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/dme-color-0/scripts/`:
- `find_handles.py`
- `globals_layout.py`
- `globals_vars.py` and `globals_vars.out.txt`
- `check_crc20.py` and `check_crc20.out.txt`
- `ida_reads.txt`

IDA was read on a private copy, `target/ida/dme_color_0/`. Nothing was saved or changed there.
