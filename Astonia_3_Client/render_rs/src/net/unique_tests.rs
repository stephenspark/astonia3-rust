use super::*;

#[test]
fn encode_decode_unique_roundtrip() {
    for &id in &[0u32, 1, 0x1234_5678, u32::MAX] {
        let encoded = encode_unique(id);
        assert_eq!(decode_unique(&encoded), Some(id));
    }
}

#[test]
fn decode_unique_rejects_bad_len_or_corrupt_checksum() {
    assert_eq!(decode_unique(&[]), None);
    assert_eq!(decode_unique(&[0u8; 7]), None);
    assert_eq!(decode_unique(&[0u8; 9]), None);

    let mut bad = encode_unique(0xDEAD_BEEF);
    bad[5] ^= 0x01;
    assert_eq!(decode_unique(&bad), None);
}

#[test]
fn save_and_load_unique_file_roundtrip() {
    let path = std::env::temp_dir().join(format!(
        "astonia_unique_test_{}.dat",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    assert_eq!(load_unique_from(&path), 0);

    save_unique_to(&path, 0xCAFE_BABE).expect("save unique");
    assert_eq!(load_unique_from(&path), 0xCAFE_BABE);

    std::fs::write(&path, [0xAAu8; 8]).expect("corrupt unique");
    assert_eq!(load_unique_from(&path), 0);

    let _ = std::fs::remove_file(&path);
}
