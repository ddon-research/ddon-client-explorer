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

use crate::Error;
use crate::shader::{Effect, FUNCTION, Pass};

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

/// The bits of a handle or a state's `crc` above the object's index.
const ID_BITS: u32 = 0xffff_f000;
/// The bits of a handle or a state's `crc` that index the effect file's table.
const INDEX_BITS: u32 = 0xfff;
/// The deepest chain of functions a request follows.
const MAX_DEPTH: usize = 64;

/// The refusal of a state index past the effect file's table.
pub const STATE_PAST_THE_TABLE: Error = Error::Invalid {
    what: "a shader state",
    why: "its index is past the effect file's table",
};

/// The refusal of functions that depend on each other deeper than a request follows.
pub const DEPENDENCY_CYCLE: Error = Error::Invalid {
    what: "a function's dependencies",
    why: "they chain deeper than 64 functions",
};

/// A request's shader states: each object's `SHADER_STATE::crc`, by its index in the effect
/// file's table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct States {
    crcs: Vec<u32>,
}

impl States {
    /// Every function slot set to its own function and every other state 0: the `crc` of a
    /// function slot `rMaterial::load` sets to the function it is, its index alone.
    pub fn defaults(effect: &Effect) -> Self {
        let crcs = (0u32..)
            .zip(&effect.objects)
            .map(|(index, object)| match object {
                Some(object) if object.kind == FUNCTION => index,
                _ => 0,
            })
            .collect();
        Self { crcs }
    }

    /// The function slot `slot` set to the function `function`, both handles, by
    /// `rMaterial::load`'s rule: `((slot ^ function) & 0xFFFFF000) | function's index`, each
    /// handle's object found by its id.
    pub fn set_function(&mut self, effect: &Effect, slot: u32, function: u32) -> Result<(), Error> {
        let at = effect.object_index_by_handle(slot)?;
        let index = effect.object_index_by_handle(function)?;
        let index = u32::try_from(index).map_err(|_| STATE_PAST_THE_TABLE)?;
        self.set(at, ((slot ^ function) & ID_BITS) | index)
    }

    /// The state at `index` set to `crc`.
    pub fn set(&mut self, index: usize, crc: u32) -> Result<(), Error> {
        *self.crcs.get_mut(index).ok_or(STATE_PAST_THE_TABLE)? = crc;
        Ok(())
    }

    /// The `crc` of the state at `index`.
    pub fn crc(&self, index: usize) -> Result<u32, Error> {
        self.crcs.get(index).copied().ok_or(STATE_PAST_THE_TABLE)
    }
}

/// The words of a request for `pass` with `states` after `head`'s, as
/// `sShader2::calcShaderID` lists them: for each stage function the pass has, in
/// [`Pass::stages`]' order, its handle's object found by its id, then the words
/// `sShader2::addShaderCRC` appends for it.
///
/// `addShaderCRC` appends a handle's id bits when they are not 0, then follows the functions
/// among its object's `depends` through their states' `crc`s, then appends each other
/// dependency's state `crc` that is not 0.
pub fn request_words(
    effect: &Effect,
    pass: &Pass,
    states: &States,
    head: &RequestHead,
) -> Result<Vec<u32>, Error> {
    let mut words = head.words();
    for handle in pass.stages().into_iter().filter(|handle| *handle != 0) {
        let index = effect.object_index_by_handle(handle)?;
        let index = u32::try_from(index).map_err(|_| STATE_PAST_THE_TABLE)?;
        add_shader_crc(effect, handle & ID_BITS | index, states, &mut words, 0)?;
    }
    Ok(words)
}

/// `sShader2::addShaderCRC`: the words `handle` adds, `depth` functions down.
fn add_shader_crc(
    effect: &Effect,
    handle: u32,
    states: &States,
    words: &mut Vec<u32>,
    depth: usize,
) -> Result<(), Error> {
    if depth > MAX_DEPTH {
        return Err(DEPENDENCY_CYCLE);
    }
    if handle & ID_BITS != 0 {
        words.push(handle & ID_BITS);
    }
    let index = usize::try_from(handle & INDEX_BITS).map_err(|_| STATE_PAST_THE_TABLE)?;
    let Some(object) = effect
        .object(index)
        .filter(|object| object.kind == FUNCTION)
    else {
        return Ok(());
    };
    let is_function = |index: u16| {
        effect
            .object(usize::from(index))
            .is_some_and(|object| object.kind == FUNCTION)
    };
    let depends = object.function()?.depends;
    for function in depends.iter().copied().filter(|index| is_function(*index)) {
        let crc = states.crc(usize::from(function))?;
        add_shader_crc(effect, crc, states, words, depth + 1)?;
    }
    for other in depends.iter().copied().filter(|index| !is_function(*index)) {
        let crc = states.crc(usize::from(other))?;
        if crc != 0 {
            words.push(crc);
        }
    }
    Ok(())
}
