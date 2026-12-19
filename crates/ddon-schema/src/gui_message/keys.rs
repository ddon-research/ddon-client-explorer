//! The keys' derived fields: each name's `hashA`, `hashB` and bucket, `isSameHashDiffName`,
//! and the chains that link a bucket's keys from its hash table node.
//!
//! A name's hashes are jamcrc (CRC-32 without its final inversion) over the name twice
//! (`hashA`) and three times (`hashB`), and its bucket is jamcrc over the name once, masked to
//! the table's 256 buckets. The lookup starts at the name's bucket and follows the links; a
//! key is flagged `isSameHashDiffName` when another key of its bucket has both its hashes
//! under a different name, so the lookup must compare the names too.
//!
//! A document may leave each derived field out: the writer then computes it, chaining each
//! bucket by inserting entries `0..mIndexNum` in order before the first chain entry where
//! `new.hashA < cur.hashA || new.hashB < cur.hashB`. A field the document gives is checked: a
//! hash or flag must be the name's, and given links must chain every key into its own bucket
//! exactly once, in whatever order they give.

use super::{HashNode, Index, IndexEntry, MAX_HASH};
use crate::Error;
use crate::core::{Bits, JAMCRC, Ps4Zeros, SignedWord, Word, derived, pack_bits};
use rustc_hash::{FxBuildHasher, FxHashMap};

/// The keys as the file holds them: their `INDEX` records and the hash table's nodes.
pub(super) struct Keys {
    pub(super) entries: Vec<IndexEntry>,
    pub(super) table: Vec<HashNode>,
}

/// What a key's name gives: its hashes and its bucket.
#[derive(Clone, Copy)]
struct Hashes {
    a: u32,
    b: u32,
    bucket: usize,
}

impl Hashes {
    fn of(name: &[u8]) -> Self {
        let mut digest = JAMCRC.digest();
        digest.update(name);
        let once = digest.clone().finalize();
        digest.update(name);
        let a = digest.clone().finalize();
        digest.update(name);
        let b = digest.finalize();
        Self {
            a,
            b,
            bucket: usize::try_from(once).unwrap_or_default() % MAX_HASH,
        }
    }
}

/// `index`'s key, as a refusal names it.
fn key(index: &Index) -> String {
    format!("the key {}", String::from_utf8_lossy(index.name.as_bytes()))
}

/// A refusal naming `index`'s key and the field that disagrees.
fn refuse(index: &Index, field: &'static str, why: String) -> Error {
    Error::Field {
        record: key(index),
        field,
        why,
    }
}

/// A given value checked against the one the name gives, or that one where none is given.
fn checked<T: PartialEq + std::fmt::Debug>(
    index: &Index,
    field: &'static str,
    given: Option<T>,
    computed: T,
) -> Result<T, Error> {
    derived(|| key(index), field, given, computed)
}

/// A link or node naming `entry`: 0 for none, -1 for entry 0.
fn link_to(entry: Option<usize>) -> i64 {
    match entry {
        None => 0,
        Some(0) => -1,
        Some(entry) => i64::try_from(entry).unwrap_or(i64::MAX),
    }
}

/// The entry a link or node names among `count` keys; `None` for none, refused past them.
fn entry_of(link: i64, count: usize) -> Result<Option<usize>, Error> {
    let entry = match link {
        0 => return Ok(None),
        -1 => 0,
        link => usize::try_from(link).unwrap_or(usize::MAX),
    };
    if entry < count {
        Ok(Some(entry))
    } else {
        Err(Error::Invalid {
            what: "a link or hash table node",
            why: "it names an entry past the keys",
        })
    }
}

/// Each key's `INDEX` and the hash table: the derived fields computed where `indices` and
/// `hash_table` leave them out, and checked where they give them; each key's message must be
/// one of the package's `messages`.
pub(super) fn keys(
    indices: &[Index],
    hash_table: Option<&[HashNode]>,
    messages: usize,
) -> Result<Keys, Error> {
    let hashes: Vec<Hashes> = indices
        .iter()
        .map(|index| Hashes::of(index.name.as_bytes()))
        .collect();
    // `Some(name)` records the sole name seen so far; `None` marks a distinct-name collision.
    let mut names = FxHashMap::<(usize, u32, u32), Option<&[u8]>>::with_capacity_and_hasher(
        indices.len(),
        FxBuildHasher,
    );
    for (index, hash) in indices.iter().zip(&hashes) {
        let name = index.name.as_bytes();
        names
            .entry((hash.bucket, hash.a, hash.b))
            .and_modify(|seen| {
                if seen.is_some_and(|prev| prev != name) {
                    *seen = None;
                }
            })
            .or_insert(Some(name));
    }
    let mut offset = 0u64;
    let mut entries = Vec::with_capacity(indices.len());
    for (index, hash) in indices.iter().zip(&hashes) {
        if usize::try_from(index.index).is_ok_and(|at| at >= messages) {
            return Err(refuse(
                index,
                "index",
                format!("is {}, past the package's {messages} messages", index.index),
            ));
        }
        let hash_a = checked(index, "hashA", index.hash_a, hash.a)?;
        let hash_b = checked(index, "hashB", index.hash_b, hash.b)?;
        let same = matches!(names.get(&(hash.bucket, hash.a, hash.b)), Some(None));
        let same = checked(
            index,
            "isSameHashDiffName",
            index.same_hash_different_name,
            same,
        )?;
        let bits = pack_bits(&[
            Bits {
                name: "INDEX::index",
                value: index.index,
                width: 31,
            },
            Bits {
                name: "INDEX::isSameHashDiffName",
                value: same.into(),
                width: 1,
            },
        ])?;
        entries.push(IndexEntry {
            bits,
            hash_a,
            hash_b,
            padding: Ps4Zeros,
            offset: Word(offset),
            link: SignedWord(0),
        });
        offset += u64::try_from(index.name.as_bytes().len()).unwrap_or(u64::MAX) + 1;
    }
    let chains = links(indices, &hashes, hash_table)?;
    for (entry, link) in entries.iter_mut().zip(chains.links) {
        entry.link = SignedWord(link);
    }
    Ok(Keys {
        entries,
        table: chains.table,
    })
}

/// The chains: each key's link and each bucket's node.
struct Chains {
    links: Vec<i64>,
    table: Vec<HashNode>,
}

/// The chains as given, checked, or computed when the hash table and every link are left out.
fn links(
    indices: &[Index],
    hashes: &[Hashes],
    hash_table: Option<&[HashNode]>,
) -> Result<Chains, Error> {
    let given: Option<Vec<i64>> = indices.iter().map(|index| index.link).collect();
    match (hash_table, given) {
        (None, _) if indices.iter().all(|index| index.link.is_none()) => Ok(compute_chains(hashes)),
        (Some(table), Some(links)) => check_chains(indices, hashes, table, links),
        _ => Err(Error::Invalid {
            what: "the hash table and the links",
            why: "they are given together or left out together",
        }),
    }
}

/// Each bucket's keys chained by entry-order insertion: walk from the bucket's head while
/// `new.hash_a >= cur.hash_a && new.hash_b >= cur.hash_b` and insert before `cur`.
fn compute_chains(hashes: &[Hashes]) -> Chains {
    let mut heads: Vec<Option<usize>> = vec![None; MAX_HASH];
    let mut next_entry: Vec<Option<usize>> = vec![None; hashes.len()];
    let mut links = vec![0; hashes.len()];
    for entry in 0..hashes.len() {
        let bucket = hashes[entry].bucket;
        let mut prev: Option<usize> = None;
        let mut cur = heads[bucket];
        while let Some(cur_idx) = cur {
            if hashes[entry].a >= hashes[cur_idx].a && hashes[entry].b >= hashes[cur_idx].b {
                prev = Some(cur_idx);
                cur = next_entry[cur_idx];
            } else {
                break;
            }
        }
        next_entry[entry] = cur;
        links[entry] = link_to(cur);
        match prev {
            None => heads[bucket] = Some(entry),
            Some(prev_idx) => {
                next_entry[prev_idx] = Some(entry);
                links[prev_idx] = link_to(Some(entry));
            }
        }
    }
    let table = if hashes.is_empty() {
        vec![]
    } else {
        heads
            .into_iter()
            .map(|head| HashNode {
                offset: SignedWord(link_to(head)),
            })
            .collect()
    };
    Chains { links, table }
}

/// The given chains, refused unless each bucket's chain holds its own keys and every key once.
fn check_chains(
    indices: &[Index],
    hashes: &[Hashes],
    table: &[HashNode],
    links: Vec<i64>,
) -> Result<Chains, Error> {
    let expected = if indices.is_empty() { 0 } else { MAX_HASH };
    if table.len() != expected {
        return Err(Error::Invalid {
            what: "the hash table",
            why: "it has 256 nodes when there is a key and none otherwise",
        });
    }
    let mut reached = vec![false; indices.len()];
    for (bucket, node) in table.iter().enumerate() {
        let mut next = entry_of(node.offset.0, indices.len())?;
        while let Some(entry) = next {
            let index = &indices[entry];
            if reached[entry] {
                return Err(refuse(
                    index,
                    "linkOffst",
                    "is reached twice through the links".to_owned(),
                ));
            }
            if hashes[entry].bucket != bucket {
                return Err(refuse(
                    index,
                    "linkOffst",
                    format!(
                        "chains it in bucket {bucket}, not the bucket {} its name gives",
                        hashes[entry].bucket
                    ),
                ));
            }
            reached[entry] = true;
            next = entry_of(links[entry], indices.len())?;
        }
    }
    if let Some(entry) = reached.iter().position(|reached| !reached) {
        return Err(refuse(
            &indices[entry],
            "linkOffst",
            "leaves it out of its bucket's chain".to_owned(),
        ));
    }
    Ok(Chains {
        links,
        table: table.to_vec(),
    })
}
