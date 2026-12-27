use std::path::Path;

use super::Archive;
use crate::world::tarred_linux;

fn gz(build: impl FnOnce(&mut tar::Builder<flate2::write::GzEncoder<Vec<u8>>>)) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    build(&mut builder);
    builder
        .into_inner()
        .expect("tar finish")
        .finish()
        .expect("gz finish")
}

fn raw_file(builder: &mut tar::Builder<flate2::write::GzEncoder<Vec<u8>>>, name: &str) {
    let mut header = tar::Header::new_gnu();
    let gnu = header.as_gnu_mut().expect("gnu");
    gnu.name[..name.len()].copy_from_slice(name.as_bytes());
    header.set_size(4);
    header.set_mode(0o644);
    header.set_cksum();
    builder.append(&header, &b"evil"[..]).expect("entry");
}

fn link(
    builder: &mut tar::Builder<flate2::write::GzEncoder<Vec<u8>>>,
    kind: tar::EntryType,
    target: &str,
) {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(0);
    header.set_mode(0o777);
    builder
        .append_link(&mut header, "PR-Watch/link", target)
        .expect("link");
}

fn unpacked(bytes: &[u8], label: &str) -> (Result<(), super::ArchiveError>, std::path::PathBuf) {
    let root = prw_types::fresh_dir(label);
    let into = root.join("unpack");
    std::fs::create_dir_all(&into).expect("a folder");
    let archive = Archive {
        bytes,
        name: "PR-Watch.tar.gz",
    };
    (archive.unpack(&into), root)
}

#[test]
fn a_plain_tar_unpacks() {
    let (done, root) = unpacked(&tarred_linux("v1.1.0"), "prw-archive-plain");
    assert!(done.is_ok());
    assert!(root
        .join("unpack/PR-Watch-v1.1.0-linux-x86_64/VERSION")
        .is_file());
}

#[test]
fn a_tar_with_a_symlink_is_refused() {
    let bytes = gz(|b| link(b, tar::EntryType::Symlink, "/etc/passwd"));
    let (done, root) = unpacked(&bytes, "prw-archive-symlink");
    assert!(done.is_err_and(|why| matches!(why, super::ArchiveError::Link(_))));
    assert!(!Path::new(&root.join("unpack/PR-Watch/link")).exists());
}

#[test]
fn a_tar_with_a_hardlink_is_refused() {
    let bytes = gz(|b| link(b, tar::EntryType::Link, "other"));
    let (done, _) = unpacked(&bytes, "prw-archive-hardlink");
    assert!(done.is_err_and(|why| matches!(why, super::ArchiveError::Link(_))));
}

#[test]
fn a_tar_entry_that_climbs_out_or_is_absolute_is_refused() {
    for (label, name) in [
        ("prw-archive-climb", "../escaped.txt"),
        ("prw-archive-deep", "a/../../escaped.txt"),
        ("prw-archive-absolute", "/tmp/escaped.txt"),
    ] {
        let bytes = gz(|b| raw_file(b, name));
        let (done, root) = unpacked(&bytes, label);
        assert!(done.is_err(), "{name}");
        assert!(!root.join("escaped.txt").exists(), "{name}");
    }
}
