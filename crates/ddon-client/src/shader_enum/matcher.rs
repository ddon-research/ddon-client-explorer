//! Package head/table index and length-indexed CRC-32 membership structures
//! (`PlayoutBloom` 16 MiB Bloom filter and `UnfilteredBitset` 512 MiB bitset).

use super::EnumError;
use super::crc_gf2::{CrcGf2, FNV_BASIS, fnv1_continue};
use crate::shader_package::key::RequestHead;
use crate::shader_package::{Package, Shader as PackageShader};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::OnceLock;

/// Number of `encode_targets` values per input-layout set (`0..64`).
const ENCODE_TARGETS: u32 = 64;
/// Number of bits in the `16 MiB` Bloom filter (`2^27`).
const BLOOM_BITS: usize = 1 << 27;
/// Number of `u64` words in the `16 MiB` Bloom filter.
const BLOOM_WORDS: usize = BLOOM_BITS / 64;
/// Bitmask for `27`-bit Bloom indices.
const BLOOM_MASK: u64 = (BLOOM_BITS as u64) - 1;
/// Number of `u64` words in the `512 MiB` exact bitset (`2^32` bits).
pub(super) const BITSET_WORDS: usize = 1 << 26;
/// Preallocated lazy `OnceLock` slots for `PlayoutBloom` suffix lengths.
const MAX_CACHED_LENGTHS: usize = 128;

/// Precomputed request head entry (`layouts` + `encode_targets`).
pub(super) struct HeadInfo {
    pub(super) head: RequestHead,
    pub(super) words: Vec<u32>,
    pub(super) crc_reg: u32,
    pub(super) fnv: u32,
}

/// Precomputed valid shader table entry paired with its `playout` group.
pub(super) struct TableEntry {
    pub(super) id: u64,
    pub(super) high32: u32,
    pub(super) low32: u32,
    pub(super) shader_index: usize,
    pub(super) layout_group: Option<usize>,
}

/// Indexed heads and valid table entries of a [`Package`].
pub(super) struct PackageIndex {
    pub(super) heads: Vec<HeadInfo>,
    pub(super) table: Vec<TableEntry>,
    pub(super) heads_by_group: Vec<Vec<usize>>,
}

impl PackageIndex {
    /// Builds the package head and table index.
    pub(super) fn build(package: &Package, crc: &CrcGf2) -> Result<Self, EnumError> {
        let layout_sets: Vec<[u32; 4]> = package
            .inputs
            .iter()
            .map(|input| input.layouts)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let group_of: BTreeMap<[u32; 4], usize> = layout_sets
            .iter()
            .enumerate()
            .map(|(gi, &layouts)| (layouts, gi))
            .collect();

        let (heads, heads_by_group) = build_heads(&layout_sets, crc);
        let table = build_table(package, &group_of);

        let max_entries = usize::from(u16::MAX) + 1;
        if heads.len() > max_entries || table.len() > max_entries {
            return Err(EnumError::TableTooLarge {
                heads: heads.len(),
                entries: table.len(),
            });
        }
        Ok(Self {
            heads,
            table,
            heads_by_group,
        })
    }
}

fn build_heads(layout_sets: &[[u32; 4]], crc: &CrcGf2) -> (Vec<HeadInfo>, Vec<Vec<usize>>) {
    let mut heads =
        Vec::with_capacity(layout_sets.len() * usize::try_from(ENCODE_TARGETS).unwrap_or(64));
    let mut heads_by_group = vec![Vec::new(); layout_sets.len()];
    for (gi, &layouts) in layout_sets.iter().enumerate() {
        for et in 0..ENCODE_TARGETS {
            let head = RequestHead {
                layouts,
                encode_targets: et,
            };
            let words = head.words();
            let crc_reg = crc.run(0xffff_ffff, &words);
            let fnv = fnv1_continue(FNV_BASIS, &words);
            let hi = heads.len();
            heads.push(HeadInfo {
                head,
                words,
                crc_reg,
                fnv,
            });
            heads_by_group[gi].push(hi);
        }
    }
    (heads, heads_by_group)
}

fn build_table(package: &Package, group_of: &BTreeMap<[u32; 4], usize>) -> Vec<TableEntry> {
    let mut seen_ids = HashSet::with_capacity(package.tables.len());
    let mut table = Vec::new();
    for entry in &package.tables {
        if entry.id == 0 || !seen_ids.insert(entry.id) {
            continue;
        }
        let Ok(shader) = package.shader(entry.id) else {
            continue;
        };
        let Some(shader_index) = shader_index_of(package, shader, entry.index) else {
            continue;
        };
        let layout_group = usize::try_from(shader.playout.0)
            .ok()
            .and_then(|idx| package.inputs.get(idx))
            .and_then(|input| group_of.get(&input.layouts).copied());
        let high32 = u32::try_from(entry.id >> 32).unwrap_or(0);
        let low32 = u32::try_from(entry.id & 0xffff_ffff).unwrap_or(0);
        table.push(TableEntry {
            id: entry.id,
            high32,
            low32,
            shader_index,
            layout_group,
        });
    }
    table
}

fn shader_index_of(package: &Package, shader: &PackageShader, hint: u32) -> Option<usize> {
    if let Ok(index) = usize::try_from(hint)
        && package
            .shaders
            .get(index)
            .is_some_and(|candidate| std::ptr::eq(candidate, shader))
    {
        return Some(index);
    }
    package
        .shaders
        .iter()
        .position(|candidate| std::ptr::eq(candidate, shader))
}

/// Sorted `D_n` pairs (`(crc0 << 32) | (head_idx << 16) | table_idx`) with a Bloom filter.
pub(super) struct BloomLengthTable {
    dn: Vec<u64>,
    bloom: Vec<u64>,
}

/// Sorted `D_n` pairs paired with a borrowed `512 MiB` exact bitset slice.
pub(super) struct BitsetLengthView<'a> {
    dn: Vec<u64>,
    bitset: &'a [u64],
}

/// Thread-safe lazy cache of `playout`-filtered `BloomLengthTable`s by suffix length `n`.
pub(super) struct BloomCache {
    slots: Vec<OnceLock<BloomLengthTable>>,
}

impl BloomCache {
    pub(super) fn new() -> Self {
        let mut slots = Vec::with_capacity(MAX_CACHED_LENGTHS);
        for _ in 0..MAX_CACHED_LENGTHS {
            slots.push(OnceLock::new());
        }
        Self { slots }
    }

    /// Returns the `BloomLengthTable` for suffix length `n`, building it once on first demand.
    #[inline]
    pub(super) fn get_or_build(
        &self,
        len: usize,
        pkg: &PackageIndex,
        crc: &CrcGf2,
    ) -> Option<&BloomLengthTable> {
        let slot = self.slots.get(len)?;
        Some(slot.get_or_init(|| BloomLengthTable::build_playout(pkg, crc, len)))
    }
}

impl BloomLengthTable {
    /// Builds `D_n` paired only with `head.layouts == table[t].playout` plus a `16 MiB` Bloom.
    pub(super) fn build_playout(pkg: &PackageIndex, crc: &CrcGf2, suffix_len: usize) -> Self {
        let head_carries: Vec<u32> = pkg
            .heads
            .iter()
            .map(|h| crc.carry_zeros(h.crc_reg, suffix_len))
            .collect();
        let mut dn = Vec::with_capacity(pkg.table.len() * 64);
        let mut bloom = vec![0u64; BLOOM_WORDS];

        for (ti, entry) in pkg.table.iter().enumerate() {
            let Some(group) = entry.layout_group else {
                continue;
            };
            let t_u64 = u64::try_from(ti).unwrap_or(0);
            for &hi in &pkg.heads_by_group[group] {
                let crc0 = head_carries[hi] ^ entry.high32;
                bloom_insert(&mut bloom, crc0);
                let h_u64 = u64::try_from(hi).unwrap_or(0);
                dn.push((u64::from(crc0) << 32) | (h_u64 << 16) | t_u64);
            }
        }
        dn.sort_unstable();
        Self { dn, bloom }
    }

    #[inline]
    pub(super) fn may_contain(&self, crc0: u32) -> bool {
        bloom_contains(&self.bloom, crc0)
    }

    #[cold]
    pub(super) fn lookup(&self, crc0: u32) -> &[u64] {
        lookup_dn_slice(&self.dn, crc0)
    }
}

impl<'a> BitsetLengthView<'a> {
    /// Populates `bitset` (`2^32` bits) and returns sorted unfiltered `D_n`.
    pub(super) fn build(
        pkg: &PackageIndex,
        crc: &CrcGf2,
        suffix_len: usize,
        bitset: &'a mut [u64],
    ) -> Self {
        bitset.fill(0);
        let head_carries: Vec<u32> = pkg
            .heads
            .iter()
            .map(|h| crc.carry_zeros(h.crc_reg, suffix_len))
            .collect();
        let mut dn = Vec::with_capacity(pkg.heads.len() * pkg.table.len());
        for (hi, &carry) in head_carries.iter().enumerate() {
            let h_u64 = u64::try_from(hi).unwrap_or(0);
            for (ti, entry) in pkg.table.iter().enumerate() {
                let crc0 = carry ^ entry.high32;
                let word_idx = usize::try_from(crc0 >> 6).unwrap_or(0);
                bitset[word_idx] |= 1u64 << (crc0 & 63);
                let t_u64 = u64::try_from(ti).unwrap_or(0);
                dn.push((u64::from(crc0) << 32) | (h_u64 << 16) | t_u64);
            }
        }
        dn.sort_unstable();
        Self { dn, bitset }
    }

    #[inline]
    pub(super) fn contains(&self, crc0: u32) -> bool {
        let word_idx = usize::try_from(crc0 >> 6).unwrap_or(0);
        (self.bitset[word_idx] >> (crc0 & 63)) & 1 != 0
    }

    #[cold]
    pub(super) fn lookup(&self, crc0: u32) -> &[u64] {
        lookup_dn_slice(&self.dn, crc0)
    }
}

/// Abstract length matcher passed into the hot texture loop.
pub(super) trait LengthMatcher: Sync {
    fn contains_crc(&self, crc0: u32) -> bool;
    fn lookup_dn(&self, crc0: u32) -> &[u64];
}

impl LengthMatcher for BloomLengthTable {
    #[inline]
    fn contains_crc(&self, crc0: u32) -> bool {
        self.may_contain(crc0)
    }

    #[inline]
    fn lookup_dn(&self, crc0: u32) -> &[u64] {
        self.lookup(crc0)
    }
}

impl LengthMatcher for BitsetLengthView<'_> {
    #[inline]
    fn contains_crc(&self, crc0: u32) -> bool {
        self.contains(crc0)
    }

    #[inline]
    fn lookup_dn(&self, crc0: u32) -> &[u64] {
        self.lookup(crc0)
    }
}

#[inline]
fn lookup_dn_slice(dn: &[u64], crc0: u32) -> &[u64] {
    let key = u64::from(crc0) << 32;
    let lo = dn.partition_point(|&entry| entry < key);
    let mut hi = lo;
    while hi < dn.len() && (dn[hi] >> 32) == u64::from(crc0) {
        hi += 1;
    }
    &dn[lo..hi]
}

#[inline]
fn bloom_idx(shifted: u64) -> usize {
    usize::try_from(shifted & BLOOM_MASK).unwrap_or(0)
}

#[inline]
fn set_bit(words: &mut [u64], bit: usize) {
    words[bit >> 6] |= 1u64 << (bit & 63);
}

#[inline]
fn test_bit(words: &[u64], bit: usize) -> bool {
    (words[bit >> 6] >> (bit & 63)) & 1 != 0
}

#[inline]
fn bloom_insert(words: &mut [u64], crc0: u32) {
    let z1 = u64::from(crc0.wrapping_add(0x9e37_79b9)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    set_bit(words, bloom_idx(z1 >> 37));
    let z2 = (z1 ^ (z1 >> 30)).wrapping_mul(0x94d0_49bb_1331_11eb);
    set_bit(words, bloom_idx(z2 >> 37));
    set_bit(words, bloom_idx(z2 >> 10));
    let z3 = (z2 ^ (z2 >> 27)).wrapping_mul(0x2545_f491_4f6c_dd1d);
    set_bit(words, bloom_idx(z3 >> 37));
}

#[inline]
fn bloom_contains(words: &[u64], crc0: u32) -> bool {
    let z1 = u64::from(crc0.wrapping_add(0x9e37_79b9)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    if !test_bit(words, bloom_idx(z1 >> 37)) {
        return false;
    }
    let z2 = (z1 ^ (z1 >> 30)).wrapping_mul(0x94d0_49bb_1331_11eb);
    if !test_bit(words, bloom_idx(z2 >> 37)) {
        return false;
    }
    if !test_bit(words, bloom_idx(z2 >> 10)) {
        return false;
    }
    let z3 = (z2 ^ (z2 >> 27)).wrapping_mul(0x2545_f491_4f6c_dd1d);
    test_bit(words, bloom_idx(z3 >> 37))
}
