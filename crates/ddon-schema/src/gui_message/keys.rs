//! The keys' derived fields: each name's `hashA`, `hashB` and bucket, `isSameHashDiffName`,
//! and the chains that link a bucket's keys from its hash table node.
//!
//! A name's hashes are jamcrc (CRC-32 without its final inversion) over the name twice
//! (`hashA`) and three times (`hashB`), and its bucket is jamcrc over the name once, masked to
//! the table's 256 buckets. The lookup starts at the name's bucket and follows the links; a
//! key is flagged `isSameHashDiffName` when another key of its bucket has both its hashes
//! under a different name, so the lookup must compare the names too.
//!
//! A document may leave each derived field out: the writer then computes it, a bucket's chain
//! holding its keys by ascending `hashA`, then by their place in the index array. A field the
//! document gives is checked: a hash or flag must be the name's, and given links must chain
//! every key into its own bucket exactly once, in whatever order they give.

use super::{HashNode, Index, IndexEntry, MAX_HASH};
use crate::Error;
use crate::core::{Bits, Ps4Zeros, SignedWord, Word, pack_bits};
use std::collections::{BTreeMap, BTreeSet};

/// jamcrc: CRC-32 with its final inversion left out.
const JAMCRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_JAMCRC);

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
        let repeated = |times: usize| {
            let mut digest = JAMCRC.digest();
            for _ in 0..times {
                digest.update(name);
            }
            digest.finalize()
        };
        Self {
            a: repeated(2),
            b: repeated(3),
            bucket: usize::try_from(repeated(1)).unwrap_or_default() % MAX_HASH,
        }
    }
}

/// A refusal naming `index`'s key and the field that disagrees.
fn refuse(index: &Index, field: &'static str, why: String) -> Error {
    Error::Key {
        key: String::from_utf8_lossy(index.name.as_bytes()).into_owned(),
        field,
        why,
    }
}

/// A given value checked against the computed one, or the computed one where none is given.
fn checked<T: PartialEq + std::fmt::Debug>(
    index: &Index,
    field: &'static str,
    given: Option<T>,
    computed: T,
) -> Result<T, Error> {
    match given {
        Some(given) if given != computed => Err(refuse(
            index,
            field,
            format!("is {given:?}, not the {computed:?} its name gives"),
        )),
        _ => Ok(computed),
    }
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
    let mut names = BTreeMap::<(usize, u32, u32), BTreeSet<&[u8]>>::new();
    for (index, hash) in indices.iter().zip(&hashes) {
        names
            .entry((hash.bucket, hash.a, hash.b))
            .or_default()
            .insert(index.name.as_bytes());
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
        let same = names
            .get(&(hash.bucket, hash.a, hash.b))
            .is_some_and(|names| names.len() > 1);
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

/// Each bucket's keys chained by ascending `hashA`, then by their place.
fn compute_chains(hashes: &[Hashes]) -> Chains {
    let mut order: Vec<usize> = (0..hashes.len()).collect();
    order.sort_by_key(|&entry| (hashes[entry].a, entry));
    let mut heads = vec![None; MAX_HASH];
    let mut links = vec![0; hashes.len()];
    for &entry in order.iter().rev() {
        let head = &mut heads[hashes[entry].bucket];
        links[entry] = link_to(*head);
        *head = Some(entry);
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
