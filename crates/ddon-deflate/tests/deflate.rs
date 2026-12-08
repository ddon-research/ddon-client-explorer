//! `deflate_raw_level6` writes zlib 1.3.1's level-6 raw deflate stream for each input class:
//! each row holds the stream's length and SHA-256 as zlib writes it.

use rstest::rstest;
use sha2::{Digest, Sha256};

/// A deterministic xorshift32 byte stream: noise no match shortens.
fn xorshift(seed: u32, n: usize) -> Vec<u8> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x.to_le_bytes()[0]
        })
        .collect()
}

const TEXT: &[u8] = b"the quick brown fox jumps over the lazy dog. ";

/// `src` repeated to `len` bytes.
fn repeated(src: &[u8], len: usize) -> Vec<u8> {
    src.iter().copied().cycle().take(len).collect()
}

/// Zeros, text and noise in turns of 96 bytes: matches near and far with literals between.
fn mixed(seed: u32, n: usize) -> Vec<u8> {
    let noise = xorshift(seed, n);
    (0..n)
        .map(|i| match (i / 96) % 3 {
            0 => 0,
            1 => TEXT[i % TEXT.len()],
            _ => noise[i],
        })
        .collect()
}

/// Bytes from a four-letter alphabet: many short matches, far ones among them.
fn small_alphabet(seed: u32, n: usize) -> Vec<u8> {
    xorshift(seed, n)
        .into_iter()
        .map(|b| b"ACGT"[usize::from(b & 3)])
        .collect()
}

/// Bytes with a geometric skew, so the literal codes outgrow 15 bits and are limited.
fn skewed(n: usize) -> Vec<u8> {
    let mut x: u32 = 0x9E37_79B9;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            u8::try_from(x.trailing_ones()).unwrap_or(u8::MAX)
        })
        .collect()
}

/// The bytes 0 to 255 over and over: matches 256 back.
fn ramp(n: usize) -> Vec<u8> {
    (0..=u8::MAX).cycle().take(n).collect()
}

#[rstest]
#[case::empty(
    Vec::new(),
    2,
    "9b4fb24edd6d1d8830e272398263cdbf026b97392cc35387b991dc0248a628f9"
)]
#[case::one_byte(vec![0x5a], 3, "084bce4a566f55175390a0e0e17c48cf12395924c59061341c744e3f77c4350d")]
#[case::two_bytes(vec![1, 2], 4, "c361e58c8d410b1097c5202b41327d513869d1e62c0d5b3f4f8bc64a18498fa2")]
#[case::shortest_match(vec![7, 7, 7], 5, "9a2e907ab9c9ad081a4bd6d368756999b571762a151a8ab28d84bfebcd3b9b82")]
#[case::longest_match(vec![0; 258], 6, "62e6de3c069bae19b9fd840f7685c6a3bf6afd32b9cd1504b425089253db4a6f")]
#[case::zeros_4096(vec![0; 4096], 20, "a9cab773fb06f82a0b1ac10192252d8e7e560bbe4cc6512840b09b60ce188edd")]
#[case::zeros_19584(vec![0; 19584], 35, "670663d4f4233093bad26d416bbc52dc3e907ebb21d138ada042bfddf5cd0117")]
#[case::run_past_the_window(vec![0xff; 65536], 78, "277f259c95a047956fa15ff8137f62e1e3e6269c12ae64f22f976d3f48ad8be7")]
#[case::ramp_4096(
    ramp(4096),
    309,
    "fc631b9d4f2e81803571041ff7fd35280811147e08cee8164b27621e3470663e"
)]
#[case::text_2448(
    repeated(TEXT, 2448),
    67,
    "0eff2a460f0e5a952566dd00098d6c0e748e968eaed150e66825dfbc2710720f"
)]
#[case::text_8192(
    repeated(TEXT, 8192),
    88,
    "2437fcd4241939f8fa3aec3848b7616ecf2499c0b6ebb30ac9d9b8e00ff48746"
)]
#[case::text_1mib(repeated(TEXT, 1 << 20), 3112, "faf4d0836e69ceefba16a6e2a603d1bf19fcb5815998b92dd09d9e2da9f47003")]
#[case::mixed_4096(
    mixed(1, 4096),
    1543,
    "02529ec0740014050d0058307c0916f6c50cebdad3bd1c20e3db84b353f4f775"
)]
#[case::noise_stored(
    xorshift(0x1234_5678, 4096),
    4101,
    "f25ba3acd99617841ec3586c2402df845e19886004a0fa870b19b0db685b700b"
)]
#[case::noise_stored_two_blocks(
    xorshift(0x9E37_79B9, 20000),
    20010,
    "4597eea1991f71178397f1a9dd01d2ce817f7675ecc2a6cb1abb588cd86ee6d9"
)]
#[case::noise_4mib(xorshift(0x0bad_cafe, 4 << 20), 4_195_584, "78000d6bf327f6371335084519d28f199c1a01a463958facaa9530e10e7524b4")]
#[case::lengths_limited(
    skewed(40000),
    13013,
    "678f813f8b5bb4c41b8a308ec8c5c5e7ad2f13b8e3f49fcf39909da912fdfe67"
)]
#[case::window_less_one(
    mixed(2, 32767),
    11580,
    "d2b3e20f5e1b1d028d44388e8f5a6c44966f661f19050e382ad978d21a3f0a57"
)]
#[case::window(
    mixed(3, 32768),
    11573,
    "a5552fc6842c4c7f48f1d9782731a43a777fb5f46015af514aae954f3ea8678e"
)]
#[case::window_plus_one(
    mixed(4, 32769),
    11580,
    "228bd2b89cddf6a580233c9562eb918557f329ea192d1d5020acb5173498812a"
)]
#[case::two_windows_less_one(
    mixed(5, 65535),
    23119,
    "f1df4f46d23e18ec0d6b3161f48ab2708dfea299aef8a62775e062eab9b52f5b"
)]
#[case::two_windows(
    mixed(6, 65536),
    23111,
    "928d666e5b502a3f0bbb459b864b45ef796e0463d5e3b53d2135cd47643c4c28"
)]
#[case::two_windows_plus_one(
    mixed(7, 65537),
    23115,
    "0fe1fc65204cd635e0762d62a3a6b28917f79d2337025c996f5dbd1aa1eb26ea"
)]
#[case::mixed_1mib(mixed(8, 1 << 20), 368_901, "9bb8a9dd673cd7dc43cb768ab245952bad4191d28739719d384f33d4ff08391e")]
#[case::far_short_matches(
    small_alphabet(9, 65537),
    19553,
    "c944bac681bae9e6ca4f21d76ab66bfd713cec6e9638638ba7f7780c41649b8a"
)]
#[case::far_short_matches_1mib(small_alphabet(10, 1 << 20), 306_957, "e5ea768092f14f2ae5d241c901ceaf7a28690b9f62a432f99448d3284a3f6b01")]
fn writes_zlib_level6(#[case] input: Vec<u8>, #[case] len: usize, #[case] sha256: &str) {
    let raw = ddon_deflate::deflate_raw_level6(&input);
    assert_eq!(raw.len(), len);
    assert_eq!(
        base16ct::lower::encode_string(&Sha256::digest(&raw)),
        sha256
    );
}

#[test]
fn reused_deflater_matches_fresh_across_sizes() {
    let cases = [
        xorshift(0x1234_5678, 128 * 1024),
        repeated(TEXT, 1 << 20),
        Vec::new(),
        vec![0x5a],
        vec![0; 258],
        mixed(8, 70_000),
        small_alphabet(9, 65_537),
        ramp(4096),
        skewed(40_000),
        xorshift(0x9E37_79B9, 20_000),
    ];
    let mut deflater = ddon_deflate::Deflater::new();
    let mut buf = Vec::new();
    for input in &cases {
        let fresh = ddon_deflate::deflate_raw_level6(input);
        let reused = deflater.deflate_raw_level6(input);
        assert_eq!(reused, fresh);

        buf.clear();
        buf.extend_from_slice(&[0x78, 0x9c]);
        deflater.append_raw_level6(input, &mut buf);
        assert_eq!(&buf[..2], &[0x78, 0x9c]);
        assert_eq!(&buf[2..], &fresh[..]);
    }
}
