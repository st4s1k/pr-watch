//! The command surface running sessions call. An update installs while sessions work, and they go on calling the new
//! `prw`; so a word or a flag a session was told to use never goes away and never changes its form unnoticed.
//! `shapes/session_surface.txt` records, one line each, every word `prw guard words <kind>` lists for a kind (with the
//! flags its text names) and every `prw ...` form the shipped prompts and skills name. A line whose word is gone, or
//! whose word or flag no longer parses, fails the test. A new word is fine: add it to the fixture with
//! `PRW_SURFACE_WRITE=1 cargo nextest run -p prw -E 'test(session_surface)'`. Taking one away is a decision: edit the
//! fixture by hand, and the sessions that still call it get the answer "not a word of prw".
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use testkit::Sandbox;

use crate::common::PRW;

const KINDS: [&str; 8] = [
    "review", "fix", "conflict", "check", "plan", "build", "chat", "watch",
];
const FIXTURE: &str = "tests/testsuite/shapes/session_surface.txt";
const SOURCES: &str = "prompts and skills";

/// One line of the fixture: where it was named, the words after `prw`, the flags they carry.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Entry {
    source: String,
    words: Vec<String>,
    flags: Vec<String>,
}

impl Entry {
    fn line(&self) -> String {
        let mut parts = vec![self.source.replace(' ', "-"), "prw".to_string()];
        parts.extend(self.words.iter().cloned());
        parts.extend(self.flags.iter().cloned());
        parts.join(" ")
    }

    fn parse(line: &str) -> Entry {
        let mut tokens = line.split_whitespace();
        let source = tokens.next().unwrap_or_default().to_string();
        assert_eq!(tokens.next(), Some("prw"), "a fixture line: {line}");
        let (flags, words): (Vec<&str>, Vec<&str>) =
            tokens.partition(|token| token.starts_with("--"));
        Entry {
            source,
            words: words.into_iter().map(String::from).collect(),
            flags: flags.into_iter().map(String::from).collect(),
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn flags_in(text: &str) -> Vec<String> {
    let mut found: Vec<String> = text
        .split(|c: char| !(c.is_ascii_lowercase() || c == '-'))
        .filter(|token| token.starts_with("--") && token.len() > 2 && !token.ends_with('-'))
        .map(String::from)
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Every word of every kind's table, with the flags its text names.
fn tables(s: &Sandbox) -> Vec<Entry> {
    let mut found = Vec::new();
    for kind in KINDS {
        let table = s.prw(&["guard", "words", kind, "--json"]).json();
        for word in table["words"].as_array().expect("words") {
            let name = word["name"].as_str().expect("a name");
            let says = word["says"].as_str().unwrap_or_default();
            for form in word["forms"].as_array().expect("forms") {
                let mut words = vec![name.to_string()];
                words.extend(
                    form.as_str()
                        .filter(|form| !form.is_empty())
                        .map(String::from),
                );
                found.push(Entry {
                    source: kind.into(),
                    words,
                    flags: flags_in(says),
                });
            }
        }
    }
    found
}

/// The `prw ...` forms in the backticks of `text`: up to two plain words, and every flag of the form.
fn forms_in(text: &str) -> Vec<Entry> {
    let joined = text
        .split("\\\n")
        .enumerate()
        .map(|(at, piece)| if at == 0 { piece } else { piece.trim_start() })
        .collect::<String>()
        .replace("\\\"", "\"");
    joined
        .split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|span| span.strip_prefix("prw "))
        .filter_map(|rest| {
            let plain = |token: &&str| {
                token.starts_with(|c: char| c.is_ascii_lowercase())
                    && token.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            };
            let words: Vec<String> = rest
                .split_whitespace()
                .take_while(plain)
                .take(2)
                .map(String::from)
                .collect();
            (!words.is_empty()).then(|| Entry {
                source: SOURCES.into(),
                words,
                flags: flags_in(rest),
            })
        })
        .collect()
}

fn files(dir: &Path, extension: &str, into: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                files(&path, extension, into);
            }
        } else if path.extension().is_some_and(|got| got == extension) {
            into.push(path);
        }
    }
}

/// The forms the shipped skills and the prompts built in the Rust sources name.
fn named(s: &Sandbox) -> Vec<Entry> {
    let (mut skills, mut sources) = (Vec::new(), Vec::new());
    files(&root().join("skills-prw"), "md", &mut skills);
    files(&root().join("crates/features"), "rs", &mut sources);
    files(&root().join("crates/core"), "rs", &mut sources);
    let mut found = Vec::new();
    for path in skills.iter().chain(&sources) {
        let text = fs::read_to_string(path).unwrap_or_default();
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        let code: String = shipped
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        found.extend(forms_in(&code));
    }
    // a form in a message about something else (`prw serve`) is no word a session was told to call
    found.retain(|entry| s.prw(&[entry.words[0].as_str(), "--help"]).code == 0);
    found
}

fn current(s: &Sandbox) -> Vec<Entry> {
    let mut all = tables(s);
    all.extend(named(s));
    all.sort();
    all.dedup();
    all
}

/// What a word needs after it for the guard to judge it as a session would call it.
fn operand(word: &str) -> &'static str {
    match word {
        "jira" => " API-1",
        "sessions" => " 0123abcd list",
        _ => "",
    }
}

/// What no longer holds of `entries`: the line, and why.
fn broken(s: &Sandbox, entries: &[Entry]) -> Vec<String> {
    let work = s.home().join("work");
    fs::create_dir_all(&work).expect("a worktree");
    let folder = work.to_string_lossy().into_owned();
    let mut gone = Vec::new();
    for entry in entries {
        let mut call: Vec<&str> = entry.words.iter().map(String::as_str).collect();
        for flag in &entry.flags {
            call.extend([flag.as_str(), "x"]);
        }
        call.push("--help");
        let help = s.prw(&call);
        if help.code != 0 {
            gone.push(format!("{}: {}", entry.line(), help.err.trim()));
        }
        if KINDS.contains(&entry.source.as_str()) {
            let limits = json!({"kind": entry.source, "folders": [folder], "jira_keys": ["API-1"]})
                .to_string();
            let command = format!("prw {}{}", entry.words.join(" "), operand(&entry.words[0]));
            let hook =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
            let run = s.prw_with(&[], &hook.to_string(), &["guard", &limits]);
            if run.code != 0 {
                gone.push(format!(
                    "{}: the guard of a {} session refuses it: {}",
                    entry.line(),
                    entry.source,
                    run.err.trim()
                ));
            }
        }
    }
    gone
}

const HOW: &str = "Running sessions still call the word they were told, also after an update. If taking it away is meant, \
delete its line from tests/testsuite/shapes/session_surface.txt and say so in the commit.";

fn fixture() -> Vec<Entry> {
    let text =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE)).unwrap_or_default();
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(Entry::parse)
        .collect()
}

#[test]
fn session_surface_keeps_every_word_and_flag_a_running_session_may_call() {
    let s = Sandbox::new(PRW);
    if std::env::var("PRW_SURFACE_WRITE").is_ok() {
        // only a form that holds now is recorded: one that does not (a skill naming a flag prw lacks) is a bug to fix
        let holds: Vec<Entry> = current(&s)
            .into_iter()
            .filter(|entry| broken(&s, std::slice::from_ref(entry)).is_empty())
            .collect();
        let mut lines: Vec<String> = fixture().iter().chain(&holds).map(Entry::line).collect();
        lines.sort();
        lines.dedup();
        fs::write(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE),
            lines.join("\n") + "\n",
        )
        .expect("the fixture");
    }
    let recorded = fixture();
    assert!(
        recorded.len() > 100,
        "the fixture holds the surface: {} lines",
        recorded.len()
    );
    let gone = broken(&s, &recorded);
    assert!(gone.is_empty(), "{HOW}\n{}", gone.join("\n"));
}

#[test]
fn session_surface_fails_on_a_word_removed_from_a_scratch_copy() {
    let s = Sandbox::new(PRW);
    let mut scratch = fixture();
    scratch.push(Entry::parse("fix prw a-word-the-release-removed"));
    scratch.push(Entry::parse("fix prw ack --a-flag-the-release-removed"));
    let gone = broken(&s, &scratch);
    assert_eq!(
        gone.len(),
        3,
        "the removed word (twice: no word, no guard entry) and the removed flag: {gone:?}"
    );
    assert!(
        gone.iter()
            .any(|line| line.contains("a-word-the-release-removed")),
        "{gone:?}"
    );
    assert!(
        gone.iter()
            .any(|line| line.contains("--a-flag-the-release-removed")),
        "{gone:?}"
    );
}
