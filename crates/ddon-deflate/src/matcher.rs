//! The sliding window, its hash chains and level 6's lazy match search (`deflate.c`'s
//! `fill_window`, `longest_match` and `deflate_slow`).

use crate::block::{BlockEnd, BlockWriter};
use crate::tables::{MAX_MATCH, MIN_MATCH};

/// The window: 32 KiB, held twice over so it slides by half.
const WSIZE: u32 = 1 << 15;
const WMASK: u32 = WSIZE - 1;
const WINDOW_SIZE: u32 = 2 * WSIZE;
/// The hash of three bytes: 15 bits, five per byte (memory level 8).
const HASH_SIZE: u32 = 1 << 15;
const HASH_MASK: u32 = HASH_SIZE - 1;
const HASH_SHIFT: u32 = 5;

const MIN_MATCH_U32: u32 = length(MIN_MATCH);
const MAX_MATCH_U32: u32 = length(MAX_MATCH);
/// The lookahead a match search needs: the longest match and the string after it.
const MIN_LOOKAHEAD: u32 = MAX_MATCH_U32 + MIN_MATCH_U32 + 1;
/// The farthest back a match starts.
const MAX_DIST: u32 = WSIZE - MIN_LOOKAHEAD;

/// Level 6: a match this long cuts the chain search to a quarter.
const GOOD_MATCH: u32 = 8;
/// Level 6: no lazy search after a match this long.
const MAX_LAZY_MATCH: u32 = 16;
/// Level 6: a match this long ends the search.
const NICE_MATCH: u32 = 128;
/// Level 6: the most chain links searched.
const MAX_CHAIN: u32 = 128;
/// A match of three bytes farther back than this is dropped.
const TOO_FAR: u32 = 4096;

/// The compressor's reusable workspace across inputs.
///
/// zlib's `insert` stays zero when one call takes the whole input, so the window is hashed
/// from its first string and nothing is inserted ahead of it.
pub(crate) struct Deflater {
    window: Vec<u8>,
    /// The previous string with each window position's hash, by position in the 32 KiB.
    prev: Vec<u16>,
    /// The latest string with each hash.
    head: Vec<u16>,
    /// The hash of the three bytes at the string being inserted.
    ins_h: u32,
    strstart: u32,
    /// Where the current block's input starts in the window; negative once the window slid
    /// past it.
    block_start: i64,
    lookahead: u32,
    match_length: u32,
    prev_length: u32,
    prev_match: u32,
    match_start: u32,
    /// Whether the string before `strstart` waits as a literal or the start of a match.
    match_available: bool,
    /// High-water mark of bytes written into `window` in the current or last run.
    dirty_window: usize,
    /// Whether the workspace has been used and needs resetting before the next input.
    dirty_chains: bool,
    block: BlockWriter,
}

impl Deflater {
    pub(crate) fn new() -> Self {
        Self {
            window: vec![0; WINDOW_SIZE as usize],
            prev: vec![0; WSIZE as usize],
            head: vec![0; HASH_SIZE as usize],
            ins_h: 0,
            strstart: 0,
            block_start: 0,
            lookahead: 0,
            match_length: MIN_MATCH_U32 - 1,
            prev_length: MIN_MATCH_U32 - 1,
            prev_match: 0,
            match_start: 0,
            match_available: false,
            dirty_window: 0,
            dirty_chains: false,
            block: BlockWriter::new(),
        }
    }

    fn reset(&mut self) {
        self.window[..self.dirty_window].fill(0);
        self.prev[..self.dirty_window.min(WSIZE as usize)].fill(0);
        self.head.fill(0);
        self.ins_h = 0;
        self.strstart = 0;
        self.block_start = 0;
        self.lookahead = 0;
        self.match_length = MIN_MATCH_U32 - 1;
        self.prev_length = MIN_MATCH_U32 - 1;
        self.prev_match = 0;
        self.match_start = 0;
        self.match_available = false;
        self.dirty_window = 0;
        self.block.reset();
    }

    /// Compresses `input` and appends the stream to `out` (`deflate_slow` with `Z_FINISH`).
    pub(crate) fn compress_into(&mut self, mut input: &[u8], out: &mut Vec<u8>) {
        if self.dirty_chains {
            self.reset();
        }
        self.dirty_chains = true;
        self.block.swap_output(out);
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window(&mut input);
                if self.lookahead == 0 {
                    break;
                }
            }
            self.step();
        }
        if self.match_available {
            let c = self.window[self.strstart as usize - 1];
            self.block.tally_lit(c);
            self.match_available = false;
        }
        self.flush_block(BlockEnd::Last);
        self.block.swap_output(out);
    }

    /// Inserts the string at `strstart`, searches its match, and emits the previous match,
    /// a literal, or nothing yet.
    fn step(&mut self) {
        let hash_head = if self.lookahead >= MIN_MATCH_U32 {
            self.insert_string(self.strstart)
        } else {
            0
        };
        self.prev_length = self.match_length;
        self.prev_match = self.match_start;
        self.match_length = MIN_MATCH_U32 - 1;

        if hash_head != 0
            && self.prev_length < MAX_LAZY_MATCH
            && self.strstart - hash_head <= MAX_DIST
        {
            self.match_length = self.longest_match(hash_head);
            if self.match_length == MIN_MATCH_U32
                && self.strstart.wrapping_sub(self.match_start) > TOO_FAR
            {
                self.match_length = MIN_MATCH_U32 - 1;
            }
        }

        if self.prev_length >= MIN_MATCH_U32 && self.match_length <= self.prev_length {
            self.emit_previous_match();
        } else if self.match_available {
            let c = self.window[self.strstart as usize - 1];
            if self.block.tally_lit(c) {
                self.flush_block(BlockEnd::More);
            }
            self.strstart += 1;
            self.lookahead -= 1;
        } else {
            self.match_available = true;
            self.strstart += 1;
            self.lookahead -= 1;
        }
    }

    /// Emits the match found at the previous position and hashes the strings it covers.
    fn emit_previous_match(&mut self) {
        let max_insert = self.strstart + self.lookahead - MIN_MATCH_U32;
        let full = self.block.tally_dist(
            self.strstart - 1 - self.prev_match,
            self.prev_length - MIN_MATCH_U32,
        );
        self.lookahead -= self.prev_length - 1;
        self.prev_length -= 2;
        loop {
            self.strstart += 1;
            if self.strstart <= max_insert {
                self.insert_string(self.strstart);
            }
            self.prev_length -= 1;
            if self.prev_length == 0 {
                break;
            }
        }
        self.match_available = false;
        self.match_length = MIN_MATCH_U32 - 1;
        self.strstart += 1;
        if full {
            self.flush_block(BlockEnd::More);
        }
    }

    /// Writes the current block, with its input when the window still holds all of it.
    fn flush_block(&mut self, end: BlockEnd) {
        let stored = usize::try_from(self.block_start)
            .ok()
            .map(|start| &self.window[start..self.strstart as usize]);
        self.block.flush_block(stored, end);
        self.block_start = i64::from(self.strstart);
    }

    /// Hashes the three bytes at `pos` into the chains; returns the previous string with the
    /// same hash, zero for none.
    fn insert_string(&mut self, pos: u32) -> u32 {
        self.ins_h = ((self.ins_h << HASH_SHIFT)
            ^ u32::from(self.window[(pos + MIN_MATCH_U32 - 1) as usize]))
            & HASH_MASK;
        let head = self.head[self.ins_h as usize];
        self.prev[(pos & WMASK) as usize] = head;
        self.head[self.ins_h as usize] = position(pos);
        u32::from(head)
    }

    /// Reads input into the window, sliding it down by half when the search nears its end.
    fn fill_window(&mut self, input: &mut &[u8]) {
        loop {
            let mut more = WINDOW_SIZE - self.lookahead - self.strstart;
            if self.strstart >= WSIZE + MAX_DIST {
                let kept = (WSIZE - more) as usize;
                let upper = WSIZE as usize;
                self.window.copy_within(upper..upper + kept, 0);
                self.dirty_window = WINDOW_SIZE as usize;
                self.match_start = self.match_start.wrapping_sub(WSIZE);
                self.strstart -= WSIZE;
                self.block_start -= i64::from(WSIZE);
                self.slide_hash();
                more += WSIZE;
            }
            if input.is_empty() {
                break;
            }
            let n = input.len().min(more as usize);
            let at = (self.strstart + self.lookahead) as usize;
            self.window[at..at + n].copy_from_slice(&input[..n]);
            self.dirty_window = self.dirty_window.max(at + n);
            *input = &input[n..];
            self.lookahead += length(n);

            if self.lookahead >= MIN_MATCH_U32 {
                let pos = self.strstart as usize;
                self.ins_h = u32::from(self.window[pos]);
                self.ins_h =
                    ((self.ins_h << HASH_SHIFT) ^ u32::from(self.window[pos + 1])) & HASH_MASK;
            }
            if self.lookahead >= MIN_LOOKAHEAD || input.is_empty() {
                break;
            }
        }
    }

    /// Moves the hash chains down with the window; a string that left it becomes none.
    fn slide_hash(&mut self) {
        for entry in self.head.iter_mut().chain(self.prev.iter_mut()) {
            *entry = entry.checked_sub(position(WSIZE)).unwrap_or(0);
        }
    }

    /// The longest match for the string at `strstart` along the chain from `cur_match`,
    /// longer than `prev_length`; sets `match_start` when it finds one. The result is at most
    /// the lookahead.
    fn longest_match(&mut self, mut cur_match: u32) -> u32 {
        let mut chain_length = if self.prev_length >= GOOD_MATCH {
            MAX_CHAIN >> 2
        } else {
            MAX_CHAIN
        };
        let scan = self.strstart as usize;
        let mut best_len = self.prev_length as usize;
        let nice_match = NICE_MATCH.min(self.lookahead) as usize;
        let limit = self.strstart.saturating_sub(MAX_DIST);
        let window = &self.window;
        let mut scan_end1 = window[scan + best_len - 1];
        let mut scan_end = window[scan + best_len];

        loop {
            let m = cur_match as usize;
            if window[m + best_len] == scan_end
                && window[m + best_len - 1] == scan_end1
                && window[m] == window[scan]
                && window[m + 1] == window[scan + 1]
            {
                let len = match_length(window, scan, m);
                if len > best_len {
                    self.match_start = cur_match;
                    best_len = len;
                    if len >= nice_match {
                        break;
                    }
                    scan_end1 = window[scan + best_len - 1];
                    scan_end = window[scan + best_len];
                }
            }
            cur_match = u32::from(self.prev[(cur_match & WMASK) as usize]);
            if cur_match <= limit {
                break;
            }
            chain_length -= 1;
            if chain_length == 0 {
                break;
            }
        }
        length(best_len).min(self.lookahead)
    }
}

/// How far the strings at `scan` and `m` agree, up to [`MAX_MATCH`], given that their first
/// three bytes do (the third by their equal hash).
fn match_length(window: &[u8], scan: usize, m: usize) -> usize {
    let a = &window[scan + 3..scan + MAX_MATCH];
    let b = &window[m + 3..m + MAX_MATCH];
    let (a_chunks, a_tail) = a.as_chunks::<8>();
    let (b_chunks, b_tail) = b.as_chunks::<8>();
    for (idx, (ac, bc)) in a_chunks.iter().zip(b_chunks).enumerate() {
        let diff = u64::from_le_bytes(*ac) ^ u64::from_le_bytes(*bc);
        if diff != 0 {
            let byte = usize::try_from(diff.trailing_zeros() >> 3).unwrap_or(0);
            return 3 + idx * 8 + byte;
        }
    }
    for (idx, (ab, bb)) in a_tail.iter().zip(b_tail).enumerate() {
        if ab != bb {
            return 3 + a_chunks.len() * 8 + idx;
        }
    }
    MAX_MATCH
}

/// A window position as a hash chain holds it (below 64 KiB).
#[expect(
    clippy::cast_possible_truncation,
    reason = "window positions are below 64 KiB, as zlib's 16-bit `Pos` holds them"
)]
const fn position(pos: u32) -> u16 {
    pos as u16
}

/// A length within the window (below 64 KiB).
#[expect(
    clippy::cast_possible_truncation,
    reason = "lengths within the window are below 64 KiB"
)]
const fn length(len: usize) -> u32 {
    len as u32
}
