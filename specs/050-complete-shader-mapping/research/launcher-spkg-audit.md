# `launcher.spkg` Audit (`D:\DDON_02030004\nativePC\sa\DX9\launcher.arc`)

## Summary

Extracted `launcher/sc/DX9/launcher.spkg` from `sa\DX9\launcher.arc` and audited it against
`usershader\DDOShaderPackage.mfx` with `shader extract`, `shader solve` (`--tier small --tier tier1
--budget 10000`), `shader reverse`, and `shader programs --proven --solved --ctab-align --fxc`.

| Metric | Value |
| --- | --- |
| Shaders (`SHADER` records) | `25` |
| Programs (VS / PS) | `36` (`12` VS, `24` PS) |
| Input layouts (`ia_list`) | `9` |
| Request IDs | `26` (`27` table entries incl. empty slot) |
| Proven request IDs (`shader solve`) | `18 / 26` (`69.2%`) |
| Fully solved shaders | `17 / 25` (`68.0%`) |
| Proven VS / PS programs | `10 / 12` VS, `16 / 24` PS |
| Candidates tested | `70,047` |
| Unsolved shader residuals | `8` |
| DX9 bridge L2 semantic equivalence | `27 / 27` (`100.0%`: `10/10` VS, `17/17` PS) |
| DX9 bridge L4 instruction-identical | `25 / 27` (`10/10` VS, `15/17` PS) |
| DX9 bridge L1 ABI diffs / refusals | `0` / `0` |

## Overlap with `root.spkg`

- **Program bytecode (SHA-256):** `34 / 36` programs are byte-identical to programs in
  `root.spkg`; **`2` programs are unique to `launcher.spkg`**.
- **Proven `request_id`s:** `16 / 18` proven requests also appear in `root.spkg`'s proven set;
  **`2` proven requests are unique to `launcher.spkg`**:
  - shader `2`: `TFilter:0` (`request_id = 736613250908236570`, `enum`)
  - shader `1`: `TSystem:5` (`request_id = 12114011917547808445`, `enum`)

## Proven Requests by Technique

| Technique | Hits | Sources |
| --- | --- | --- |
| `TDevelop` | `7` | `enum=7` |
| `TSystem` | `6` | `enum=6` |
| `TGUI` | `2` | `enum=2` |
| `TBrowserFont` | `1` | `solve=1` |
| `TDummy` | `1` | `enum=1` |
| `TFilter` | `1` | `enum=1` |

## `shader reverse` Results

- Resources resolved: `102 / 102`
- CTAB parsed: `36 / 36`
- Top-1 mapped: `25`, unmatched: `0`
- Against `17` ground-truth shader hits: Top-1 `0.5882` (`10/17`), Top-3 `0.8235` (`14/17`),
  MRR `0.6863`.

## DX9 Bridge Parity (`shader programs --proven --solved --ctab-align --fxc`)

- `enumerated-requests`: `18 / 26` (`18` hits), `unique-hlsl`: `36`, `hlsl-refused`: `0`,
  `invalid-program-refs`: `0`, `targets`: `27`.
- **Vertex shaders (`10` targets):** `10/10` L4 instruction-identical, `10/10` L2 equivalent,
  `0` ABI diffs, `avg_instr_delta = 0.00`.
- **Pixel shaders (`17` targets):** `15/17` L4 instruction-identical, `17/17` L2 equivalent,
  `1` def-layout-only, `1` body-differs (`TGUI:1`, `+2` instrs), `0` ABI diffs,
  `avg_instr_delta = 0.24`.
- Observed `encode_targets` modes: `0x0`, `0x5`, `0x6` (all covered by existing bridge rules;
  no new `PC_DECODE_MODES` observed).

## Residual Unsolved Shaders (`8`)

| Shader | Remaining Request ID | Top Candidate | Tested | Blocking Reason |
| --- | --- | --- | --- | --- |
| `4` | `1416460504030389070` | `TPrimitive2D:0` | `10,000` | budget exhausted (branch estimate `8,918,138,880`) |
| `5` | `1479455040877936572` | `TImagePlaneFilter:0` | `10,000` | budget exhausted (top pass branch estimate `1`) |
| `6` | `3655277159170260470` | `TSystem:0` | `40` | candidate space exhausted without matching `request_id` |
| `7` | `5509677062240766348` | `TBloomFilter:1` | `10,000` | budget exhausted (top pass branch estimate `1`) |
| `11` | `8871210120391982960` | `TAntialiasing:0` | `10,000` | budget exhausted (top pass branch estimate `1`) |
| `13` | `11022802595587316980` | `TBloomFilter:1` | `10,000` | budget exhausted (top pass branch estimate `1`) |
| `22` | `17863943903728916105` | `TImagePlaneFilter:0` | `10,000` | budget exhausted (top pass branch estimate `1`) |
| `24` | `18391375043772775735` | `TFilter:0` | `10,000` | budget exhausted (top pass branch estimate `2`) |

No bridge fixes are needed for `launcher.spkg` (`27/27` L2 equivalent, `0` ABI diffs). The `8`
remaining requests reflect either large combinatoric spaces (`TPrimitive2D:0`) or non-default
post-filter / `TSystem:0` draw/texture combinations deferred to runtime capture fallback.
