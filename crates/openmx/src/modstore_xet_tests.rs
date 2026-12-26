//! B181: the xet hashes and rows against what Hugging Face's own library makes. The whole upload is in
//! `modstore_up_tests.rs`, on its fake store.

use super::*;

/// `n` bytes of xorshift64 noise.
pub(in super::super) fn noise(n: usize) -> Vec<u8> {
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut out = Vec::with_capacity(n + 8);
    while out.len() < n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend(x.to_le_bytes());
    }
    out.truncate(n);
    out
}

/// A file's own hash is over all its chunks' ends, sizes and hashes, so these hold all three: `want` is
/// `hf_xet` 1.8.2's `hash_files` on the same bytes. One file is under the least chunk, and one has a run
/// of zeros, whose chunks end only at the most a chunk may have.
#[test]
fn a_files_hash_is_the_one_hugging_faces_library_makes() {
    let mix = [noise(700_000), vec![0; 400_000], noise(300_001)].concat();
    for (bytes, want) in [
        (noise(5000), "baf43a4c8c782585a5bc9b26e5647930bdee8f6fd20a63c6ffa6f72338a8c362"),
        (mix, "11fa2c9e2eb162e0806783074182c6a9deba1a543ea1305b2cb6abfae61c0f4c"),
        (noise(3_000_000), "7369aef341b8d1be0405df503f6c5db6b7ee843f57f8cc15d5b03a01d087cdb7"),
    ] {
        let (x, _, used) = xorb_of(&bytes, true);
        assert_eq!(used, bytes.len());
        let shard = shard_of(&[x], &[0; 32]);
        assert_eq!(name_of(shard[48..80].try_into().unwrap()), want, "{} bytes", bytes.len());
    }
}

/// A file read a piece at a time is cut where it is when read whole.
#[test]
fn a_file_in_pieces_has_the_same_chunks() {
    let bytes = noise(3_000_000);
    let whole = xorb_of(&bytes, true).0.chunks;
    let (mut at, mut got) = (0, Vec::new());
    while at < bytes.len() {
        let part = &bytes[at..bytes.len().min(at + 1_000_000)];
        let (x, _, used) = xorb_of(part, at + part.len() == bytes.len());
        got.extend(x.chunks);
        at += used;
    }
    assert_eq!(got, whole);
}

/// Hugging Face's reference file and its shard (dataset `xet-team/xet-spec-reference-files`, 63 MB, not
/// kept here): run by hand with `XET_REFERENCE` the folder they were downloaded to.
#[test]
#[ignore = "needs Hugging Face's reference files"]
fn the_reference_files_shard_is_made_byte_for_byte() {
    let dir = std::path::PathBuf::from(std::env::var("XET_REFERENCE").unwrap());
    let name = "Electric_Vehicle_Population_Data_20250917.csv";
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let want = std::fs::read(dir.join(format!("{name}.shard.verification-no-footer"))).unwrap();
    let mut x = xorb_of(&bytes, true).0;
    // theirs was made without a xorb sent, and leaves its length as sent at 0
    x.sent = 0;
    assert!(shard_of(&[x], &Sha256::digest(&bytes).into()) == want);
}
