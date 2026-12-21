use super::*;
use crate::kinds::spec;

const WORDS: [(StepKind, &[&str]); 6] = [
    (
        StepKind::Build,
        &[
            "ticket-workflow step",
            "ticket-workflow pr-staged",
            "ticket-workflow jira comment",
            "ticket-workflow jira transition",
        ],
    ),
    (StepKind::Review, &["self-start", "self-end"]),
    (
        StepKind::Others,
        &["start-pass", "end-pass", "review claim", "review release"],
    ),
    (
        StepKind::Fix,
        &["ticket-workflow fixes-staged", "ticket-workflow settled"],
    ),
    (
        StepKind::Conflict,
        &[
            "ticket-workflow conflicts-solved",
            "ticket-workflow conflicts-call",
        ],
    ),
    (
        StepKind::Check,
        &["ticket-workflow check-staged", "ticket-workflow check-call"],
    ),
];

fn words_in(text: &str, binary: &str) -> Vec<String> {
    let prefix = format!("`{binary} ");
    text.split(&prefix)
        .skip(1)
        .filter_map(|rest| rest.split([' ', '`']).next())
        .map(String::from)
        .collect()
}

#[test]
fn every_frame_names_its_kinds_binary_never_prw() {
    for kind in Kind::ALL {
        for private in [true, false] {
            let Some(step) = StepKind::of(kind, private) else {
                continue;
            };
            let text = Frame { step, kind }.text("own");
            assert!(
                !text.contains("`prw "),
                "{kind:?} {step:?} still names `prw `"
            );
            if !text.is_empty() {
                assert!(
                    !words_in(&text, kind.binary()).is_empty(),
                    "{kind:?} {step:?} does not name `{}`",
                    kind.binary()
                );
            }
        }
    }
}

#[test]
fn every_word_a_frame_names_is_a_word_of_the_kind_that_loads_it() {
    for kind in Kind::ALL {
        for private in [true, false] {
            let Some(step) = StepKind::of(kind, private) else {
                continue;
            };
            let words: Vec<&str> = spec(kind)
                .words
                .iter()
                .map(|word| word.name.as_str())
                .collect();
            for word in words_in(&Frame { step, kind }.text("own"), kind.binary()) {
                assert!(
                    words.contains(&word.as_str()),
                    "{kind:?} {step:?}: {} {word}",
                    kind.binary()
                );
            }
        }
    }
}

#[test]
fn no_skill_holds_a_start_or_end_word() {
    let skills = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../skills-prw");
    for name in [
        "prw-pr-implement",
        "prw-pr-review",
        "prw-pr-fix",
        "prw-pr-conflict",
        "prw-pr-check",
        "prw-ticket-workflow",
    ] {
        let text = std::fs::read_to_string(format!("{skills}/{name}/SKILL.md")).unwrap();
        for (step, words) in WORDS {
            for word in words {
                assert!(!text.contains(word), "{name} holds {word} of {step:?}");
            }
        }
    }
}

#[test]
fn each_frame_names_its_own_words() {
    for (step, words) in WORDS {
        let text = Frame {
            step,
            kind: Kind::Fix,
        }
        .text("own");
        for word in words.iter().filter(|word| !word.starts_with("review ")) {
            assert!(text.contains(word), "{step:?}: {word}");
        }
    }
}

#[test]
fn no_skill_names_the_start_files_an_older_pr_watch_wrote() {
    let skills = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../skills-prw");
    for name in ["prw-pr-implement", "prw-ticket-workflow"] {
        let text = std::fs::read_to_string(format!("{skills}/{name}/SKILL.md")).unwrap();
        for old in ["instructions.md", "instructions-shared.md", "skills.md"] {
            assert!(!text.contains(old), "{name} names {old}");
        }
    }
}
