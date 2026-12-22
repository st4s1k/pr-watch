use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use regex::Regex;

const NAME: &str = "[A-Za-z_][A-Za-z0-9_-]*";

fn shipped(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !["tests", "target", "fixtures", "testkit", "testprograms"].contains(&name.as_str())
            {
                shipped(&path, found);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") && name != "tests.rs" {
            found.push(path);
        }
    }
}

struct Patterns {
    index: Regex,
    get: Regex,
    written: Vec<Regex>,
    field: Regex,
}

impl Patterns {
    fn new() -> Patterns {
        let written = [
            format!(r#""({NAME})"\s*:"#),
            format!(r#"\[\s*"({NAME})"\s*\]\s*=[^=]"#),
            format!(r#"insert\(\s*"({NAME})""#),
            format!(r#"\(\s*"({NAME})"(?:\.into\(\)|\.to_string\(\)|\.to_owned\(\))?\s*,"#),
            r#"rename\s*=\s*"([^"]+)""#.to_string(),
        ];
        Patterns {
            index: Regex::new(&format!(r#"\[\s*"({NAME})"\s*\]"#)).unwrap(),
            get: Regex::new(&format!(r#"\.get\(\s*"({NAME})"\s*\)"#)).unwrap(),
            written: written
                .iter()
                .map(|pattern| Regex::new(pattern).unwrap())
                .collect(),
            field: Regex::new(r"(?m)^\s*(?:pub(?:\([a-z]+\))?\s+)?([a-z_][a-z0-9_]*)\s*:\s")
                .unwrap(),
        }
    }

    fn reads(&self, text: &str) -> Vec<(usize, String)> {
        let mut found = Vec::new();
        for (at, line) in text.lines().enumerate() {
            for hit in self.index.captures_iter(line) {
                let (start, end) = (hit.get(0).unwrap().start(), hit.get(0).unwrap().end());
                let before = line[..start].trim_end().chars().next_back();
                if !before.is_some_and(|one| one.is_alphanumeric() || "_)]".contains(one)) {
                    continue;
                }
                let after = &line[end..];
                let set = after.trim_start().strip_prefix('=');
                if set.is_none_or(|rest| rest.starts_with('=')) {
                    found.push((at + 1, hit[1].to_string()));
                }
            }
            for hit in self.get.captures_iter(line) {
                found.push((at + 1, hit[1].to_string()));
            }
        }
        found
    }

    fn written(&self, text: &str, into: &mut HashSet<String>) {
        for found in &self.written {
            into.extend(found.captures_iter(text).map(|hit| hit[1].to_string()));
        }
        if text.contains("Serialize") {
            for hit in self.field.captures_iter(text) {
                let parts: Vec<&str> = hit[1].split('_').collect();
                let camel: String = parts[0].to_string()
                    + &parts[1..]
                        .iter()
                        .map(|part| {
                            let mut chars = part.chars();
                            chars.next().map_or(String::new(), |first| {
                                first.to_uppercase().chain(chars).collect()
                            })
                        })
                        .collect::<String>();
                into.insert(hit[1].to_string());
                into.insert(camel);
            }
        }
    }

    fn unwritten(&self, files: &[(String, String)], reading: &str) -> Vec<String> {
        let mut known = HashSet::new();
        for (_, text) in files {
            self.written(text, &mut known);
        }
        let mut dead = BTreeSet::new();
        for (name, text) in files.iter().filter(|(name, _)| name.starts_with(reading)) {
            for (line, key) in self.reads(text) {
                if !known.contains(&key) {
                    dead.insert(format!(
                        "{name}:{line} reads \"{key}\", which no shipped file writes"
                    ));
                }
            }
        }
        dead.into_iter().collect()
    }
}

fn crates() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates");
    let root = prw_types::hostpath::HostPath::canonical(&root).unwrap();
    let mut paths = Vec::new();
    shipped(&root, &mut paths);
    paths
        .into_iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let name = path.strip_prefix(&root).ok()?.display().to_string();
            Some((name, text))
        })
        .collect()
}

#[test]
fn every_key_the_cards_read_is_written_by_a_shipped_file() {
    let dead = Patterns::new().unwritten(&crates(), "features/cards/src");
    assert!(
        dead.is_empty(),
        "keys read and never written:\n{}",
        dead.join("\n")
    );
}

#[test]
fn a_made_up_key_is_found_with_its_file_and_line() {
    let files = [
        (
            "features/cards/src/made.rs".to_string(),
            "fn a(pr: &Value) {\n    let one = text(&pr[\"asked\"]);\n    let two = text(&pr[\"nobodyWritesThis\"][\"deeper\"]);\n}\n".to_string(),
        ),
        (
            "features/other/src/writes.rs".to_string(),
            "fn b() { json!({\"asked\": 1}) }\n".to_string(),
        ),
    ];
    assert_eq!(
        Patterns::new().unwritten(&files, "features/cards/src"),
        [
            "features/cards/src/made.rs:3 reads \"deeper\", which no shipped file writes",
            "features/cards/src/made.rs:3 reads \"nobodyWritesThis\", which no shipped file writes",
        ]
    );
}

#[test]
fn a_list_of_names_and_a_key_that_is_set_are_not_reads() {
    let patterns = Patterns::new();
    assert_eq!(patterns.reads("let all = &[\"basemoved\", \"x\"];"), []);
    assert_eq!(patterns.reads("row[\"made\"] = json!(1);"), []);
    assert_eq!(
        patterns.reads("if row[\"made\"] == 1 {}"),
        [(1, "made".to_string())]
    );
    assert_eq!(
        patterns.reads("pr.get(\"made\")"),
        [(1, "made".to_string())]
    );
}
