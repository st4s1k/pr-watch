use std::fmt::Write as _;
use std::fs;

use sha2::{Digest, Sha256};

use super::RefDocs;
use crate::refworld::RefWorld;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

#[test]
fn the_hash_follows_the_files_and_skips_hidden_ones() {
    let world = RefWorld::new("docs-hash");
    let folder = world.folder("team-notes");
    let notes = world.root.join("team-notes");
    fs::create_dir_all(notes.join("guides")).unwrap();
    fs::write(notes.join("guides/onboarding.md"), "start with the queue\n").unwrap();
    fs::write(notes.join(".secret.md"), "queue hidden\n").unwrap();

    let file = hex(&Sha256::digest(b"start with the queue\n"));
    let mut sum = Sha256::new();
    sum.update(format!("guides/onboarding.md\0{file}\n"));
    let expected = hex(&sum.finalize());

    let first = RefDocs::of(&folder).hash().unwrap();
    assert_eq!(first, expected);

    fs::write(notes.join(".more"), "x").unwrap();
    assert_eq!(RefDocs::of(&folder).hash().unwrap(), first);

    fs::write(notes.join("guides/onboarding.md"), "start elsewhere\n").unwrap();
    assert_ne!(RefDocs::of(&folder).hash().unwrap(), first);
}

#[test]
fn ls_and_show_read_the_folder_and_refuse_hidden_and_outside_paths() {
    let world = RefWorld::new("docs-read");
    let folder = world.folder("team-notes");
    let notes = world.root.join("team-notes");
    fs::create_dir_all(notes.join("guides")).unwrap();
    fs::write(notes.join("guides/onboarding.md"), "start with the queue\n").unwrap();
    fs::write(notes.join(".secret.md"), "queue hidden\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&world.root, notes.join("out")).unwrap();

    let docs = RefDocs::of(&folder);
    assert_eq!(docs.ls("").unwrap(), "guides/\n");
    assert_eq!(docs.ls("guides").unwrap(), "onboarding.md\n");
    assert_eq!(
        docs.show("guides/onboarding.md").unwrap(),
        "start with the queue\n"
    );

    assert!(docs.show("../team-notes/guides/onboarding.md").is_err());
    assert!(docs.show(".secret.md").is_err());
    #[cfg(unix)]
    assert!(docs.show("out/team-notes/.secret.md").is_err());
}
