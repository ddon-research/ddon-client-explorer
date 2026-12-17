//! Pure SM3 replacement target extraction, `D3DXSHADER_*` flag mapping, and L1–L3
//! verification (`d3dx9shader.h`, `d3dcompiler.h`).

use super::super::program::{ProgramError, Stage, read_token_stream};
use super::canonical::{CanonicalReport, compare_canonical};
use super::eval::{EvalError, SemanticResult, verify_equivalence};

const D3DXSHADER_DEBUG: u32 = 1 << 0;
const D3DXSHADER_SKIPVALIDATION: u32 = 1 << 1;
const D3DXSHADER_SKIPOPTIMIZATION: u32 = 1 << 2;
const D3DXSHADER_PACKMATRIX_ROWMAJOR: u32 = 1 << 3;
const D3DXSHADER_PACKMATRIX_COLUMNMAJOR: u32 = 1 << 4;
const D3DXSHADER_PARTIALPRECISION: u32 = 1 << 5;
const D3DXSHADER_AVOID_FLOW_CONTROL: u32 = 1 << 9;
const D3DXSHADER_PREFER_FLOW_CONTROL: u32 = 1 << 10;
const D3DXSHADER_ENABLE_STRICTNESS: u32 = 1 << 11;
const D3DXSHADER_ENABLE_BACKWARDS_COMPATIBILITY: u32 = 1 << 12;
const D3DXSHADER_IEEE_STRICTNESS: u32 = 1 << 13;
const D3DXSHADER_OPTIMIZATION_MASK: u32 = 0x3 << 14;
const D3DXSHADER_OPTIMIZATION_LEVEL0: u32 = 1 << 14;
const D3DXSHADER_OPTIMIZATION_LEVEL3: u32 = 1 << 15;
const D3DXSHADER_OPTIMIZATION_LEVEL2: u32 = 0x3 << 14;

const FLAG_MAP: [(u32, &str); 9] = [
    (D3DXSHADER_DEBUG, "/Zi"),
    (D3DXSHADER_SKIPVALIDATION, "/Vd"),
    (D3DXSHADER_SKIPOPTIMIZATION, "/Od"),
    (D3DXSHADER_PARTIALPRECISION, "/Gpp"),
    (D3DXSHADER_AVOID_FLOW_CONTROL, "/Gfa"),
    (D3DXSHADER_PREFER_FLOW_CONTROL, "/Gfp"),
    (D3DXSHADER_ENABLE_STRICTNESS, "/Ges"),
    (D3DXSHADER_ENABLE_BACKWARDS_COMPATIBILITY, "/Gec"),
    (D3DXSHADER_IEEE_STRICTNESS, "/Gis"),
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
    let mut out = Vec::new();
    if flags & D3DXSHADER_PACKMATRIX_ROWMAJOR != 0 {
        out.push("/Zpr");
    } else if flags & D3DXSHADER_PACKMATRIX_COLUMNMAJOR != 0 {
        out.push("/Zpc");
    } else {
        out.push("/Zpr");
    }
    for (bit, switch) in FLAG_MAP {
        if flags & bit != 0 {
            out.push(switch);
        }
    }
    if flags & D3DXSHADER_SKIPOPTIMIZATION == 0 {
        match flags & D3DXSHADER_OPTIMIZATION_MASK {
            D3DXSHADER_OPTIMIZATION_LEVEL0 => out.push("/O0"),
            D3DXSHADER_OPTIMIZATION_LEVEL2 => out.push("/O2"),
            D3DXSHADER_OPTIMIZATION_LEVEL3 => out.push("/O3"),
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
