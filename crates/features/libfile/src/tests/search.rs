use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::{glob_matches, Grep, Hits, Query};

const LOCAL_HEADER_METHOD: usize = 8;
const CENTRAL_HEADER_METHOD: usize = 10;
const LZMA: [u8; 2] = 14_u16.to_le_bytes();

struct Jar {
    folder: PathBuf,
}

impl Jar {
    fn of(test: &str, entries: &[(&str, &str)]) -> Self {
        let folder =
            std::env::temp_dir().join(format!("prw-libfile-{test}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let jar = Self { folder };
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut zip = ZipWriter::new(File::create(jar.path()).unwrap());
        for (name, text) in entries {
            if name.ends_with('/') {
                zip.add_directory(*name, deflated).unwrap();
            } else {
                zip.start_file(*name, deflated).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
        }
        zip.finish().unwrap();
        jar
    }

    fn path(&self) -> PathBuf {
        self.folder.join("lib.jar")
    }

    fn damage(&self, name: &str) {
        let mut archive = ZipArchive::new(File::open(self.path()).unwrap()).unwrap();
        let entry = archive.by_name(name).unwrap();
        let middle = entry.data_start().unwrap() + entry.compressed_size() / 2;
        assert!(entry.compressed_size() > 100, "too short to damage");
        self.overwrite(usize::try_from(middle).unwrap(), &[0xff; 16]);
    }

    fn pack_with_lzma(&self, name: &str) {
        let mut archive = ZipArchive::new(File::open(self.path()).unwrap()).unwrap();
        let entry = archive.by_name(name).unwrap();
        let local = usize::try_from(entry.header_start()).unwrap();
        let central = usize::try_from(entry.central_header_start()).unwrap();
        self.overwrite(local + LOCAL_HEADER_METHOD, &LZMA);
        self.overwrite(central + CENTRAL_HEADER_METHOD, &LZMA);
    }

    fn overwrite(&self, at: usize, with: &[u8]) {
        let mut bytes = fs::read(self.path()).unwrap();
        bytes[at..at + with.len()].copy_from_slice(with);
        fs::write(self.path(), bytes).unwrap();
    }

    fn grep(&self, include: Option<&str>) -> Hits {
        let mut hits = Hits::default();
        let grep = Grep {
            text: b"needle",
            include,
        };
        grep.in_jar(&self.path(), "", &mut hits).unwrap();
        hits
    }
}

impl Drop for Jar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn long_text() -> String {
    let lines: Vec<String> = (0..500).map(|line| format!("needle {line}\n")).collect();
    lines.concat()
}

fn refusal(hits: Hits) -> (u8, String) {
    let query = Query::Grep {
        text: "needle".to_string(),
        include: None,
    };
    let failure = hits.said("lib.jar", &query).err().unwrap();
    (failure.code, failure.message)
}

#[test]
fn a_grep_counts_a_jar_entry_it_could_open_but_not_read() {
    let jar = Jar::of("damaged", &[("a.txt", "needle"), ("b.txt", &long_text())]);
    jar.damage("b.txt");

    let hits = jar.grep(None);

    assert_eq!(hits.names, ["a.txt"]);
    assert_eq!(hits.unread, 1);
}

#[test]
fn a_grep_with_no_hit_says_that_a_jar_entry_could_not_be_read() {
    let jar = Jar::of("only-damaged", &[("b.txt", &long_text())]);
    jar.damage("b.txt");

    assert_eq!(
        refusal(jar.grep(None)),
        (
            1,
            "no file holds needle in lib.jar; 1 folder or file could not be read".to_string()
        )
    );
}

#[test]
fn a_grep_counts_a_jar_entry_packed_in_a_way_it_cannot_unpack() {
    let jar = Jar::of("lzma", &[("a.txt", "needle")]);
    jar.pack_with_lzma("a.txt");

    let hits = jar.grep(None);

    assert!(hits.names.is_empty(), "{:?}", hits.names);
    assert_eq!(hits.unread, 1);
}

#[test]
fn a_grep_does_not_count_an_unreadable_jar_entry_the_include_leaves_out() {
    let jar = Jar::of("lzma-left-out", &[("a.txt", "needle")]);
    jar.pack_with_lzma("a.txt");

    assert_eq!(jar.grep(Some("*.xml")).unread, 0);
}

#[test]
fn a_grep_does_not_count_a_folder_entry_of_a_jar() {
    let jar = Jar::of("lzma-folder", &[("docs/", "")]);
    jar.pack_with_lzma("docs/");

    assert_eq!(jar.grep(None).unread, 0);
}

#[test]
fn a_grep_of_a_whole_jar_counts_nothing() {
    let found = Jar::of("whole", &[("a.txt", "needle")]).grep(None);
    assert_eq!(found.names, ["a.txt"]);
    assert_eq!(found.unread, 0);

    let none = Jar::of("whole-no-hit", &[("a.txt", "hay")]).grep(None);
    assert_eq!(none.unread, 0);
    assert_eq!(
        refusal(none),
        (1, "no file holds needle in lib.jar".to_string())
    );
}

#[test]
#[allow(clippy::disallowed_methods)]
fn glob_with_many_stars_ends_at_once() {
    let start = Instant::now();
    let matched = glob_matches("a*a*a*a*a*a*a*a*a*a*b", &"a".repeat(60));
    let elapsed = start.elapsed();
    assert!(!matched);
    assert!(
        elapsed < Duration::from_millis(50),
        "glob_matches took {elapsed:?}"
    );
}

#[test]
fn glob_matches_keeps_the_same_rules() {
    assert!(glob_matches("*.rs", "a.rs"));
    assert!(glob_matches("*.rs", ".rs"));
    assert!(!glob_matches("*.rs", "a.rss"));

    assert!(glob_matches("a?c", "abc"));
    assert!(!glob_matches("a?c", "ac"));
    assert!(!glob_matches("a?c", "abbc"));

    assert!(glob_matches("*", ""));
    assert!(glob_matches("*", "anything"));

    assert!(glob_matches("a*b*c", "aXbYc"));
    assert!(glob_matches("a*b*c", "abc"));
    assert!(!glob_matches("a*b*c", "aXbY"));

    assert!(glob_matches("*ab", "abab"));
    assert!(glob_matches("a*", "aa"));

    assert!(glob_matches("?", "é"));
    assert!(!glob_matches("??", "é"));
}
