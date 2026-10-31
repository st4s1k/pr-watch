//! The shipped skills in prw's words (`skills-prw/`), run as programs: no script, no word of the old app, each
//! `prw <word>` a skill names exists (`--help` exits 0) and its kind's guard table allows it; and `prw writing check`
//! lists a sentence over 25 words (exit 1), prints the reading grade of a plain text (exit 0) and refuses a file it
//! cannot read (exit 2).
mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::PRW;
use testkit::Sandbox;

fn skills() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills-prw")
}

/// Every file under `folder`, the writing standard's copied sources (`references/`) left out.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).expect("a skills folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "references") {
                found.extend(files(&path));
            }
        } else {
            found.push(path);
        }
    }
    found
}

/// The words of a text: split at spaces, quotes, backticks, brackets and the like.
fn tokens(text: &str) -> Vec<&str> {
    text.split(|c: char| c.is_whitespace() || "`\"'()[]<>,;:".contains(c))
        .filter(|token| !token.is_empty())
        .collect()
}

/// Each `prw <word>` in a text, with the form after it for the words that take one.
fn mentions(text: &str) -> BTreeSet<(String, String)> {
    let word = |token: &str| {
        let name: String = token
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || *c == '-')
            .collect();
        name
    };
    let mut found = BTreeSet::new();
    for line in text.lines() {
        let mut after = line;
        while let Some(at) = after.find("prw ") {
            let before = after[..at].chars().last();
            let rest = &after[at + 4..];
            after = rest;
            if before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '/') {
                continue;
            }
            let name = word(rest);
            if name.is_empty() {
                continue;
            }
            let mut form = String::new();
            if ["jira", "review", "read", "writing"].contains(&name.as_str()) {
                if let Some(next) = rest[name.len()..].strip_prefix(' ') {
                    form = word(next);
                }
            }
            found.insert((name, form));
        }
    }
    found
}

/// `prw guard words <kind> --json`: the words a kind of session may run, each with its forms.
fn table(s: &Sandbox, kind: &str) -> Vec<(String, Vec<String>)> {
    let run = s.prw(&["guard", "words", kind, "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| {
            let forms = word["forms"].as_array().unwrap();
            (
                word["name"].as_str().unwrap().to_string(),
                forms.iter().map(|f| f.as_str().unwrap().into()).collect(),
            )
        })
        .collect()
}

fn allows(table: &[(String, Vec<String>)], word: &str, form: &str) -> bool {
    table.iter().any(|(name, forms)| {
        name == word && (form.is_empty() || forms.iter().any(|one| one == form))
    })
}

#[test]
fn the_skills_name_only_words_prw_has() {
    let s = Sandbox::new(PRW);
    let mut every = BTreeSet::new();
    let mut by_skill: Vec<(String, BTreeSet<(String, String)>)> = Vec::new();
    for path in files(&skills()) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            !name.ends_with(".sh") && !name.ends_with(".py"),
            "{} is a script: no script ships",
            path.display()
        );
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for token in tokens(&text) {
            assert!(
                !token.ends_with(".sh")
                    && !token.ends_with(".py")
                    && !token.contains("$CTL")
                    && !token.contains("$PRW")
                    && !token.contains("pr-watch-ctl"),
                "{} names {token}, a word of the old app",
                path.display()
            );
        }
        let skill = path
            .strip_prefix(skills())
            .unwrap()
            .components()
            .next()
            .unwrap()
            .as_os_str()
            .to_string_lossy()
            .into_owned();
        let found = mentions(&text);
        every.extend(found.iter().cloned());
        match by_skill.iter_mut().find(|(one, _)| *one == skill) {
            Some((_, all)) => all.extend(found),
            None => by_skill.push((skill, found)),
        }
    }
    assert!(
        every.len() > 40,
        "the skills name {} words only: {every:?}",
        every.len()
    );

    // each word exists
    for (word, form) in &every {
        let mut call = vec![word.as_str()];
        if !form.is_empty() {
            call.push(form);
        }
        call.push("--help");
        let run = s.prw(&call);
        assert_eq!(
            run.code,
            0,
            "prw {} --help: {}",
            call[..call.len() - 1].join(" "),
            run.err
        );
    }
    assert_eq!(s.prw(&["nonsense", "--help"]).code, 2);

    // each skill of one kind of session names only the words that kind may run
    for (skill, kinds) in [
        ("pr-review", vec!["review"]),
        ("pr-fix", vec!["fix"]),
        ("pr-conflict", vec!["conflict"]),
        ("pr-check", vec!["check"]),
        ("pr-implement", vec!["plan", "build"]),
    ] {
        let tables: Vec<_> = kinds.iter().map(|kind| table(&s, kind)).collect();
        let (_, named) = by_skill.iter().find(|(one, _)| *one == skill).unwrap();
        for (word, form) in named {
            assert!(
                tables.iter().any(|table| allows(table, word, form)),
                "{skill} names `prw {word} {form}`, which a {kinds:?} session may not run"
            );
        }
    }

    // the writing check is every session's, for the rules every skill points at
    for kind in [
        "review", "fix", "conflict", "check", "plan", "build", "chat",
    ] {
        assert!(
            allows(&table(&s, kind), "writing", "check"),
            "a {kind} session may not run `prw writing check`"
        );
    }
}

fn text_of(words: usize) -> String {
    let mut text = vec!["Open"; words].join(" ");
    text.push_str(".\n");
    text
}

#[test]
fn writing_check_lists_the_long_sentence_and_grades_the_plain_text() {
    let s = Sandbox::new(PRW);
    let (long, plain, missing) = (
        s.home().join("long.md"),
        s.home().join("plain.md"),
        s.home().join("missing.md"),
    );
    fs::write(
        &long,
        format!(
            "---\nname: skipped\n---\n# A title\n\nShort one.\n\n{}",
            text_of(30)
        ),
    )
    .unwrap();
    fs::write(
        &plain,
        "# A title\n\nThe cat sat on the mat. It was warm.\n\n```\nthis block is skipped and it is very very very very very very very very very very very very very very very very very very very very very very long\n```\n- One item.\n",
    )
    .unwrap();
    let (long_path, plain_path, missing_path) = (
        long.to_string_lossy().into_owned(),
        plain.to_string_lossy().into_owned(),
        missing.to_string_lossy().into_owned(),
    );

    let run = s.prw(&["writing", "check", &long_path]);
    assert_eq!(run.code, 1, "{}{}", run.out, run.err);
    assert!(
        run.out
            .contains(&format!("{long_path}:8: 30 words, starting Open Open")),
        "{}",
        run.out
    );
    assert!(run.out.contains("1 sentence over 25 words"), "{}", run.out);

    let run = s.prw(&["writing", "check", &plain_path]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(
        run.out.contains(&format!(
            "{plain_path}: no sentence over 25 words. Reading grade "
        )),
        "{}",
        run.out
    );
    assert!(run.out.contains("(aim for 8 or under)"), "{}", run.out);

    let run = s.prw(&["writing", "check", &missing_path, &plain_path]);
    assert_eq!(run.code, 2, "{}{}", run.out, run.err);
    assert!(run.err.contains("cannot read"), "{}", run.err);
    assert!(run.out.contains("no sentence over 25 words"), "{}", run.out);

    let run = s.prw(&["writing", "check"]);
    assert_eq!(run.code, 2);
}
