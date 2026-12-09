//! A block's symbols, their frequencies, and the block written as stored, static or dynamic,
//! whichever is shortest (`trees.c`'s `_tr_tally`, `_tr_flush_block`, `compress_block`,
//! `send_tree` and the bit buffer).

use crate::huffman::{BIT_LENGTH_TREE, DISTANCE_TREE, LITERAL_TREE, TreeBuilder};
use crate::tables::{
    BL_CODES, BL_ORDER, CODES, D_CODES, END_BLOCK, EXTRA_DBITS, EXTRA_LBITS, HEAP_SIZE, L_CODES,
    LITERALS, Node, REP_3_6, REPZ_3_10, REPZ_11_138,
};

/// The symbols one block holds at most, less one (`lit_bufsize - 1` at memory level 8).
const SYMBOLS_PER_BLOCK: usize = (1 << 14) - 1;

/// Whether a block is the stream's last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockEnd {
    /// More blocks follow.
    More,
    /// The last block: its header says so and the stream ends on a byte boundary.
    Last,
}

/// The output and the bits not yet written to it, LSB first.
struct BitWriter {
    out: Vec<u8>,
    bi_buf: u16,
    bi_valid: u32,
}

impl BitWriter {
    fn put_short(&mut self, w: u16) {
        self.out.extend_from_slice(&w.to_le_bytes());
    }

    /// Writes the `length` low bits of `value` (`length` from 1 to 16).
    #[expect(
        clippy::cast_possible_truncation,
        reason = "zlib's 16-bit bit buffer keeps the low 16 bits of the shifted value"
    )]
    fn send_bits(&mut self, value: u32, length: u32) {
        let value = u32::from(value as u16);
        if self.bi_valid > 16 - length {
            self.bi_buf |= (value << self.bi_valid) as u16;
            self.put_short(self.bi_buf);
            self.bi_buf = (value >> (16 - self.bi_valid)) as u16;
            self.bi_valid = self.bi_valid + length - 16;
        } else {
            self.bi_buf |= (value << self.bi_valid) as u16;
            self.bi_valid += length;
        }
    }

    fn send_code(&mut self, code: usize, tree: &[Node]) {
        self.send_bits(u32::from(tree[code].fc), u32::from(tree[code].dl));
    }

    /// Writes the bits held and aligns the output on a byte.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the low byte of the bit buffer"
    )]
    fn windup(&mut self) {
        if self.bi_valid > 8 {
            self.put_short(self.bi_buf);
        } else if self.bi_valid > 0 {
            self.out.push(self.bi_buf as u8);
        }
        self.bi_buf = 0;
        self.bi_valid = 0;
    }
}

/// A run of equal code lengths as `send_tree` codes it.
enum Run {
    /// `count` lengths `len` sent one by one.
    Plain { len: usize, count: usize },
    /// `count` lengths `len` (not zero) sent as the length, unless it repeats `prev_len`, and
    /// repeats of it.
    Repeat {
        len: usize,
        count: usize,
        prev_len: Option<usize>,
    },
    /// 3 to 10 zero lengths.
    ZerosShort { count: usize },
    /// 11 to 138 zero lengths.
    ZerosLong { count: usize },
}

/// The runs of the code lengths of `tree` up to `max_code`.
fn runs(tree: &[Node], max_code: usize) -> Vec<Run> {
    let mut out = Vec::new();
    let mut prev_len: Option<usize> = None;
    let mut next_len = usize::from(tree[0].dl);
    let mut count = 0;
    let (mut max_count, mut min_count) = if next_len == 0 { (138, 3) } else { (7, 4) };
    for n in 0..=max_code {
        let len = next_len;
        // The guard past the last code: a length no code has.
        next_len = if n < max_code {
            usize::from(tree[n + 1].dl)
        } else {
            0xffff
        };
        count += 1;
        if count < max_count && len == next_len {
            continue;
        }
        out.push(if count < min_count {
            Run::Plain { len, count }
        } else if len != 0 {
            Run::Repeat {
                len,
                count,
                prev_len,
            }
        } else if count <= 10 {
            Run::ZerosShort { count }
        } else {
            Run::ZerosLong { count }
        });
        count = 0;
        prev_len = Some(len);
        (max_count, min_count) = if next_len == 0 {
            (138, 3)
        } else if len == next_len {
            (6, 3)
        } else {
            (7, 4)
        };
    }
    out
}

/// The current block: its symbols, the trees' frequencies, and the stream written so far.
pub(crate) struct BlockWriter {
    dyn_ltree: [Node; HEAP_SIZE],
    dyn_dtree: [Node; 2 * D_CODES + 1],
    bl_tree: [Node; 2 * BL_CODES + 1],
    builder: TreeBuilder,
    /// Three bytes a symbol: the distance (zero for a literal) little-endian, then the literal
    /// or the match length less three.
    sym_buf: Vec<u8>,
    bits: BitWriter,
}

impl BlockWriter {
    pub(crate) fn new() -> Self {
        let mut writer = Self {
            dyn_ltree: [Node::default(); HEAP_SIZE],
            dyn_dtree: [Node::default(); 2 * D_CODES + 1],
            bl_tree: [Node::default(); 2 * BL_CODES + 1],
            builder: TreeBuilder::new(),
            sym_buf: Vec::with_capacity(SYMBOLS_PER_BLOCK * 3),
            bits: BitWriter {
                out: Vec::new(),
                bi_buf: 0,
                bi_valid: 0,
            },
        };
        writer.init_block();
        writer
    }

    /// Resets the block state and bit buffer for another input, keeping allocated buffers.
    pub(crate) fn reset(&mut self) {
        self.init_block();
        self.bits.bi_buf = 0;
        self.bits.bi_valid = 0;
        self.bits.out.clear();
    }

    /// Exchanges the output buffer with `out`.
    pub(crate) fn swap_output(&mut self, out: &mut Vec<u8>) {
        std::mem::swap(&mut self.bits.out, out);
    }

    fn init_block(&mut self) {
        for node in &mut self.dyn_ltree[..L_CODES] {
            node.fc = 0;
        }
        for node in &mut self.dyn_dtree[..D_CODES] {
            node.fc = 0;
        }
        for node in &mut self.bl_tree[..BL_CODES] {
            node.fc = 0;
        }
        self.dyn_ltree[END_BLOCK].fc = 1;
        self.builder.opt_len = 0;
        self.builder.static_len = 0;
        self.sym_buf.clear();
    }

    fn is_full(&self) -> bool {
        self.sym_buf.len() == SYMBOLS_PER_BLOCK * 3
    }

    /// Adds a literal byte; true when the block is full.
    pub(crate) fn tally_lit(&mut self, c: u8) -> bool {
        self.sym_buf.extend_from_slice(&[0, 0, c]);
        self.dyn_ltree[usize::from(c)].fc += 1;
        self.is_full()
    }

    /// Adds a match `distance` back of length `length` plus three; true when the block is
    /// full.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "zlib's tally keeps a 16-bit distance and an 8-bit length"
    )]
    pub(crate) fn tally_dist(&mut self, distance: u32, length: u32) -> bool {
        let len = length as u8;
        let dist = distance as u16;
        let [low, high] = dist.to_le_bytes();
        self.sym_buf.extend_from_slice(&[low, high, len]);
        let dist = u32::from(dist.wrapping_sub(1));
        self.dyn_ltree[usize::from(CODES.length_code[usize::from(len)]) + LITERALS + 1].fc += 1;
        self.dyn_dtree[CODES.d_code(dist)].fc += 1;
        self.is_full()
    }

    /// Writes the block: `stored` is its input when the window still holds all of it.
    pub(crate) fn flush_block(&mut self, stored: Option<&[u8]>, end: BlockEnd) {
        let l_max_code = self.builder.build_tree(&mut self.dyn_ltree, &LITERAL_TREE);
        let d_max_code = self.builder.build_tree(&mut self.dyn_dtree, &DISTANCE_TREE);
        let max_blindex = self.build_bl_tree(l_max_code, d_max_code);

        let mut opt_lenb = self.builder.opt_len.wrapping_add(3 + 7) >> 3;
        let static_lenb = self.builder.static_len.wrapping_add(3 + 7) >> 3;
        if static_lenb <= opt_lenb {
            opt_lenb = static_lenb;
        }
        let last = u32::from(end == BlockEnd::Last);
        match stored {
            Some(buf) if buf.len() as u64 + 4 <= opt_lenb => self.stored_block(buf, last),
            _ if static_lenb == opt_lenb => {
                self.bits.send_bits(last + 2, 3);
                self.compress_block(&CODES.static_ltree, &CODES.static_dtree);
            }
            _ => {
                self.bits.send_bits(last + 4, 3);
                self.send_all_trees(l_max_code + 1, d_max_code + 1, max_blindex + 1);
                let (ltree, dtree) = (self.dyn_ltree, self.dyn_dtree);
                self.compress_block(&ltree, &dtree);
            }
        }
        self.init_block();
        if end == BlockEnd::Last {
            self.bits.windup();
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "a stored block's length is below 64 KiB, as the window holds it"
    )]
    fn stored_block(&mut self, buf: &[u8], last: u32) {
        self.bits.send_bits(last, 3);
        self.bits.windup();
        let len = buf.len() as u16;
        self.bits.put_short(len);
        self.bits.put_short(!len);
        self.bits.out.extend_from_slice(buf);
    }

    /// Builds the bit-length tree over the other two trees' code lengths; returns the index
    /// in [`BL_ORDER`] of the last bit-length code to send.
    fn build_bl_tree(&mut self, l_max_code: usize, d_max_code: usize) -> usize {
        for (tree, max_code) in [
            (&self.dyn_ltree[..], l_max_code),
            (&self.dyn_dtree[..], d_max_code),
        ] {
            for run in runs(tree, max_code) {
                let bl = &mut self.bl_tree;
                match run {
                    Run::Plain { len, count } => {
                        bl[len].fc = bl[len].fc.wrapping_add(node_count(count));
                    }
                    Run::Repeat { len, prev_len, .. } => {
                        if prev_len != Some(len) {
                            bl[len].fc += 1;
                        }
                        bl[REP_3_6].fc += 1;
                    }
                    Run::ZerosShort { .. } => bl[REPZ_3_10].fc += 1,
                    Run::ZerosLong { .. } => bl[REPZ_11_138].fc += 1,
                }
            }
        }
        self.builder.build_tree(&mut self.bl_tree, &BIT_LENGTH_TREE);
        let mut max_blindex = BL_CODES - 1;
        while max_blindex >= 3 && self.bl_tree[usize::from(BL_ORDER[max_blindex])].dl == 0 {
            max_blindex -= 1;
        }
        let tree_bits = 3 * (max_blindex as u64 + 1) + 5 + 5 + 4;
        self.builder.opt_len = self.builder.opt_len.wrapping_add(tree_bits);
        max_blindex
    }

    fn send_all_trees(&mut self, lcodes: usize, dcodes: usize, blcodes: usize) {
        self.bits.send_bits(small(lcodes - 257), 5);
        self.bits.send_bits(small(dcodes - 1), 5);
        self.bits.send_bits(small(blcodes - 4), 4);
        for &code in &BL_ORDER[..blcodes] {
            self.bits
                .send_bits(u32::from(self.bl_tree[usize::from(code)].dl), 3);
        }
        let (ltree, dtree) = (self.dyn_ltree, self.dyn_dtree);
        self.send_tree(&ltree, lcodes - 1);
        self.send_tree(&dtree, dcodes - 1);
    }

    fn send_tree(&mut self, tree: &[Node], max_code: usize) {
        let bl = self.bl_tree;
        for run in runs(tree, max_code) {
            match run {
                Run::Plain { len, count } => {
                    for _ in 0..count {
                        self.bits.send_code(len, &bl);
                    }
                }
                Run::Repeat {
                    len,
                    mut count,
                    prev_len,
                } => {
                    if prev_len != Some(len) {
                        self.bits.send_code(len, &bl);
                        count -= 1;
                    }
                    self.bits.send_code(REP_3_6, &bl);
                    self.bits.send_bits(small(count - 3), 2);
                }
                Run::ZerosShort { count } => {
                    self.bits.send_code(REPZ_3_10, &bl);
                    self.bits.send_bits(small(count - 3), 3);
                }
                Run::ZerosLong { count } => {
                    self.bits.send_code(REPZ_11_138, &bl);
                    self.bits.send_bits(small(count - 11), 7);
                }
            }
        }
    }

    fn compress_block(&mut self, ltree: &[Node], dtree: &[Node]) {
        for sym in self.sym_buf.as_chunks::<3>().0 {
            let dist = u32::from(u16::from_le_bytes([sym[0], sym[1]]));
            let lc = usize::from(sym[2]);
            if dist == 0 {
                self.bits.send_code(lc, ltree);
                continue;
            }
            let code = usize::from(CODES.length_code[lc]);
            self.bits.send_code(code + LITERALS + 1, ltree);
            let extra = u32::from(EXTRA_LBITS[code]);
            if extra != 0 {
                self.bits
                    .send_bits(small(lc) - CODES.base_length[code], extra);
            }
            let dist = dist - 1;
            let code = CODES.d_code(dist);
            self.bits.send_code(code, dtree);
            let extra = u32::from(EXTRA_DBITS[code]);
            if extra != 0 {
                self.bits.send_bits(dist - CODES.base_dist[code], extra);
            }
        }
        self.bits.send_code(END_BLOCK, ltree);
    }
}

/// A count or code below 2^16 as the bit writer and the frequencies take it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the counts and codes passed are below 2^16"
)]
const fn small(value: usize) -> u32 {
    value as u32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a run counts at most 138 lengths"
)]
const fn node_count(value: usize) -> u16 {
    value as u16
}
