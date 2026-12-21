use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use prw_types::loads::{Load, Loads};

use crate::here::Here;

fn index(files: &[&str]) -> String {
    let mut lines = String::new();
    for name in files {
        writeln!(lines, "- [{name}](changelog/{name}.md)").unwrap();
    }
    format!("## Unreleased\n\n### Waiting\n- **Fixed** Not yet.\n\n## 2026-12\n\n{lines}")
}

fn version_file(name: &str) -> String {
    format!("## {name}\n\n### Of {name}\n- **Added** Words.\n")
}

fn checkout(name: &str, files: &[&str]) -> Here {
    let dir = std::env::temp_dir().join(format!("prw-kept-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("changelog")).unwrap();
    fs::write(dir.join("CHANGELOG.md"), index(files)).unwrap();
    for file in files {
        fs::write(
            dir.join("changelog").join(format!("{file}.md")),
            version_file(file),
        )
        .unwrap();
    }
    Here { dir, app: None }
}

fn opened(here: &Here) -> usize {
    Loads::reset();
    here.changelog();
    Loads::count(Load::Changelog)
}

fn stamped(path: &std::path::Path, secs: u64) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        let mut open = fs::OpenOptions::new();
        open.write(true);
        if path.is_dir() {
            open.custom_flags(0x0200_0000);
        }
        open.open(path).unwrap()
    };
    #[cfg(not(windows))]
    let file = fs::File::open(path).unwrap();
    file.set_modified(time).unwrap();
}

fn gone(here: &Here) {
    let dir: PathBuf = here.dir.clone();
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_second_read_of_an_unchanged_checkout_opens_no_file() {
    let here = checkout("same", &["v1.1.0", "v1.0.0"]);
    assert_eq!(opened(&here), 3);
    assert_eq!(opened(&here), 0);
    assert!(here.changelog().contains("Of v1.1.0"));
    gone(&here);
}

#[test]
fn a_changed_index_gives_the_new_text() {
    let here = checkout("index", &["v1.0.0"]);
    let first = here.changelog();
    fs::write(
        here.dir.join("CHANGELOG.md"),
        index(&["v1.0.0"]).replace("Not yet", "Not yet, and a second line"),
    )
    .unwrap();
    let second = here.changelog();
    assert!(!first.contains("a second line"));
    assert!(second.contains("a second line"));
    gone(&here);
}

#[test]
fn a_new_file_in_the_changelog_folder_gives_the_new_text() {
    let here = checkout("folder", &["v1.0.0"]);
    fs::write(here.dir.join("CHANGELOG.md"), index(&["v1.1.0", "v1.0.0"])).unwrap();
    stamped(&here.dir.join("changelog"), 100);
    assert!(!here.changelog().contains("Of v1.1.0"));
    fs::write(
        here.dir.join("changelog").join("v1.1.0.md"),
        version_file("v1.1.0"),
    )
    .unwrap();
    assert!(here.changelog().contains("Of v1.1.0"));
    gone(&here);
}

#[test]
fn a_new_version_file_gives_the_new_text() {
    let here = checkout("bundle", &["v1.0.0"]);
    fs::write(here.dir.join("VERSION"), "v1.0.0\n").unwrap();
    stamped(&here.dir.join("VERSION"), 100);
    assert_eq!(opened(&here), 2);
    assert_eq!(opened(&here), 0);
    fs::write(here.dir.join("VERSION"), "v1.0.1\n").unwrap();
    stamped(&here.dir.join("VERSION"), 200);
    assert_eq!(opened(&here), 2);
    gone(&here);
}

#[test]
fn each_folder_keeps_its_own_text() {
    let one = checkout("one", &["v1.0.0"]);
    let other = checkout("other", &["v2.0.0"]);
    assert!(one.changelog().contains("Of v1.0.0"));
    assert!(other.changelog().contains("Of v2.0.0"));
    assert!(one.changelog().contains("Of v1.0.0"));
    assert!(!one.changelog().contains("Of v2.0.0"));
    gone(&one);
    gone(&other);
}
