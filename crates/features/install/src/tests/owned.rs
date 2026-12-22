use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

use super::Owned;

struct Source {
    file: String,
    folder: PathBuf,
    text: String,
}

struct Sources(Vec<Source>);

impl Sources {
    fn shipped() -> Sources {
        let mut found = Vec::new();
        let mut open = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")];
        while let Some(at) = open.pop() {
            for entry in fs::read_dir(&at).unwrap().flatten() {
                let path = entry.path();
                let file = entry.file_name().to_string_lossy().into_owned();
                if path.is_dir() {
                    if !["tests", "testkit", "testprograms", "codeguard"].contains(&file.as_str()) {
                        open.push(path);
                    }
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    found.push(Source {
                        file,
                        folder: at.clone(),
                        text: fs::read_to_string(&path).unwrap(),
                    });
                }
            }
        }
        Sources(found)
    }

    fn const_text(&self, source: &Source, name: &str) -> Option<String> {
        let name = name.rsplit("::").next()?;
        let written =
            Regex::new(&format!(r#"const {name}: &(?:'static )?str = "([^"]+)""#)).unwrap();
        let text = |of: &Source| Some(written.captures(&of.text)?[1].to_string());
        text(source).or_else(|| {
            let beside: BTreeSet<String> = self
                .0
                .iter()
                .filter(|other| other.folder == source.folder)
                .filter_map(text)
                .collect();
            (beside.len() == 1).then(|| beside.into_iter().next())?
        })
    }

    fn joined(&self, source: &Source, argument: &str) -> Option<String> {
        let text = argument
            .strip_prefix("format!(")
            .unwrap_or(argument)
            .trim_start();
        let Some(quoted) = text.strip_prefix('"') else {
            let word: String = text
                .chars()
                .take_while(|c| c.is_alphanumeric() || "_:".contains(*c))
                .collect();
            return self.const_text(source, &word);
        };
        let mut rest = quoted.split_once('"')?.0;
        let mut name = String::new();
        while let Some((before, after)) = rest.split_once('{') {
            let (inside, tail) = after.split_once('}')?;
            name.push_str(before);
            name.push_str(
                &self
                    .const_text(source, inside)
                    .unwrap_or_else(|| "1".into()),
            );
            rest = tail;
        }
        name.push_str(rest);
        name.split('/').next().map(String::from)
    }
}

#[test]
fn every_name_the_code_joins_to_the_state_folder_is_on_the_list() {
    let on_the_folder = Regex::new(
        r"\b(?:state|state_dir)(?:\(\))?\s*\.(?:join|config\(\)\s*\.with_file_name)\(\s*&?",
    )
    .unwrap();
    let on_itself = Regex::new(r"self\s*\.join\(\s*&?").unwrap();
    let mut seen = BTreeSet::new();
    let mut unread = BTreeSet::new();
    let mut missing = BTreeSet::new();
    let sources = Sources::shipped();
    for source in &sources.0 {
        let file = &source.file;
        let joins = if file == "statedir.rs" {
            &on_itself
        } else {
            &on_the_folder
        };
        for join in joins.find_iter(&source.text) {
            let argument = &source.text[join.end()..];
            match sources.joined(source, argument) {
                Some(name) if name.is_empty() => {}
                Some(name) => {
                    if !Owned::has(&name) {
                        missing.insert(format!("{file}: {name}"));
                    }
                    seen.insert(name);
                }
                None => {
                    let line = argument.lines().next().unwrap_or_default();
                    unread.insert(format!("{file}: {line}"));
                }
            }
        }
    }

    assert_eq!(missing, BTreeSet::new(), "names the list lacks");
    for known in [
        "config.json",
        "tokens",
        "skills-base",
        "login-asked",
        "lent.json",
    ] {
        assert!(seen.contains(known), "the scan no longer sees {known}");
    }
    assert_eq!(
        unread,
        BTreeSet::from([
            "purge.rs: name);".to_string(),
            "remove.rs: folder))".to_string(),
            "remove.rs: name);".to_string(),
        ]),
        "a name the scan cannot read: give it a const or a literal"
    );
}

#[test]
fn names_of_older_versions_and_the_files_beside_a_listed_one_are_on_the_list() {
    for name in [
        "talk.json",
        "talk.json.lock",
        "talk.json.broken",
        ".pr-watchd.paused",
        "watcher-stuck-9.txt",
        "ui.json",
        "config.json.before-steps",
        "pr-watch.db-journal",
        ".update-1790000000",
        ".config.json.tmp.4242.7",
        "agy-models.json",
    ] {
        assert!(Owned::has(name), "{name}");
    }
}

#[test]
fn a_name_that_could_be_yours_is_not_on_the_list() {
    for name in [
        "letter.txt",
        "Cargo.lock",
        "photos.broken",
        "notes.tmp",
        ".letter.txt.tmp.4242.7",
        "Documents",
        ".git",
        "",
    ] {
        assert!(!Owned::has(name), "{name}");
    }
}
