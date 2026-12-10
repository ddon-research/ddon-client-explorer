//! GF(2) CRC-32 linearity tables and inline 32-bit FNV-1 helpers matching
//! `sShader2::calcShaderID`.

/// Reflected CRC-32 polynomial (`0xEDB88320`).
const POLY: u32 = 0xedb8_8320;
/// FNV-1 prime.
const FNV_PRIME: u32 = 16_777_619;
/// FNV-1 offset basis.
pub(super) const FNV_BASIS: u32 = 0x811c_9dc5;
/// Per-word XOR mask applied before the low half's FNV-1 bytes.
const LOW_SALT: u32 = 0x14da_14da;
/// Number of suffix word distances with precomputed 4x256 byte-lookup carry tables.
const PRECOMPUTED_DISTANCES: usize = 64;

/// Precomputed CRC-32 register tables for advancing a register across words and zero-word gaps.
pub(super) struct CrcGf2 {
    byte_table: [u32; 256],
    carry_tables: Vec<[[u32; 256]; 4]>,
}

impl CrcGf2 {
    /// Builds the reflected CRC-32 byte table and `A_dist` lookup tables for `0..64` zero words.
    pub(super) fn new() -> Self {
        let mut byte_table = [0u32; 256];
        for (i, slot) in byte_table.iter_mut().enumerate() {
            let Ok(mut c) = u32::try_from(i) else {
                continue;
            };
            for _ in 0..8 {
                c = if c & 1 != 0 { POLY ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        let mut carry_tables = Vec::with_capacity(PRECOMPUTED_DISTANCES);
        let mut current = [[0u32; 256]; 4];
        for (byte_idx, col) in current.iter_mut().enumerate() {
            let shift = byte_idx * 8;
            for (val, slot) in col.iter_mut().enumerate() {
                if let Ok(v) = u32::try_from(val) {
                    *slot = v << shift;
                }
            }
        }
        carry_tables.push(current);
        for _ in 1..PRECOMPUTED_DISTANCES {
            let mut next = [[0u32; 256]; 4];
            for (byte_idx, col) in next.iter_mut().enumerate() {
                for (val, slot) in col.iter_mut().enumerate() {
                    *slot = step_word(&byte_table, current[byte_idx][val], 0);
                }
            }
            carry_tables.push(next);
            current = next;
        }
        Self {
            byte_table,
            carry_tables,
        }
    }

    /// Runs the uninverted CRC-32 register from `init` over `words` (each big-endian).
    #[inline]
    pub(super) fn run(&self, mut reg: u32, words: &[u32]) -> u32 {
        for &word in words {
            reg = step_word(&self.byte_table, reg, word);
        }
        reg
    }

    /// Computes `A_dist(reg)`: the register `reg` carried through `dist` zero words.
    #[inline]
    pub(super) fn carry_zeros(&self, reg: u32, dist: usize) -> u32 {
        if let Some(table) = self.carry_tables.get(dist) {
            let b0 = usize::from(u8::try_from(reg & 0xff).unwrap_or(0));
            let b1 = usize::from(u8::try_from((reg >> 8) & 0xff).unwrap_or(0));
            let b2 = usize::from(u8::try_from((reg >> 16) & 0xff).unwrap_or(0));
            let b3 = usize::from(u8::try_from((reg >> 24) & 0xff).unwrap_or(0));
            return table[0][b0] ^ table[1][b1] ^ table[2][b2] ^ table[3][b3];
        }
        let mut r = reg;
        for _ in 0..dist {
            r = step_word(&self.byte_table, r, 0);
        }
        r
    }
}

#[inline]
fn step_word(table: &[u32; 256], mut reg: u32, word: u32) -> u32 {
    for byte in word.to_be_bytes() {
        let idx = usize::from(u8::try_from((reg ^ u32::from(byte)) & 0xff).unwrap_or(0));
        reg = table[idx] ^ (reg >> 8);
    }
    reg
}

/// Continues 32-bit FNV-1 over `words` starting from `hash`.
#[inline]
pub(super) fn fnv1_continue(mut hash: u32, words: &[u32]) -> u32 {
    for &word in words {
        for byte in (word ^ LOW_SALT).to_le_bytes() {
            hash = hash.wrapping_mul(FNV_PRIME) ^ u32::from(byte);
        }
    }
    hash
}
