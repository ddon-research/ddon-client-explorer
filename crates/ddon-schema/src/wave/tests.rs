use super::{Chunk, Wave};
use crate::core::{FieldTable, Resource};
use crate::{Error, Layout};
use rstest::rstest;

fn chunk(id: [u8; 4], length: usize) -> Chunk {
    Chunk {
        id,
        data: (1..=7).cycle().take(length).collect(),
    }
}

/// The client's shape: `fmt `, `data` and `smpl` inside the RIFF size, `tIME` and `ver.` after.
fn client() -> Wave {
    Wave {
        chunks: vec![
            chunk(*b"fmt ", 50),
            chunk(*b"data", 70),
            chunk(*b"smpl", 60),
        ],
        trailer: vec![chunk(*b"tIME", 8), chunk(*b"ver.", 4)],
    }
}

#[rstest]
#[case::no_chunk(Wave { chunks: vec![], trailer: vec![] })]
#[case::one_chunk(Wave { chunks: vec![chunk(*b"data", 2)], trailer: vec![] })]
#[case::an_odd_chunk_and_its_pad(Wave { chunks: vec![chunk(*b"data", 3), chunk(*b"fact", 4)], trailer: vec![] })]
#[case::the_clients_shape(client())]
#[case::an_odd_trailer(Wave { chunks: vec![], trailer: vec![chunk(*b"ver.", 1)] })]
fn a_wave_round_trips_in_both_layouts(#[case] wave: Wave) {
    let pc = wave.write(Layout::Pc).expect("writes");
    for layout in Layout::ALL {
        let read = Wave::read(&pc, layout).expect("reads");
        assert_eq!(read, wave, "{layout}");
        assert_eq!(read.write(layout), Ok(pc.clone()), "{layout}");
    }
}

#[test]
fn the_riff_size_leaves_the_trailer_out() {
    let bytes = client().write(Layout::Pc).expect("writes");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    let size = u32::from_le_bytes(bytes[4..8].try_into().expect("four bytes"));
    assert_eq!(size, 4 + 58 + 78 + 68);
    assert_eq!(bytes.len(), 8 + 208 + 16 + 12);
    assert_eq!(
        client().chunk(*b"data").map(|chunk| chunk.data.len()),
        Some(70)
    );
    assert_eq!(client().chunk(*b"LIST"), None);
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn odd() -> Vec<u8> {
    let wave = Wave {
        chunks: vec![chunk(*b"data", 3)],
        trailer: vec![],
    };
    wave.write(Layout::Pc).expect("writes")
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "the RIFF tag", at: 0 })]
#[case::not_riff(
    |mut bytes: Vec<u8>| { bytes[0] = b'X'; bytes },
    Error::Unexpected { what: "the RIFF tag", at: 0, found: 0x4646_4958, expected: 0x4646_4952 }
)]
#[case::not_wave(
    |mut bytes: Vec<u8>| { bytes[8] = b'A'; bytes },
    Error::Unexpected { what: "the form type", at: 8, found: 0x4556_4141, expected: 0x4556_4157 }
)]
#[case::a_riff_size_past_the_file(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 100); bytes },
    Error::Invalid { what: "the RIFF size", why: "it does not end within the file, after the form type" }
)]
#[case::a_riff_size_inside_a_chunk(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 8); bytes },
    Error::Unexpected { what: "a chunk's end", at: 24, found: 24, expected: 16 }
)]
#[case::a_pad_byte_not_zero(
    |mut bytes: Vec<u8>| { bytes[23] = 1; bytes },
    Error::NonZero { what: "a chunk's pad byte", at: 23 }
)]
#[case::a_short_trailer(
    |mut bytes: Vec<u8>| { bytes.extend_from_slice(b"ver."); bytes },
    Error::Truncated { what: "a chunk size", at: 28 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    assert_eq!(Wave::read(&spoil(odd()), Layout::Pc), Err(expected));
}

#[test]
fn a_wave_exports_to_json_and_back() {
    let wave = client();
    let json = serde_json::to_string(&wave).expect("serializes");
    assert_eq!(serde_json::from_str::<Wave>(&json).expect("and back"), wave);
    assert_eq!(Wave::field_table(Layout::Pc).len(), 6);
}
