Slots: none.

# Brief: plan-SCMP3N-EVIDENCE-0: how the game decodes the `IEF_SCMP3N` normal (037 B112's evidence step)

Role: researcher (IDA variant), plan-SCMP3N-EVIDENCE-0, read-only. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: read-only, on a private copy of the 9.5 database under `target/ida/` (`bash tools/ida/private_copy.sh <name>`), opened without saving. Facts come from the ELF's code and DWARF; IDA corroborates.

## Why

MODEL-IBM-1 (explorer main 79c2df6) fixed the S8N normals (unsigned with a bias of 127: `(b - 127) / 127`), but the `IEF_SCMP3N` normal element still decodes wrong: 46.4% of its corners are more than 60 degrees off their triangle (S8N: 6.3%), and none of two's complement, unsigned x2-1, a 512 bias, a 511.5 bias, or an 11-11-10 split gives unit length (mean |length - 1| about 0.30 over 11.7M normals). The explorer's decoder: `D:/ddon-client-explorer/crates/ddon-client/src/model/vertex/format.rs`; the conformance check printing the share: `crates/ddon-cli/tests/conformance/model_gltf.rs`.

## Do

1. **The format:** find `IEF_SCMP3N` in DWARF (the bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900`, `rg SCMP3N output_2026-12-01_024_merge900`: the input element format enum and its neighbours) and where the ELF maps it to a hardware vertex format (the vertex declaration builder: `nDraw`, `cDraw`, the input layout creation; the PS4 Gnm buffer format and channel type it becomes). Name the bit layout (component widths, order, signedness, normalisation) as the code sets it, with the instruction lines.
2. **The PC side:** the PC client uses the same element on D3D11 (`D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx`, the input layouts; `specs/037-client-explorer/research/scripts/shader-apply-research-1/` has readers for the package): the DXGI format the element maps to there.
3. **The shader's unpack:** if the hardware format is not self-normalising, find the vertex shader's unpack of that input (a scale, bias, or a decode such as octahedral or a spherical mapping).
4. **Check it** on real data: with the rule found, decode a sample of SCMP3N normals from a few models (the explorer's `model` reader or a Python script reading the `.mod` vertex buffers) and report unit length and the corner-angle share against the face normals, as the conformance check measures.

## Never

- Never change git state, the code or the IDA database: no rename, retype, comment, patch or save.
- No model call.
- Write only under `specs/037-client-explorer/research/scmp3n-evidence-0/` and `research/scripts/scmp3n-evidence-0/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/scmp3n-evidence-0/report.md`. The report holds the layout with its evidence, the PC format, the unpack, the measured check, and the rule for `format.rs` in one paragraph.
