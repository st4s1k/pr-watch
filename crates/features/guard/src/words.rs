//! A kind's table as the session sees it: the permission rules of its launch and the "Your words" block of its first
//! prompt. Both come from the same table, so they say the same.
use serde_json::{json, Value};

use prw_core::paths;

use prw_core::session::Kind;
use prw_core::wire::{json, usage, Args, Reply};

use crate::kinds::{self, spec};
use crate::reads;

const ENDING: &str = "Run one plain command per call, no pipe, && or $(…).";

/// The words of one kind of session, as its launch and its first prompt tell them.
pub struct KindWords(pub Kind);

impl KindWords {
    /// The name a session calls a skill by: Claude Code names a session-only skill after its plugin
    /// (`prw:prw-pr-fix`), and a permission rule matches only that name. A skill of the user's own keeps its bare name.
    pub fn skill_name(skill: &str) -> String {
        if paths::SESSION_ONLY.contains(&skill) {
            format!("prw:{skill}")
        } else {
            skill.to_string()
        }
    }

    /// The names a session may call a skill by: `skill_name`, and for a shipped `prw-` skill that is not session-only
    /// also the plain name, the user's own small skill that loads it.
    fn names(skill: &str) -> Vec<String> {
        let mut names = vec![Self::skill_name(skill)];
        if let Some(plain) = skill.strip_prefix("prw-") {
            if !paths::SESSION_ONLY.contains(&skill) {
                names.push(plain.to_string());
            }
        }
        names
    }

    /// The permission rules of the kind's launch.
    pub fn permissions(&self) -> Vec<String> {
        let spec = spec(self.0);
        let mut rules: Vec<String> = spec
            .words
            .iter()
            .flat_map(|word| word.commands())
            .map(|command| format!("Bash({command}:*)"))
            .collect();
        rules.extend(spec.gh.iter().map(|read| format!("Bash(gh {read}:*)")));
        rules.extend(reads::READS.iter().map(|read| format!("Bash({read}:*)")));
        rules.extend(reads::CHECKS.iter().map(|check| format!("Bash({check}:*)")));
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
                .flat_map(|skill| Self::names(skill))
                .map(|name| format!("Skill({name})")),
        );
        rules.extend(
            spec.web
                .iter()
                .map(|site| format!("WebFetch(domain:{site})")),
        );
        rules
    }

    /// The block of the first prompt: one line per way to run a word.
    pub fn block(&self) -> String {
        let mut text = String::from("Your words:\n");
        for word in spec(self.0).words {
            for command in word.commands() {
                text.push_str(&format!("- `{command}`: {}\n", word.says));
            }
        }
        text.push_str(ENDING);
        text.push('\n');
        text
    }

    fn table(&self) -> Value {
        let spec = spec(self.0);
        json!({
            "kind": self.0.word(),
            "words": spec.words.iter().map(|w| json!({"name": w.name.as_str(), "forms": w.forms, "says": w.says})).collect::<Vec<_>>(),
            "skills": spec.skills.iter().flat_map(|skill| Self::names(skill)).collect::<Vec<_>>(),
            "permissions": self.permissions(),
            "block": self.block(),
        })
    }

    /// `prw guard words <kind> [--json]`: the kind's table, and the block of its first prompt.
    pub fn kind_words(args: &Args, kind: &str) -> Reply {
        let kind = kinds::parse(kind)
            .ok_or_else(|| usage(format!("{kind} is no kind of session: {}", kinds::names())))?;
        let words = KindWords(kind);
        if args.json() {
            return Ok(json(words.table()));
        }
        Ok(words.block())
    }
}
