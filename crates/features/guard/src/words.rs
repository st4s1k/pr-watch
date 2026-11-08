//! A kind's table as the session sees it: the permission rules of its launch and the "Your words" block of its first
//! prompt. Both come from the same table, so they say the same.
use serde_json::{json, Value};

use prw_core::paths;

use crate::kinds::{Kind, Word};

const ENDING: &str = "Run one plain command per call, no pipe, && or $(…).";
/// The commands every kind has besides its words.
const READS: [&str; 11] = [
    "ls", "cat", "head", "tail", "wc", "grep", "rg", "find", "diff", "stat", "tree",
];

/// Each way to run a word: `prw read pr`, or `prw ack` where it runs bare.
pub fn commands(word: &Word) -> Vec<String> {
    word.forms
        .iter()
        .map(|form| match *form {
            "" => format!("prw {}", word.name),
            form => format!("prw {} {form}", word.name),
        })
        .collect()
}

/// The name a session calls a skill by: Claude Code names a session-only skill after its plugin (`prw:pr-fix`), and a
/// permission rule matches only that name. A skill of the user's own keeps its bare name.
pub fn skill_name(skill: &str) -> String {
    if paths::SESSION_ONLY.contains(&skill) {
        format!("prw:{skill}")
    } else {
        skill.to_string()
    }
}

/// The permission rules of a kind's launch.
pub fn permissions(kind: Kind) -> Vec<String> {
    let spec = kind.spec();
    let mut rules: Vec<String> = spec
        .words
        .iter()
        .flat_map(commands)
        .map(|command| format!("Bash({command}:*)"))
        .collect();
    rules.extend(spec.gh.iter().map(|read| format!("Bash(gh {read}:*)")));
    rules.extend(READS.iter().map(|read| format!("Bash({read}:*)")));
    rules.extend(
        ["git diff", "git log", "git show", "git status"]
            .iter()
            .map(|read| format!("Bash({read}:*)")),
    );
    rules.extend(
        spec.git_writes
            .iter()
            .map(|sub| format!("Bash(git {sub}:*)")),
    );
    rules.extend(
        spec.skills
            .iter()
            .map(|skill| format!("Skill({})", skill_name(skill))),
    );
    rules.extend(
        spec.web
            .iter()
            .map(|site| format!("WebFetch(domain:{site})")),
    );
    rules
}

/// The block of the first prompt: one line per way to run a word.
pub fn block(kind: Kind) -> String {
    let mut text = String::from("Your words:\n");
    for word in kind.spec().words {
        for command in commands(word) {
            text.push_str(&format!("- `{command}`: {}\n", word.says));
        }
    }
    text.push_str(ENDING);
    text.push('\n');
    text
}

pub fn table(kind: Kind) -> Value {
    let spec = kind.spec();
    json!({
        "kind": spec.name,
        "words": spec.words.iter().map(|w| json!({"name": w.name, "forms": w.forms, "says": w.says})).collect::<Vec<_>>(),
        "skills": spec.skills.iter().map(|skill| skill_name(skill)).collect::<Vec<_>>(),
        "permissions": permissions(kind),
        "block": block(kind),
    })
}
