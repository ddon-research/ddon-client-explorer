//! The 64-bit id a shader request hashes to, which a package's `SHADER_TABLE` entries hold
//! (`sShader2::calcShaderID`).
//!
//! The request is a list of 32-bit words: each input layout handle of the four vertex streams
//! that is not 0, its index bits cleared and the stream's slot in them (`handle & 0xFFFFF000 |
//! slot`), then the render targets' encodings, then, for each stage function of the pass
//! (vertex, hull, domain, geometry, pixel, compute) that is present, the words
//! `sShader2::addShaderCRC` appends for it from the request's shader states. The id's high half
//! is CRC-32 with the reflected polynomial `0xEDB88320`, initial value `0xFFFFFFFF` and no final
//! inversion, over each word's bytes from the most significant; its low half is 32-bit FNV-1
//! (multiply, then xor) from the offset basis `0x811C9DC5` over each word xored with
//! `0x14DA14DA`, from the least significant byte.

/// A shader request's words before the stage functions': its input layouts and its render
/// targets' encodings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestHead {
    /// The four vertex streams' input-layout handles, 0 for none.
    pub layouts: [u32; 4],
    /// `encode_targets`.
    pub encode_targets: u32,
}

impl RequestHead {
    /// The head's words: each present layout's handle with its slot, then the encodings.
    pub fn words(&self) -> Vec<u32> {
        let mut words: Vec<u32> = (0u32..)
            .zip(self.layouts)
            .filter(|(_, handle)| *handle != 0)
            .map(|(slot, handle)| handle & 0xffff_f000 | slot)
            .collect();
        words.push(self.encode_targets);
        words
    }
}

/// The FNV-1 prime.
const FNV_PRIME: u32 = 16_777_619;
/// The FNV-1 offset basis.
const FNV_BASIS: u32 = 0x811c_9dc5;
/// What each word is xored with before the low half's hash.
const LOW_SALT: u32 = 0x14da_14da;

/// The id of a request whose words are `words`: the CRC-32 in the high half, the FNV-1 hash
/// in the low half.
pub fn shader_id(words: &[u32]) -> u64 {
    let crc = crc::Crc::<u32>::new(&crc::CRC_32_JAMCRC);
    let mut digest = crc.digest();
    for word in words {
        digest.update(&word.to_be_bytes());
    }
    let high = digest.finalize();
    // FNV-1 has no crate of its own beside FNV-1a, which xors before it multiplies.
    let low = words.iter().fold(FNV_BASIS, |hash, word| {
        (word ^ LOW_SALT)
            .to_le_bytes()
            .iter()
            .fold(hash, |hash, byte| {
                hash.wrapping_mul(FNV_PRIME) ^ u32::from(*byte)
            })
    });
    u64::from(high) << 32 | u64::from(low)
}
