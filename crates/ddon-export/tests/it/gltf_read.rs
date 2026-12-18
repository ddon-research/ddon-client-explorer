//! GLB 2.0 container header and chunk validation tests for [`ddon_export::gltf_read`].

use ddon_export::gltf_read::{GlbError, split_glb_chunks};
use rstest::rstest;

const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

#[expect(clippy::expect_used, reason = "synthetic GLB fixture builder in tests")]
fn make_glb(declared_length: Option<u32>, chunks: &[(u32, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (kind, payload) in chunks {
        let len = u32::try_from(payload.len()).expect("chunk fits in u32");
        body.extend_from_slice(&len.to_le_bytes());
        body.extend_from_slice(&kind.to_le_bytes());
        body.extend_from_slice(payload);
    }
    let actual_total = u32::try_from(12 + body.len()).expect("glb fits in u32");
    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&declared_length.unwrap_or(actual_total).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

#[derive(Clone, Copy)]
enum GlbCase {
    ValidJsonAndBin,
    LengthMismatch,
    UnalignedChunk,
    BinBeforeJson,
    DuplicateJson,
    DuplicateBin,
}

#[rstest]
#[case::valid_padded_json_and_bin(GlbCase::ValidJsonAndBin)]
#[case::mismatched_declared_length(GlbCase::LengthMismatch)]
#[case::unaligned_chunk_length(GlbCase::UnalignedChunk)]
#[case::bin_before_json(GlbCase::BinBeforeJson)]
#[case::duplicate_json(GlbCase::DuplicateJson)]
#[case::duplicate_bin(GlbCase::DuplicateBin)]
fn split_glb_chunks_validates_container(#[case] case: GlbCase) {
    match case {
        GlbCase::ValidJsonAndBin => {
            let json = b"{\"asset\":{\"version\":\"2.0\"}} ";
            assert_eq!(json.len() % 4, 0);
            let bin = &[1u8, 2, 3, 4];
            let glb = make_glb(None, &[(CHUNK_JSON, json), (CHUNK_BIN, bin)]);
            let chunks = split_glb_chunks(&glb).expect("valid padded GLB");
            assert_eq!(chunks.json, json);
            assert_eq!(chunks.bin, Some(&bin[..]));
        }
        GlbCase::LengthMismatch => {
            let json = b"{}  ";
            let glb = make_glb(Some(20), &[(CHUNK_JSON, json)]);
            let err = split_glb_chunks(&glb).expect_err("declared length mismatch");
            assert!(
                matches!(
                    err,
                    GlbError::LengthMismatch {
                        declared: 20,
                        actual: 24
                    }
                ),
                "unexpected error: {err:?}"
            );
        }
        GlbCase::UnalignedChunk => {
            let json = b"{} ";
            let glb = make_glb(None, &[(CHUNK_JSON, json)]);
            let err = split_glb_chunks(&glb).expect_err("unaligned chunk length");
            assert!(
                matches!(err, GlbError::UnalignedChunkLength(3)),
                "unexpected error: {err:?}"
            );
        }
        GlbCase::BinBeforeJson => {
            let bin = &[0u8; 4];
            let json = b"{}  ";
            let glb = make_glb(None, &[(CHUNK_BIN, bin), (CHUNK_JSON, json)]);
            let err = split_glb_chunks(&glb).expect_err("BIN before JSON");
            assert!(
                matches!(err, GlbError::FirstChunkNotJson(CHUNK_BIN)),
                "unexpected error: {err:?}"
            );
        }
        GlbCase::DuplicateJson => {
            let json = b"{}  ";
            let glb = make_glb(None, &[(CHUNK_JSON, json), (CHUNK_JSON, json)]);
            let err = split_glb_chunks(&glb).expect_err("duplicate JSON");
            assert!(
                matches!(err, GlbError::DuplicateJsonChunk),
                "unexpected error: {err:?}"
            );
        }
        GlbCase::DuplicateBin => {
            let json = b"{}  ";
            let bin = &[1u8, 2, 3, 4];
            let glb = make_glb(
                None,
                &[(CHUNK_JSON, json), (CHUNK_BIN, bin), (CHUNK_BIN, bin)],
            );
            let err = split_glb_chunks(&glb).expect_err("duplicate BIN");
            assert!(
                matches!(err, GlbError::DuplicateBinChunk),
                "unexpected error: {err:?}"
            );
        }
    }
}
