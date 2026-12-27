use std::fs::{self, File};
use std::io::Write;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::Archive;

#[test]
fn archive_read_caps_oversized_entries_while_allowing_entries_within_limit() {
    let dir = std::env::temp_dir().join(format!("prw-libfile-archive-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let jar = dir.join("sample.jar");

    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(File::create(&jar).unwrap());
    zip.start_file("ok.txt", deflated).unwrap();
    zip.write_all(b"small body").unwrap();
    zip.start_file("huge.txt", deflated).unwrap();
    zip.write_all(&vec![b'a'; 4096]).unwrap();
    zip.finish().unwrap();

    let archive = Archive {
        real: &jar,
        shown: "sample.jar",
    };
    assert_eq!(
        archive
            .read_bounded("ok.txt", 64)
            .unwrap_or_else(|why| panic!("{}", why.message)),
        "small body"
    );
    let err = archive.read_bounded("huge.txt", 64).unwrap_err();
    assert_eq!(err.code, 1);
    assert!(
        err.message.contains("larger than 64 bytes"),
        "{}",
        err.message
    );

    let _ = fs::remove_dir_all(&dir);
}
