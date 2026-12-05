//! Building one Huffman tree from its codes' frequencies, with code lengths limited to its
//! maximum (`trees.c`'s `build_tree`, `gen_bitlen` and `pqdownheap`), and the block's total
//! length in bits under the tree and under the static tree.

use crate::tables::{
    BL_CODES, CODES, D_CODES, EXTRA_BLBITS, EXTRA_DBITS, EXTRA_LBITS, HEAP_SIZE, L_CODES, LITERALS,
    MAX_BITS, MAX_BL_BITS, Node, gen_codes,
};

/// What one kind of tree is: its static counterpart, its codes' extra bits, how many codes it
/// has and its longest code (zlib's `static_tree_desc`).
pub(crate) struct TreeKind {
    /// The static tree, for a block's length under static codes; none for the bit-length tree.
    static_tree: Option<&'static [Node]>,
    /// The extra bits of the codes from `extra_base` on.
    extra_bits: &'static [u8],
    /// The first code with extra bits.
    extra_base: usize,
    /// The number of codes.
    elems: usize,
    /// The longest code.
    max_length: usize,
}

/// The literal and length tree.
pub(crate) static LITERAL_TREE: TreeKind = TreeKind {
    static_tree: Some(&CODES.static_ltree),
    extra_bits: &EXTRA_LBITS,
    extra_base: LITERALS + 1,
    elems: L_CODES,
    max_length: MAX_BITS,
};

/// The distance tree.
pub(crate) static DISTANCE_TREE: TreeKind = TreeKind {
    static_tree: Some(&CODES.static_dtree),
    extra_bits: &EXTRA_DBITS,
    extra_base: 0,
    elems: D_CODES,
    max_length: MAX_BITS,
};

/// The tree that sends the other two trees' code lengths.
pub(crate) static BIT_LENGTH_TREE: TreeKind = TreeKind {
    static_tree: None,
    extra_bits: &EXTRA_BLBITS,
    extra_base: 0,
    elems: BL_CODES,
    max_length: MAX_BL_BITS,
};

/// The heap and counts a tree is built with, and the current block's length in bits.
pub(crate) struct TreeBuilder {
    /// The heap of nodes by frequency from index 1; past `heap_max`, the nodes sorted by
    /// increasing frequency as they leave it.
    heap: [usize; HEAP_SIZE],
    heap_len: usize,
    heap_max: usize,
    /// Each subtree's depth, the tie breaker between equal frequencies.
    depth: [u8; HEAP_SIZE],
    /// The number of codes of each length.
    bl_count: [u16; MAX_BITS + 1],
    /// The block's length in bits under the trees built, their own lengths included once the
    /// bit-length tree is.
    pub(crate) opt_len: u64,
    /// The block's length in bits under the static trees.
    pub(crate) static_len: u64,
}

impl TreeBuilder {
    pub(crate) const fn new() -> Self {
        Self {
            heap: [0; HEAP_SIZE],
            heap_len: 0,
            heap_max: 0,
            depth: [0; HEAP_SIZE],
            bl_count: [0; MAX_BITS + 1],
            opt_len: 0,
            static_len: 0,
        }
    }

    /// Builds `tree` from the frequencies in its nodes' `fc`, leaving each code's length in
    /// `dl` and its code in `fc`, and adds the block's length under it to `opt_len` (and
    /// under the static tree to `static_len`). Returns the largest code with a frequency.
    pub(crate) fn build_tree(&mut self, tree: &mut [Node], kind: &TreeKind) -> usize {
        let max_code = self.fill_heap(tree, kind);
        let mut node = kind.elems;
        loop {
            let n = self.heap[1];
            self.heap[1] = self.heap[self.heap_len];
            self.heap_len -= 1;
            self.pqdownheap(tree, 1);
            let m = self.heap[1];

            self.heap_max -= 1;
            self.heap[self.heap_max] = n;
            self.heap_max -= 1;
            self.heap[self.heap_max] = m;

            tree[node].fc = tree[n].fc.wrapping_add(tree[m].fc);
            self.depth[node] = self.depth[n].max(self.depth[m]).wrapping_add(1);
            let parent = node_index(node);
            tree[n].dl = parent;
            tree[m].dl = parent;

            self.heap[1] = node;
            node += 1;
            self.pqdownheap(tree, 1);
            if self.heap_len < 2 {
                break;
            }
        }
        self.heap_max -= 1;
        self.heap[self.heap_max] = self.heap[1];

        self.gen_bitlen(tree, kind, max_code);
        gen_codes(tree, max_code, &self.bl_count);
        max_code
    }

    /// Puts every code with a frequency on the heap, and at least two: a block always sends
    /// one distance code and one bit even for a single code.
    fn fill_heap(&mut self, tree: &mut [Node], kind: &TreeKind) -> usize {
        self.heap_len = 0;
        self.heap_max = HEAP_SIZE;
        let mut max_code: Option<usize> = None;
        for (n, leaf) in tree.iter_mut().enumerate().take(kind.elems) {
            if leaf.fc == 0 {
                leaf.dl = 0;
            } else {
                self.heap_len += 1;
                self.heap[self.heap_len] = n;
                max_code = Some(n);
                self.depth[n] = 0;
            }
        }
        while self.heap_len < 2 {
            let node = match max_code {
                Some(code) if code >= 2 => 0,
                Some(code) => {
                    max_code = Some(code + 1);
                    code + 1
                }
                None => {
                    max_code = Some(0);
                    0
                }
            };
            self.heap_len += 1;
            self.heap[self.heap_len] = node;
            tree[node].fc = 1;
            self.depth[node] = 0;
            self.opt_len = self.opt_len.wrapping_sub(1);
            if let Some(stree) = kind.static_tree {
                self.static_len = self.static_len.wrapping_sub(u64::from(stree[node].dl));
            }
        }
        for n in (1..=self.heap_len / 2).rev() {
            self.pqdownheap(tree, n);
        }
        max_code.unwrap_or(0)
    }

    /// Whether node `n` sorts before node `m`: less frequent, or as frequent and no deeper.
    fn smaller(&self, tree: &[Node], n: usize, m: usize) -> bool {
        tree[n].fc < tree[m].fc || (tree[n].fc == tree[m].fc && self.depth[n] <= self.depth[m])
    }

    /// Moves the node at heap index `k` down until both its children sort after it.
    fn pqdownheap(&mut self, tree: &[Node], mut k: usize) {
        let v = self.heap[k];
        let mut j = k << 1;
        while j <= self.heap_len {
            if j < self.heap_len && self.smaller(tree, self.heap[j + 1], self.heap[j]) {
                j += 1;
            }
            if self.smaller(tree, v, self.heap[j]) {
                break;
            }
            self.heap[k] = self.heap[j];
            k = j;
            j <<= 1;
        }
        self.heap[k] = v;
    }

    /// Gives every node its code length from its depth, limited to the kind's longest code,
    /// and counts the block's length under the tree and the static tree.
    fn gen_bitlen(&mut self, tree: &mut [Node], kind: &TreeKind, max_code: usize) {
        self.bl_count = [0; MAX_BITS + 1];
        tree[self.heap[self.heap_max]].dl = 0;
        let mut overflow = 0i32;
        for h in self.heap_max + 1..HEAP_SIZE {
            let n = self.heap[h];
            let mut bits = usize::from(tree[usize::from(tree[n].dl)].dl) + 1;
            if bits > kind.max_length {
                bits = kind.max_length;
                overflow += 1;
            }
            tree[n].dl = node_index(bits);
            if n > max_code {
                continue;
            }
            self.bl_count[bits] += 1;
            let xbits = if n >= kind.extra_base {
                u64::from(kind.extra_bits[n - kind.extra_base])
            } else {
                0
            };
            let f = u64::from(tree[n].fc);
            self.opt_len = self.opt_len.wrapping_add(f * (bits as u64 + xbits));
            if let Some(stree) = kind.static_tree {
                let static_bits = u64::from(stree[n].dl) + xbits;
                self.static_len = self.static_len.wrapping_add(f * static_bits);
            }
        }
        if overflow != 0 {
            self.limit_lengths(tree, kind, max_code, overflow);
        }
    }

    /// Moves the codes longer than the kind's longest up the tree, then gives the leaves their
    /// new lengths by increasing frequency.
    fn limit_lengths(
        &mut self,
        tree: &mut [Node],
        kind: &TreeKind,
        max_code: usize,
        mut overflow: i32,
    ) {
        let max_length = kind.max_length;
        loop {
            let mut bits = max_length - 1;
            while self.bl_count[bits] == 0 {
                bits -= 1;
            }
            self.bl_count[bits] -= 1;
            self.bl_count[bits + 1] += 2;
            self.bl_count[max_length] -= 1;
            overflow -= 2;
            if overflow <= 0 {
                break;
            }
        }
        let mut h = HEAP_SIZE;
        for bits in (1..=max_length).rev() {
            let mut n = self.bl_count[bits];
            while n != 0 {
                h -= 1;
                let m = self.heap[h];
                if m > max_code {
                    continue;
                }
                if usize::from(tree[m].dl) != bits {
                    let delta = (bits as u64).wrapping_sub(u64::from(tree[m].dl));
                    let added = delta.wrapping_mul(u64::from(tree[m].fc));
                    self.opt_len = self.opt_len.wrapping_add(added);
                    tree[m].dl = node_index(bits);
                }
                n -= 1;
            }
        }
    }
}

/// A node index or code length as a tree node's 16-bit field holds it (both below
/// [`HEAP_SIZE`]).
#[expect(
    clippy::cast_possible_truncation,
    reason = "node indexes and code lengths are below HEAP_SIZE"
)]
const fn node_index(value: usize) -> u16 {
    value as u16
}
