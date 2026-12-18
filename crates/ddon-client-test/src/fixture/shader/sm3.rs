//! Canonical deterministic Shader Model 3 token-stream encoders.

/// Version token for `vs_3_0`.
pub const VS_3_0: u32 = 0xfffe_0300;
/// Version token for `ps_3_0`.
pub const PS_3_0: u32 = 0xffff_0300;
/// End-of-stream token.
pub const END: u32 = 0x0000_ffff;

/// Temporary register file (`r#`).
pub const TEMP: u32 = 0;
/// Input register file (`v#`).
pub const INPUT: u32 = 1;
/// Float constant register file (`c#`).
pub const CONST: u32 = 2;
/// Address / texture register file (`a#` / `t#`).
pub const ADDR: u32 = 3;
/// Vertex output register file (`o#`).
pub const OUTPUT: u32 = 6;
/// Integer constant register file (`i#`).
pub const CONSTINT: u32 = 7;
/// Pixel colour output register file (`oC#`).
pub const COLOROUT: u32 = 8;
/// Pixel depth output register (`oDepth`).
pub const DEPTHOUT: u32 = 9;
/// Sampler register file (`s#`).
pub const SAMPLER: u32 = 10;
/// Boolean constant register file (`b#`).
pub const CONSTBOOL: u32 = 14;
/// Loop counter register (`aL`).
pub const LOOP: u32 = 15;
/// Miscellaneous register file (`vPos`, `vFace`).
pub const MISCTYPE: u32 = 17;
/// Predicate register file (`p#`).
pub const PREDICATE: u32 = 19;

/// Identity swizzle (`xyzw`).
pub const SWZ_XYZW: u32 = 0xe4;
/// Broadcast `.x` swizzle (`xxxx`).
pub const SWZ_XXXX: u32 = 0x00;
/// Broadcast `.y` swizzle (`yyyy`).
pub const SWZ_YYYY: u32 = 0x55;
/// Broadcast `.z` swizzle (`zzzz`).
pub const SWZ_ZZZZ: u32 = 0xaa;
/// Broadcast `.w` swizzle (`wwww`).
pub const SWZ_WWWW: u32 = 0xff;

/// Write mask `.x`.
pub const MASK_X: u32 = 0x01;
/// Write mask `.xy`.
pub const MASK_XY: u32 = 0x03;
/// Write mask `.xyz`.
pub const MASK_XYZ: u32 = 0x07;
/// Write mask `.xyzw`.
pub const MASK_XYZW: u32 = 0x0f;

/// Encode a slice of 32-bit SM3 tokens as little-endian bytes.
pub fn encode_words(words: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 4);
    for word in words {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out
}

/// Encode an instruction token with operand count, control byte, and optional predicate bit.
pub const fn inst(opcode: u16, len: u32, control: u32, predicated: bool) -> u32 {
    (opcode as u32)
        | ((control & 0xff) << 16)
        | ((len & 0xf) << 24)
        | if predicated { 0x1000_0000 } else { 0 }
}

/// Encode a register parameter token with register file, index, swizzle/mask, and modifier.
pub const fn reg_token(kind: u32, number: u32, swizzle_or_mask: u32, modifier: u32) -> u32 {
    0x8000_0000
        | (number & 0x7ff)
        | ((kind & 7) << 28)
        | ((kind & 0x18) << 8)
        | ((swizzle_or_mask & 0xff) << 16)
        | ((modifier & 0xf) << 24)
}

/// Encode a destination parameter token writing components selected by `mask`.
pub const fn dst(register: u32, number: u32, mask: u32) -> u32 {
    reg_token(register, number, mask, 0)
}

/// Encode a source parameter token with the given `swizzle` and `modifier`.
pub const fn src_with(register: u32, number: u32, swizzle: u32, modifier: u32) -> u32 {
    reg_token(register, number, swizzle, modifier)
}

/// Encode a source parameter token with identity swizzle (`.xyzw`) and no modifier.
pub const fn src(register: u32, number: u32) -> u32 {
    src_with(register, number, SWZ_XYZW, 0)
}

/// Pack four 2-bit component indices into an 8-bit SM3 swizzle.
pub const fn swz(x: u32, y: u32, z: u32, w: u32) -> u32 {
    (x & 3) | ((y & 3) << 2) | ((z & 3) << 4) | ((w & 3) << 6)
}

/// Encode a source parameter token broadcasting component `comp` across all four lanes.
pub const fn scalar_src(register: u32, number: u32, comp: u32, modifier: u32) -> u32 {
    src_with(register, number, swz(comp, comp, comp, comp), modifier)
}

/// Build an instruction token followed by its `params`.
pub fn op(opcode: u32, control: u32, params: &[u32]) -> Vec<u32> {
    let length = u32::try_from(params.len()).expect("operand count fits u32");
    let mut tokens = vec![opcode | (control << 16) | (length << 24)];
    tokens.extend_from_slice(params);
    tokens
}

/// Build a `dcl` instruction declaring an input or output register with semantic `usage`/`index`.
pub fn dcl(usage: u32, index: u32, register: u32, number: u32) -> Vec<u32> {
    op(
        31,
        0,
        &[
            0x8000_0000 | (usage & 0x1f) | ((index & 0xf) << 16),
            dst(register, number, MASK_XYZW),
        ],
    )
}

/// Build a fixed-size `dcl` instruction array for an input or output register.
pub const fn dcl_array(usage: u32, index: u32, register: u32, number: u32) -> [u32; 3] {
    [
        inst(31, 2, 0, false),
        0x8000_0000 | (usage & 0x1f) | ((index & 0xf) << 16),
        dst(register, number, MASK_XYZW),
    ]
}

/// Build a `dcl` instruction declaring a sampler with texture type (`2` = 2D, `3` = cube, `4` = volume).
pub fn dcl_sampler(texture: u32, number: u32) -> Vec<u32> {
    op(
        31,
        0,
        &[
            0x8000_0000 | (texture << 27),
            dst(SAMPLER, number, MASK_XYZW),
        ],
    )
}

/// Build a fixed-size `dcl_2d s#` instruction array.
pub const fn dcl_sampler_2d(reg: u32) -> [u32; 3] {
    [
        inst(31, 2, 0, false),
        0x8000_0000 | (2 << 27),
        dst(SAMPLER, reg, MASK_XYZW),
    ]
}

/// Build a `def c#, x, y, z, w` instruction.
pub fn def(number: u32, value: [f32; 4]) -> Vec<u32> {
    let mut params = vec![dst(CONST, number, MASK_XYZW)];
    params.extend(value.map(f32::to_bits));
    op(81, 0, &params)
}

/// Build a fixed-size `def c#, x, y, z, w` instruction array.
pub const fn def_c(reg: u32, vals: [f32; 4]) -> [u32; 6] {
    [
        inst(81, 5, 0, false),
        dst(CONST, reg, MASK_XYZW),
        vals[0].to_bits(),
        vals[1].to_bits(),
        vals[2].to_bits(),
        vals[3].to_bits(),
    ]
}

/// Build a `defi i#, x, y, z, w` instruction.
pub fn defi(number: u32, value: [i32; 4]) -> Vec<u32> {
    let mut params = vec![dst(CONSTINT, number, MASK_XYZW)];
    params.extend(value.map(i32::cast_unsigned));
    op(48, 0, &params)
}

/// Assemble a complete SM3 token stream from a version token, optional comment words,
/// instruction slices, and a trailing [`END`] token.
pub fn assemble(version: u32, ctab: Option<&[u32]>, body: &[Vec<u32>]) -> Vec<u8> {
    std::iter::once(version)
        .chain(ctab.into_iter().flatten().copied())
        .chain(body.iter().flatten().copied())
        .chain(std::iter::once(END))
        .flat_map(u32::to_le_bytes)
        .collect()
}

/// Assemble a complete SM3 token stream from a version token, optional comment words,
/// flat body tokens, and a trailing [`END`] token.
pub fn assemble_words(version: u32, ctab: Option<&[u32]>, body: &[u32]) -> Vec<u8> {
    let mut words = Vec::with_capacity(2 + ctab.map_or(0, <[u32]>::len) + body.len());
    words.push(version);
    if let Some(comment) = ctab {
        words.extend_from_slice(comment);
    }
    words.extend_from_slice(body);
    words.push(END);
    encode_words(&words)
}

/// Minimal valid `vs_3_0` pass-through vertex shader (`mov o0, v0`).
pub fn minimal_vs_code() -> Vec<u8> {
    assemble(
        VS_3_0,
        None,
        &[
            dcl(0, 0, INPUT, 0),
            dcl(0, 0, OUTPUT, 0),
            op(1, 0, &[dst(OUTPUT, 0, MASK_XYZW), src(INPUT, 0)]),
        ],
    )
}

/// Minimal valid `ps_3_0` pixel shader outputting `c0` to `oC0` (and optionally `oC1` when `mrt`).
pub fn minimal_ps_code(mrt: bool) -> Vec<u8> {
    let mut body = vec![op(1, 0, &[dst(COLOROUT, 0, MASK_XYZW), src(CONST, 0)])];
    if mrt {
        body.push(op(1, 0, &[dst(COLOROUT, 1, MASK_XYZW), src(CONST, 0)]));
    }
    assemble(PS_3_0, None, &body)
}
