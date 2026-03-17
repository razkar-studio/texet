use std::fs;
use std::path::PathBuf;

/// Open/save round trip using `Buffer`.
#[test]
fn buffer_open_save_round_trip() {
    use texet::buffer::Buffer;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.txt");
    fs::write(&path, "hello\nworld\n").unwrap();

    let mut buf = Buffer::open(&path).unwrap();
    assert!(!buf.is_dirty());

    buf.save().unwrap();
}

