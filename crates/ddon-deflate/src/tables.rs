//! Deflate's fixed tables: the code counts, the extra bits of each length, distance and
//! bit-length code, the mappings from a match length or distance to its code, and the static
//! literal and distance trees (`trees.c`'s `tr_static_init`, evaluated at compile time).

/// Shortest match deflate encodes.
pub(crate) const MIN_MATCH: usize = 3;
/// Longest match deflate encodes.
pub(crate) const MAX_MATCH: usize = 258;
/// Number of length codes, not counting the end-of-block code.
pub(crate) const LENGTH_CODES: usize = 29;
/// Number of literal bytes.
pub(crate) const LITERALS: usize = 256;
/// Number of literal and length codes, the end-of-block code included.
pub(crate) const L_CODES: usize = LITERALS + 1 + LENGTH_CODES;
/// Number of distance codes.
pub(crate) const D_CODES: usize = 30;
/// Number of codes that send the bit lengths of the other trees.
pub(crate) const BL_CODES: usize = 19;
/// Size of the heap that builds a tree: every leaf and every inner node of the literal tree.
pub(crate) const HEAP_SIZE: usize = 2 * L_CODES + 1;
/// Longest code of the literal and distance trees.
pub(crate) const MAX_BITS: usize = 15;
/// Longest code of the bit-length tree.
pub(crate) const MAX_BL_BITS: usize = 7;
/// The end-of-block code.
pub(crate) const END_BLOCK: usize = 256;
/// Repeat the previous bit length 3 to 6 times (2 bits of count).
pub(crate) const REP_3_6: usize = 16;
/// Repeat a zero bit length 3 to 10 times (3 bits of count).
pub(crate) const REPZ_3_10: usize = 17;
/// Repeat a zero bit length 11 to 138 times (7 bits of count).
pub(crate) const REPZ_11_138: usize = 18;

/// Extra bits of each length code.
pub(crate) const EXTRA_LBITS: [u8; LENGTH_CODES] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
/// Extra bits of each distance code.
pub(crate) const EXTRA_DBITS: [u8; D_CODES] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// Extra bits of each bit-length code.
pub(crate) const EXTRA_BLBITS: [u8; BL_CODES] =
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
/// The order the bit-length codes' own lengths are sent in, most probable first.
pub(crate) const BL_ORDER: [u8; BL_CODES] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// A tree node: `fc` is its frequency while the tree is built and its code once it is, `dl`
/// its parent while the tree is built and its code length once it is (zlib's `ct_data`, whose
/// two unions this keeps).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Node {
    /// The frequency, then the code.
    pub(crate) fc: u16,
    /// The parent, then the code length.
    pub(crate) dl: u16,
}

/// The mappings from a match to its codes, and the static trees.
pub(crate) struct Codes {
    /// The length code of each match length less [`MIN_MATCH`].
    pub(crate) length_code: [u8; MAX_MATCH - MIN_MATCH + 1],
    /// The distance code of each distance less one: the first 256 entries directly, the last
    /// 256 by the distance's top bits (`d_code`).
    pub(crate) dist_code: [u8; 512],
    /// The first match length less [`MIN_MATCH`] of each length code.
    pub(crate) base_length: [u32; LENGTH_CODES],
    /// The first distance less one of each distance code.
    pub(crate) base_dist: [u32; D_CODES],
    /// The static literal tree, with the two codes no block uses that complete it.
    pub(crate) static_ltree: [Node; L_CODES + 2],
    /// The static distance tree: every code five bits.
    pub(crate) static_dtree: [Node; D_CODES],
}

/// The tables, built once at compile time.
pub(crate) static CODES: Codes = Codes::new();

impl Codes {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "length and distance codes are below 30"
    )]
    const fn new() -> Self {
        let mut length_code = [0u8; MAX_MATCH - MIN_MATCH + 1];
        let mut base_length = [0u32; LENGTH_CODES];
        let mut length = 0usize;
        let mut code = 0usize;
        while code < LENGTH_CODES - 1 {
            base_length[code] = length as u32;
            let mut n = 0;
            while n < (1 << EXTRA_LBITS[code]) {
                length_code[length] = code as u8;
                length += 1;
                n += 1;
            }
            code += 1;
        }
        // The length 258 has two codes (284 with 5 extra bits, or 285): 285 is the shorter.
        length_code[length - 1] = code as u8;

        let mut dist_code = [0u8; 512];
        let mut base_dist = [0u32; D_CODES];
        let mut dist = 0usize;
        code = 0;
        while code < 16 {
            base_dist[code] = dist as u32;
            let mut n = 0;
            while n < (1 << EXTRA_DBITS[code]) {
                dist_code[dist] = code as u8;
                dist += 1;
                n += 1;
            }
            code += 1;
        }
        dist >>= 7;
        while code < D_CODES {
            base_dist[code] = (dist << 7) as u32;
            let mut n = 0;
            while n < (1 << (EXTRA_DBITS[code] - 7)) {
                dist_code[256 + dist] = code as u8;
                dist += 1;
                n += 1;
            }
            code += 1;
        }

        let mut bl_count = [0u16; MAX_BITS + 1];
        let mut static_ltree = [Node { fc: 0, dl: 0 }; L_CODES + 2];
        let mut n = 0;
        while n < L_CODES + 2 {
            let len = if n <= 143 {
                8
            } else if n <= 255 {
                9
            } else if n <= 279 {
                7
            } else {
                8
            };
            static_ltree[n].dl = len;
            bl_count[len as usize] += 1;
            n += 1;
        }
        gen_codes(&mut static_ltree, L_CODES + 1, &bl_count);

        let mut static_dtree = [Node { fc: 0, dl: 0 }; D_CODES];
        n = 0;
        while n < D_CODES {
            static_dtree[n].dl = 5;
            static_dtree[n].fc = bi_reverse(n as u32, 5) as u16;
            n += 1;
        }

        Self {
            length_code,
            dist_code,
            base_length,
            base_dist,
            static_ltree,
            static_dtree,
        }
    }

    /// The distance code of a distance less one (zlib's `d_code`).
    pub(crate) const fn d_code(&self, dist: u32) -> usize {
        if dist < 256 {
            self.dist_code[dist as usize] as usize
        } else {
            self.dist_code[256 + (dist >> 7) as usize] as usize
        }
    }
}

/// The first `len` bits of `code`, reversed (`len` from 1 to 15).
pub(crate) const fn bi_reverse(mut code: u32, mut len: u32) -> u32 {
    let mut res = 0;
    loop {
        res |= code & 1;
        code >>= 1;
        res <<= 1;
        len -= 1;
        if len == 0 {
            return res >> 1;
        }
    }
}

/// Gives each node of `tree` up to `max_code` with a code length its code, from the count of
/// codes of each length (canonical Huffman codes, bit-reversed for sending LSB first).
#[expect(
    clippy::cast_possible_truncation,
    reason = "a code of at most 15 bits fits 16 bits, as zlib's `ush` holds it"
)]
pub(crate) const fn gen_codes(tree: &mut [Node], max_code: usize, bl_count: &[u16; MAX_BITS + 1]) {
    let mut next_code = [0u16; MAX_BITS + 1];
    let mut code = 0u32;
    let mut bits = 1;
    while bits <= MAX_BITS {
        code = (code + bl_count[bits - 1] as u32) << 1;
        next_code[bits] = code as u16;
        bits += 1;
    }
    let mut n = 0;
    while n <= max_code {
        let len = tree[n].dl as usize;
        if len != 0 {
            tree[n].fc = bi_reverse(next_code[len] as u32, len as u32) as u16;
            next_code[len] = next_code[len].wrapping_add(1);
        }
        n += 1;
    }
}
