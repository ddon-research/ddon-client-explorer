//! Pure SM3 replacement target extraction, `D3DXSHADER_*` flag mapping, and L1–L3
//! verification (`d3dx9shader.h`, `d3dcompiler.h`).

use super::super::program::{ProgramError, Stage, read_token_stream};
use super::canonical::{CanonicalReport, compare_canonical};
use super::eval::{EvalError, SemanticResult, verify_equivalence};

bitflags::bitflags! {
    /// `D3DXSHADER_*` compiler flags recorded in `CTAB.flags` (`d3dx9shader.h`).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct D3dxShaderFlags: u32 {
        const DEBUG = 1 << 0;
        const SKIPVALIDATION = 1 << 1;
        const SKIPOPTIMIZATION = 1 << 2;
        const PACKMATRIX_ROWMAJOR = 1 << 3;
        const PACKMATRIX_COLUMNMAJOR = 1 << 4;
        const PARTIALPRECISION = 1 << 5;
        const AVOID_FLOW_CONTROL = 1 << 9;
        const PREFER_FLOW_CONTROL = 1 << 10;
        const ENABLE_STRICTNESS = 1 << 11;
        const ENABLE_BACKWARDS_COMPATIBILITY = 1 << 12;
        const IEEE_STRICTNESS = 1 << 13;
        const OPTIMIZATION_LEVEL0 = 1 << 14;
        const OPTIMIZATION_LEVEL3 = 1 << 15;
        const OPTIMIZATION_LEVEL2 = 0x3 << 14;
        const OPTIMIZATION_MASK = 0x3 << 14;
    }
}

const FLAG_MAP: [(D3dxShaderFlags, &str); 9] = [
    (D3dxShaderFlags::DEBUG, "/Zi"),
    (D3dxShaderFlags::SKIPVALIDATION, "/Vd"),
    (D3dxShaderFlags::SKIPOPTIMIZATION, "/Od"),
    (D3dxShaderFlags::PARTIALPRECISION, "/Gpp"),
    (D3dxShaderFlags::AVOID_FLOW_CONTROL, "/Gfa"),
    (D3dxShaderFlags::PREFER_FLOW_CONTROL, "/Gfp"),
    (D3dxShaderFlags::ENABLE_STRICTNESS, "/Ges"),
    (D3dxShaderFlags::ENABLE_BACKWARDS_COMPATIBILITY, "/Gec"),
    (D3dxShaderFlags::IEEE_STRICTNESS, "/Gis"),
];

/// Target profile and compiler flags recovered from an original SM3 token stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileTarget {
    /// Shader target profile such as `vs_3_0` or `ps_3_0`.
    pub target: String,
    /// Shader stage (`Vertex`, `Pixel`, or `Geometry`).
    pub stage: Stage,
    /// Raw `D3DXSHADER_CONSTANTTABLE::Flags` when a `CTAB` comment was present.
    pub ctab_flags: Option<u32>,
    /// Mapped `fxc.exe` flags derived from `ctab_flags` (defaults to `["/Zpr"]`).
    pub fxc_flags: Vec<&'static str>,
}

/// Maps `D3DXSHADER_*` bits recorded in `CTAB.flags` (`d3dx9shader.h`) to `fxc.exe` switches.
///
/// Defaults matrix packing to `/Zpr` (row-major) when neither `PACKMATRIX_ROWMAJOR` (`0x8`)
/// nor `PACKMATRIX_COLUMNMAJOR` (`0x10`) is set. Optimization level 1 (`0`) is `fxc`'s default
/// and is only overridden when `/O0`, `/O2`, or `/O3` bits are set without `SKIPOPTIMIZATION`.
#[must_use]
pub fn fxc_flags_from_ctab(flags: u32) -> Vec<&'static str> {
    let flags = D3dxShaderFlags::from_bits_retain(flags);
    let mut out = Vec::new();
    if flags.contains(D3dxShaderFlags::PACKMATRIX_ROWMAJOR) {
        out.push("/Zpr");
    } else if flags.contains(D3dxShaderFlags::PACKMATRIX_COLUMNMAJOR) {
        out.push("/Zpc");
    } else {
        out.push("/Zpr");
    }
    for (bit, switch) in FLAG_MAP {
        if flags.contains(bit) {
            out.push(switch);
        }
    }
    if !flags.contains(D3dxShaderFlags::SKIPOPTIMIZATION) {
        match flags.intersection(D3dxShaderFlags::OPTIMIZATION_MASK) {
            D3dxShaderFlags::OPTIMIZATION_LEVEL0 => out.push("/O0"),
            D3dxShaderFlags::OPTIMIZATION_LEVEL2 => out.push("/O2"),
            D3dxShaderFlags::OPTIMIZATION_LEVEL3 => out.push("/O3"),
            _ => {}
        }
    }
    out
}

/// Extracts the target profile and mapped `fxc.exe` compiler flags from an SM3 stream.
///
/// # Errors
///
/// Returns [`ProgramError`] if `code` is not a valid Direct3D 9 token stream.
pub fn compile_target_of(code: &[u8]) -> Result<CompileTarget, ProgramError> {
    let stream = read_token_stream(code)?;
    let ctab_flags = stream.constants.as_ref().map(|table| table.flags);
    let fxc_flags = fxc_flags_from_ctab(ctab_flags.unwrap_or(0));
    Ok(CompileTarget {
        target: stream.version.to_string(),
        stage: stream.version.stage,
        ctab_flags,
        fxc_flags,
    })
}

/// Combined L1 (ABI/stage), L2 (quad semantic), and L3 (canonical) verification report for a
/// compiled SM3 replacement against an original program.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplacementReport {
    /// Whether the compiled stream targets the same shader stage as the original.
    pub stage_match: bool,
    /// Version or `dcl` interface mismatches between original and compiled streams.
    pub abi_diffs: Vec<String>,
    /// L2 pure-Rust 2×2-quad differential semantic evaluation result.
    pub semantic: SemanticResult,
    /// L3 section-split canonical comparison and instruction-count delta.
    pub canonical: CanonicalReport,
}

impl ReplacementReport {
    /// Returns `true` when the shader stage and all L1 ABI declarations (`version` and `dcl`)
    /// match the original program.
    #[must_use]
    pub const fn l1_passed(&self) -> bool {
        self.stage_match && self.abi_diffs.is_empty()
    }
}

/// Verifies `compiled` SM3 bytecode against `original` across L1 ABI, L2 quad semantics, and L3
/// canonical equivalence.
///
/// # Errors
///
/// Returns [`EvalError`] if either stream fails token decoding or SM3 VM evaluation.
pub fn verify_replacement(
    original: &[u8],
    compiled: &[u8],
) -> Result<ReplacementReport, EvalError> {
    let orig_stream = read_token_stream(original)?;
    let comp_stream = read_token_stream(compiled)?;
    let stage_match = orig_stream.version.stage == comp_stream.version.stage;
    let canonical = compare_canonical(original, compiled)?;
    let abi_diffs = canonical.abi_diffs.clone();
    let semantic = verify_equivalence(original, compiled)?;
    Ok(ReplacementReport {
        stage_match,
        abi_diffs,
        semantic,
        canonical,
    })
}
