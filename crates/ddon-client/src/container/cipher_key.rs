//! The PC client's public ARCC key, which the client asks its host for through
//! `mpGetCipherKey`. It is public, and still never printed or logged.

/// The key's 55 bytes: the text the host copies into `rArchive::CIPHER_KEY` (`u8 key[56]`),
/// without the terminating NUL, deciphers every entry table of the PC client.
pub(super) const PC_KEY: &[u8; 55] = b"ABB(DF2I8[{Y-oS_CCMy(@<}qR}WYX11M)w[5V.~CbjwM5q<F1Iab+-";
