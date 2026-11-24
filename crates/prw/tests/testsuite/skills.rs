//! The shipped skills in prw's words (`skills-prw/`), run as programs: no script, no word of the old app, each
//! `prw <word>` a skill names exists (`--help` exits 0) and its kind's guard table allows it; and `prw writing check`
//! lists a sentence over 25 words (exit 1), prints the reading grade of a plain text (exit 0) and refuses a file it
//! cannot read (exit 2).
use crate::common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::guardworld::{bash, limits, world};
use common::PRW;
use testkit::Sandbox;

fn skills() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills-prw")
}

/// Every file under `folder`, the writing standard's copied sources (`prw-writing-std/references/`) left out.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).expect("a skills folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !path.ends_with("prw-writing-std/references") {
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
        ("prw-pr-review", vec!["review"]),
        ("prw-pr-fix", vec!["fix"]),
        ("prw-pr-conflict", vec!["conflict"]),
        ("prw-pr-check", vec!["check"]),
        ("prw-pr-implement", vec!["plan", "build"]),
        ("prw-session-watch", vec!["watch"]),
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
    for kind in ["review", "fix", "conflict", "check", "plan", "build"] {
        assert!(
            allows(&table(&s, kind), "writing", "check"),
            "a {kind} session may not run `prw writing check`"
        );
    }
}

/// The tree of shipped skills: prw's (`skills-prw/`), the only one.
fn trees() -> [PathBuf; 1] {
    [skills()]
}

/// A text without its frontmatter.
fn body(text: &str) -> &str {
    text.strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or(text, |(_, body)| body)
}

#[test]
fn the_ticket_workflow_sends_a_no_for_qa_ticket_to_closed() {
    let line = "A ticket whose For QA says \"Can QA test it: No\"\n  goes to the closed status (TEAM.md names its move), never to Ready to Test.";
    for tree in trees() {
        let path = tree.join("prw-ticket-workflow/SKILL.md");
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(line),
            "{} lacks the Can QA test it: No rule",
            path.display()
        );
    }
}

/// A ticket session hands its chat over from a section of `prw-ticket-workflow`, so a team's own `ticket-workflow` can
/// change it like any step. No skill of its own ships for it (the maintainer's choice, carried by the dev chat,
/// 2026-11-08 03:08), and the section never calls the ticket finished.
#[test]
fn the_settle_section_lives_in_the_ticket_workflow_and_ships_no_skill_of_its_own() {
    assert!(
        !skills().join("ticket-settle").exists(),
        "ticket-settle is a section of prw-ticket-workflow"
    );
    let text = fs::read_to_string(skills().join("prw-ticket-workflow/SKILL.md")).unwrap();
    let section = text
        .split("\n## Settle\n")
        .nth(1)
        .expect("a Settle section")
        .split("\n## ")
        .next()
        .unwrap();
    for needed in [
        "mcp__ticket-settle__clear",
        "## Hand-over <name>",
        "The ticket goes on",
        "`/settle`",
    ] {
        assert!(
            section.contains(needed),
            "the Settle section lacks {needed}"
        );
    }
    assert!(
        !section.contains("settled ticket") && !section.contains("Resume <"),
        "the section must not call the ticket finished, nor show angle brackets after Resume"
    );
}
#[test]
fn only_the_tests_skill_says_red_first() {
    let phrases = [
        "see it fail",
        "seen failing",
        "see the test fail",
        "watch the test fail",
        "passes before the",
        "passes both ways",
        "break the fix",
    ];
    for tree in trees() {
        for path in files(&tree) {
            // the small skills' examples only load the shipped one
            if path.extension().is_none_or(|ext| ext != "md")
                || path.ends_with("THIN-SKILL.example.md")
            {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            let low = body(&text).to_lowercase();
            let held: Vec<_> = phrases.iter().filter(|p| low.contains(**p)).collect();
            if path.starts_with(tree.join("prw-tests")) {
                assert!(
                    !held.is_empty(),
                    "{} holds no red-first text",
                    path.display()
                );
            } else {
                assert!(
                    held.is_empty(),
                    "{} repeats {held:?}: the tests skill owns it",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn pr_implement_and_pr_fix_read_one_rules_file() {
    for tree in trees() {
        let rules = tree.join("prw-pr-implement/references/rules.md");
        let shared = fs::read_to_string(&rules).expect("the shared rules file");
        let fix = fs::read_to_string(tree.join("prw-pr-fix/SKILL.md")).unwrap();
        let implement = fs::read_to_string(tree.join("prw-pr-implement/SKILL.md")).unwrap();
        assert!(
            fix.contains("../prw-pr-implement/references/rules.md"),
            "{}",
            tree.display()
        );
        assert!(
            implement.contains("references/rules.md"),
            "{}",
            tree.display()
        );
        for line in shared.lines().filter(|line| line.len() > 40) {
            assert!(!fix.contains(line), "pr-fix repeats: {line}");
            assert!(!implement.contains(line), "pr-implement repeats: {line}");
        }
    }
}

/// The maintainer, 2026-11-06: an optional comment ("nit", "optional", "could", "consider") is done when small, else
/// answered, never skipped. A fix session reads the rule in the shared rules file.
#[test]
fn the_shared_rules_file_holds_the_optional_comment_rule() {
    for tree in trees() {
        let text = fs::read_to_string(tree.join("prw-pr-implement/references/rules.md")).unwrap();
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let rule = flat
            .split("- **")
            .find(|one| one.starts_with("An optional comment on an approved PR:**"))
            .unwrap_or_else(|| panic!("no optional comment rule in {}", tree.display()));
        let rule = rule.split(" - ").next().unwrap();
        for word in ["\"nit\"", "\"optional\"", "\"could\"", "\"consider\""] {
            assert!(rule.contains(word), "{}: {word}", tree.display());
        }
        for phrase in [
            "small and inside the ticket",
            "folded into the one commit and pushed as any fix",
            "Ask again asks the reviewer again, and Merge waits for it",
            "`\"not changed\"`",
            "the follow-up named",
            "the approval stands",
            "Never skipped without a reply",
        ] {
            assert!(rule.contains(phrase), "{}: {phrase}", tree.display());
        }
    }
}

/// The maintainer, 2026-11-06 (fix-beside-ticket): a public reply on the PR never names a session; it says what changes
/// or why not. A comment that is not this PR's goes back with `not-mine` and its id.
#[test]
fn the_fix_skill_keeps_a_public_reply_free_of_sessions_and_hands_a_comment_back_by_its_id() {
    for tree in trees() {
        let text = fs::read_to_string(tree.join("prw-pr-fix/SKILL.md")).unwrap();
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for phrase in [
            "A reply on GitHub is public: it never names a session",
            "\"Fixed in the next push\"",
            "settled $REPO $PR <c-id> not-mine \"<why>\"",
        ] {
            assert!(flat.contains(phrase), "{}: {phrase}", tree.display());
        }
    }
}
/// Errors c32b49c765af, 5161ab46e874 (2026-11-10): a fix session read "the temp folder" as `/tmp`, the guard refused
/// the Write, and the description went into the worktree. The guard opens only the session's own scratchpad
/// (`Limits::is_own_scratchpad`), so every skill names that folder, in one wording, and says `/tmp` is refused.
#[test]
fn no_skill_says_the_temp_folder_and_the_session_skills_name_the_scratchpad() {
    const SCRATCHPAD: &str =
        "your session's scratchpad folder (your system prompt names it; `/tmp` itself is refused)";
    for tree in trees() {
        for file in files(&tree) {
            if file.file_name().is_some_and(|name| name == "SKILL.md") {
                let text = fs::read_to_string(&file).unwrap().to_lowercase();
                let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
                for vague in ["temp folder", "temporary folder", "temp directory"] {
                    assert!(
                        !flat.contains(vague),
                        "{}: \"{vague}\" names no folder the guard opens",
                        file.display()
                    );
                }
            }
        }
        for skill in ["prw-pr-fix", "prw-pr-implement", "prw-pr-check"] {
            let text = fs::read_to_string(tree.join(skill).join("SKILL.md")).unwrap();
            let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(flat.contains(SCRATCHPAD), "{skill}: {SCRATCHPAD}");
        }
    }
}

/// The maintainer, 2026-11-06: "let pr-fix sessions load verify-changes too andn integrate it into prw-watch then as
/// prw-verify-changes and customization remain in verify-changes". The general checks ship as `prw-verify-changes`,
/// with nothing of a team or a repo in it; the sessions that run builds may load it and the user's `verify-changes`.
#[test]
fn prw_verify_changes_ships_the_general_checks_and_the_build_sessions_load_it() {
    let text = fs::read_to_string(skills().join("prw-verify-changes/SKILL.md")).unwrap();
    assert!(text.contains("name: prw-verify-changes\n"));
    let head = text.split("\n---\n").next().unwrap();
    let description = head
        .lines()
        .find(|l| l.starts_with("description:"))
        .unwrap();
    assert!(
        description.len() <= 400,
        "description is {} chars",
        description.len()
    );
    assert!(description.contains("verify-changes"), "{description}");
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for phrase in [
        "smallest sufficient check",
        "Run it once",
        "Read the log, not the exit code",
        "Surefire reports are stale",
        "wrong branch",
        "Don't edit the tree while a build runs",
        "Never two test runs at once",
        "BUILD SUCCESS|BUILD FAILURE",
        "cargo nextest run",
        "cargo test --doc",
        "A timeout under load is not yet a failure",
        "-pl <module> -am",
    ] {
        assert!(flat.contains(phrase), "prw-verify-changes lacks: {phrase}");
    }
    let lower = text.to_lowercase();
    // the company words are the strings check's (prw-dev run strings): these are the generic ones a skill for any repo does not name
    for name in [
        "trading".to_string(),
        "event-schemas".to_string(),
        "nextest.toml".to_string(),
    ] {
        assert!(!lower.contains(&name), "prw-verify-changes names {name}");
    }

    for skill in ["prw-pr-fix", "prw-pr-implement", "prw-pr-check"] {
        let text = fs::read_to_string(skills().join(skill).join("SKILL.md")).unwrap();
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("`prw-verify-changes`") && flat.contains("`verify-changes`"),
            "{skill} does not point at prw-verify-changes and verify-changes"
        );
    }
    let fix = fs::read_to_string(skills().join("prw-pr-fix/SKILL.md")).unwrap();
    let fix = fix.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        fix.contains(
            "writing-std and prw-verify-changes, and your user's verify-changes when it exists"
        ) && fix.contains("No other skill loads"),
        "pr-fix's list of skills"
    );

    let s = Sandbox::new(PRW);
    for kind in ["fix", "check", "build"] {
        let run = s.prw(&["guard", "words", kind, "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let held = run.json()["skills"].to_string();
        for name in ["prw-verify-changes", "verify-changes"] {
            assert!(
                held.contains(&format!("\"{name}\"")),
                "{kind} may not load {name}: {held}"
            );
        }
    }
}

#[test]
fn new_skills_are_short_and_loadable() {
    for tree in trees() {
        for name in ["prw-tests", "prw-diagnose"] {
            let text = fs::read_to_string(tree.join(name).join("SKILL.md"))
                .unwrap_or_else(|_| panic!("{name} in {}", tree.display()));
            assert!(text.contains(&format!("name: {name}\n")));
            let head = text.split("\n---\n").next().unwrap();
            let long: usize = head
                .lines()
                .filter(|l| l.starts_with("description:") || l.starts_with("when_to_use:"))
                .map(str::len)
                .sum();
            assert!(long <= 350 + 30, "{name} description is {long} chars");
        }
    }
    let s = Sandbox::new(PRW);
    for (kind, names) in [
        ("fix", vec!["prw-tests", "prw-diagnose"]),
        ("check", vec!["prw-tests", "prw-diagnose"]),
        ("build", vec!["prw-tests", "prw-diagnose"]),
        ("plan", vec!["prw-tests"]),
    ] {
        let run = s.prw(&["guard", "words", kind, "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let held = run.json()["skills"].to_string();
        for name in names {
            assert!(
                held.contains(&format!("\"{name}\"")),
                "{kind} may not load {name}: {held}"
            );
        }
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

fn pr_review() -> PathBuf {
    skills().join("prw-pr-review")
}

const CHECKLIST: &str = "references/checklist.md";

/// A file's text with each run of white space as one space: a phrase the file wraps is still found.
fn flat(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The review's core stays short: its steps are read from `references/` one at a time (item pr-review-two-checks).
#[test]
fn pr_review_core_is_short_and_names_files_that_exist() {
    let core = fs::read_to_string(pr_review().join("SKILL.md")).unwrap();
    assert!(
        core.lines().count() <= 200,
        "SKILL.md is {} lines",
        core.lines().count()
    );
    let named: BTreeSet<String> = tokens(&core)
        .into_iter()
        .filter_map(|token| token.strip_prefix("references/"))
        .map(String::from)
        .collect();
    assert!(named.len() >= 8, "the core names {named:?}");
    for file in &named {
        assert!(
            pr_review().join("references").join(file).is_file(),
            "SKILL.md names references/{file}, which is not there"
        );
    }
    for entry in fs::read_dir(pr_review().join("references"))
        .unwrap()
        .flatten()
    {
        let file = entry.file_name().to_string_lossy().into_owned();
        assert!(
            named.contains(&file),
            "references/{file} is named by no step"
        );
    }
}

/// Every rule of the review as it was before the rebuild has a row in `shapes/pr_review_rules.txt`: where it lives
/// now (a phrase its file holds), or why it is gone. A row names the DECISIONS entry that governs it.
#[test]
fn every_pr_review_rule_has_a_place() {
    let table = include_str!("shapes/pr_review_rules.txt");
    let decisions =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DECISIONS.md"))
            .unwrap();
    let checklist = flat(&pr_review().join(CHECKLIST));
    let mut rows = 0;
    for line in table
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cells: Vec<&str> = line.splitn(5, " | ").collect();
        let [rule, decision, file, phrase, shows] = cells[..] else {
            panic!("a row is `rule | decision | file | phrase | shows`: {line}");
        };
        rows += 1;
        match shows.strip_prefix("github: ") {
            Some(line) => assert!(checklist.contains(line), "{rule}: {CHECKLIST} lacks {line}"),
            None if shows == "github" => assert!(
                file == CHECKLIST,
                "{rule}: a break shows on GitHub, and {CHECKLIST} has no line for it"
            ),
            None => assert_eq!(
                shows, "local",
                "{rule}: the last cell is local, github or github: <its line in {CHECKLIST}>"
            ),
        }
        if decision != "-" {
            assert!(
                decisions.contains(&format!("- **{decision}"))
                    || decisions.contains(&format!("- **[{decision}")),
                "{rule}: no DECISIONS entry starts with {decision}"
            );
        }
        if file == "gone" {
            assert!(
                phrase.split(' ').count() >= 4,
                "{rule}: a gone rule says why"
            );
        } else {
            assert!(
                flat(&pr_review().join(file)).contains(phrase),
                "{rule}: {file} lacks {phrase}"
            );
        }
    }
    assert!(rows >= 40, "{rows} rows");
}

#[test]
fn pr_review_names_the_two_checks() {
    let mut text = String::new();
    for file in files(&pr_review()) {
        if file.extension().is_some_and(|ext| ext == "md") {
            text.push_str(&flat(&file));
        }
    }
    for needed in [
        "Spec check",
        "Standards check",
        "possible",
        "Blast radius",
        "not run",
        "two-edit test",
    ] {
        assert!(text.contains(needed), "the review lacks {needed}");
    }
}

/// The first line of a bash block that only a session with a shell of its own runs (a redirect, a variable): the
/// guard's one plain command per call has neither, so the block is not asked.
const OWN_SHELL: &str = "# With a shell of your own";

/// What the guard's reading of a command (`Words::split`) says when it refuses one.
const NOT_PLAIN: [&str; 4] = [
    "one plain command per call",
    "is expanded by the shell",
    "a quote is not closed",
    "the command is empty",
];

/// The names a skill tells a session to fill in before it runs a command (`$REPO`, `"$PWD"`), a longer one before
/// the one it starts with.
const FILLED_IN: [&str; 11] = [
    "$PATH_IN_REPO",
    "$TICKETS",
    "$BRANCH",
    "$JOB_ID",
    "$RUN_ID",
    "$REPO",
    "$WORK",
    "$KEY",
    "$PWD",
    "$PR",
    "$ME",
];

/// A skill's line as a session runs it: each `<word>` and each name of `FILLED_IN` filled with a plain word, a `[…]`
/// optional part and a trailing `# comment` dropped.
fn as_run(line: &str) -> String {
    let named = FILLED_IN
        .iter()
        .fold(line.to_string(), |text, name| text.replace(name, "x"));
    let mut filled = String::new();
    let mut rest = named.as_str();
    while let Some(at) = rest.find('<') {
        filled.push_str(&rest[..at]);
        let inner = &rest[at + 1..];
        match inner.find('>') {
            Some(end)
                if inner.starts_with(char::is_alphabetic)
                    && !inner[..end].contains(['<', '&', ';'])
                    // `<jar|folder>` is one of two words; a pipe has spaces round it
                    && !(inner[..end].contains('|') && inner[..end].contains(' ')) =>
            {
                filled.push('x');
                rest = &inner[end + 1..];
            }
            _ => {
                filled.push('<');
                rest = inner;
            }
        }
    }
    filled.push_str(rest);

    let mut run = String::new();
    let (mut quote, mut depth, mut gap) = (None, 0, true);
    for c in filled.chars() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '[') if gap || depth > 0 => depth += 1,
            (None, ']') if depth > 0 => {
                depth -= 1;
                gap = false;
                continue;
            }
            (None, '#') if gap && depth == 0 => break,
            (None, _) => {}
        }
        if depth == 0 {
            run.push(c);
        }
        gap = c.is_whitespace();
    }
    run.trim().to_string()
}

/// Seen 2026-11-11: a fix session copied a grep from `prw-verify-changes` and the guard refused it ("a $ or backtick
/// inside double quotes is expanded by the shell"). The guard reads one plain command per call, so each line of a
/// skill's bash block is one: no pipe, `&&`, `;`, redirect, `$` or line that goes on with `\`.
#[test]
fn a_session_can_run_every_command_its_skill_teaches() {
    let (s, folder) = world();
    // a review session runs no build, so no line waits for the computer as a build does
    let review = limits("review", &folder, &[]);
    let (mut asked, mut refused) = (0, Vec::new());
    for path in files(&skills()) {
        if path.extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        // None outside a block; inside one, whether the session runs it
        let mut block: Option<bool> = None;
        let mut before = "";
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            let opens = before.starts_with("```bash");
            before = line;
            if line.starts_with("```") {
                block = line.starts_with("```bash").then_some(true);
                continue;
            }
            if opens && line.starts_with(OWN_SHELL) {
                block = Some(false);
            }
            let command = as_run(line);
            if block != Some(true) || command.is_empty() {
                continue;
            }
            asked += 1;
            let why = if command.ends_with('\\') {
                "a command is one line".to_string()
            } else {
                bash(&s, &review, &folder, &command).err
            };
            if command.ends_with('\\') || NOT_PLAIN.iter().any(|one| why.contains(one)) {
                refused.push(format!(
                    "{}:{}: {line}\n    {}",
                    path.display(),
                    at + 1,
                    why.trim()
                ));
            }
        }
    }
    assert!(asked > 40, "only {asked} lines asked");
    assert!(
        refused.is_empty(),
        "the guard refuses {} lines a skill teaches:\n{}",
        refused.len(),
        refused.join("\n")
    );
}

/// The first PR's session leaves "No: not yet" under For QA, and PR Watch reads exactly that line as an empty note: the
/// skill that tells the session names the code's words.
#[test]
fn the_implement_skill_writes_the_words_the_empty_note_check_reads() {
    for tree in trees() {
        let text = fs::read_to_string(tree.join("prw-pr-implement/SKILL.md")).unwrap();
        assert!(
            text.contains(&format!("exactly \"{}\"", prw_tickets::QA_NOT_YET)),
            "the skill does not name {:?} as the first PR's For QA",
            prw_tickets::QA_NOT_YET
        );
    }
}

/// A session-only skill is seen in the plugin folder beside the other session-only skills, so a `../<skill>/` link
/// in it names a file there only when that skill is session-only too (else a read is refused as outside the folders).
#[test]
fn a_session_only_skill_links_only_to_session_only_skills() {
    let session_only = prw_core::paths::SESSION_ONLY;
    let tree = skills();
    for name in session_only {
        for file in files(&tree.join(name)) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            for link in text.split("../").skip(1) {
                let target = link.split('/').next().unwrap_or_default();
                assert!(
                    session_only.contains(&target),
                    "{} links to ../{target}/, which is not session-only",
                    file.display()
                );
            }
        }
    }
}
