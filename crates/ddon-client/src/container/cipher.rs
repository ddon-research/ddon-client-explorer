//! The ARCC cipher: Blowfish in ECB mode, each 8-byte block's two 32-bit halves read as
//! little-endian words (`MtCipher::decryptBF`, `rArchive::CipherStream::read`; ddon-data-s2's
//! `archive.md`, "The algorithms"). `Blowfish<LE>` reads its words that way, so no byte swap is
//! needed. It covers the entry records and every entry's data.

use super::ContainerError;
use blowfish::Blowfish;
use blowfish::cipher::{Block, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use byteorder::LE;

/// The cipher's block size.
pub const BLOCK_SIZE: usize = 8;

/// Which way [`Cipher::apply`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// From the file's bytes to the plain ones.
    Decipher,
    /// From plain bytes to the file's.
    Encipher,
}

/// The PC client's archive cipher, keyed with its public key.
pub struct Cipher(Blowfish<LE>);

impl Cipher {
    /// The cipher under the PC client's key, taken as its 55 bytes (Blowfish takes 4 to 56).
    pub fn pc() -> Result<Self, ContainerError> {
        Blowfish::<LE>::new_from_slice(super::cipher_key::PC_KEY)
            .map(Self)
            .map_err(|_| ContainerError::KeyLength)
    }

    /// Runs `data` through the cipher in place, block by block. The client deciphers a tail
    /// under 8 bytes from a whole block it reads past the data; no PC entry has one, so such a
    /// tail is refused rather than guessed.
    pub fn apply(&self, data: &mut [u8], direction: Direction) -> Result<(), ContainerError> {
        let (blocks, tail) = data.as_chunks_mut::<BLOCK_SIZE>();
        if !tail.is_empty() {
            return Err(ContainerError::PartialBlock { len: data.len() });
        }
        for chunk in blocks {
            let mut block = Block::<Blowfish<LE>>::from(*chunk);
            match direction {
                Direction::Decipher => self.0.decrypt_block(&mut block),
                Direction::Encipher => self.0.encrypt_block(&mut block),
            }
            *chunk = block.into();
        }
        Ok(())
    }
}
