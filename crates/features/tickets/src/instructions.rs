//! Your instructions: your own files, skills and texts on top of pr-implement, set in Settings › Claude Code. Read in place
//! where the old app keeps them: `<state folder>/instructions/list.json` ({"items": [{"id", "where", "kind", "value"}]})
//! and a text's words beside it as `<name>.md`. A `where` of "" is every repo, else a watched repo's name.
use crate::InstructionsError;
use prw_core::config::Settings;
use std::path::{Path, PathBuf};

use prw_core::machine;
use prw_core::statedir::StateDir;

use crate::mine;
use serde_json::{json, Value};

pub(crate) const KINDS: [&str; 3] = ["file", "skill", "text"];
/// PR Watch's own skill: it always runs, never one of yours.
pub(crate) const OWN: &str = "prw-pr-implement";

pub(crate) fn folder(state_dir: &StateDir) -> PathBuf {
    state_dir.join("instructions")
}

pub(crate) fn text_path(state_dir: &StateDir, name: &str) -> PathBuf {
    folder(state_dir).join(format!("{name}.md"))
}

fn text_of(state_dir: &StateDir, name: &str) -> Option<String> {
    std::fs::read_to_string(text_path(state_dir, name)).ok()
}

fn skill_file(name: &str) -> Option<PathBuf> {
    Some(
        machine::user_dir()?
            .join(".claude/skills")
            .join(name)
            .join("SKILL.md"),
    )
}

/// The folder and the text of an installed skill, none when it is not installed.
pub(crate) fn skill_text(name: &str) -> Option<(PathBuf, String)> {
    let file = skill_file(name)?;
    let text = std::fs::read_to_string(&file).ok()?;
    Some((file.parent()?.to_path_buf(), text))
}

/// A file's path as written: `~/` is your home folder.
pub(crate) fn expanded(value: &str) -> PathBuf {
    match (value.strip_prefix("~/"), machine::user_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(value),
    }
}

/// Every instruction, in the order you added them; none before the first.
pub(crate) fn items(state_dir: &StateDir) -> Vec<Value> {
    std::fs::read_to_string(folder(state_dir).join("list.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|list| list["items"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|one| KINDS.contains(&one["kind"].as_str().unwrap_or("")))
        .collect()
}

/// The names of the skills installed in `~/.claude/skills`, but PR Watch's own.
pub(crate) fn skills() -> Vec<String> {
    let Some(dir) = skill_file("x").and_then(|file| file.parent()?.parent().map(Path::to_path_buf))
    else {
        return Vec::new();
    };
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != OWN && skill_file(name).is_some_and(|file| file.is_file()))
        .collect();
    found.sort();
    found
}

/// The words of what is missing from an instruction: "" while its file, skill or text is there.
pub(crate) fn gone(state_dir: &StateDir, item: &Value) -> String {
    let value = item["value"].as_str().unwrap_or("");
    match item["kind"].as_str().unwrap_or("") {
        "file" if !expanded(value).is_file() => format!("your rules file is gone: {value}"),
        "skill" if !skill_file(value).is_some_and(|file| file.is_file()) => {
            format!("your skill is gone: {value}")
        }
        "text" if text_of(state_dir, value).is_none() => {
            format!("your rules text is gone: {value}.md")
        }
        _ => String::new(),
    }
}

/// GET /api/tickets/instructions: the list with each one's text, what is gone and whether its repo is still watched,
/// the watched repos, the installed skills and the skill of Start in my session.
pub fn listed(state_dir: &StateDir) -> Value {
    let repos: Vec<String> = Settings::of(state_dir)
        .watched()
        .into_iter()
        .map(|repo| repo.name)
        .collect();
    let shown: Vec<Value> = items(state_dir)
        .into_iter()
        .map(|mut one| {
            let place = one["where"].as_str().unwrap_or("").to_string();
            one["gone"] = json!(gone(state_dir, &one));
            one["watched"] = json!(place.is_empty() || repos.contains(&place));
            if one["kind"] == "text" {
                one["text"] = json!(
                    text_of(state_dir, one["value"].as_str().unwrap_or("")).unwrap_or_default()
                );
            }
            one
        })
        .collect();
    json!({"items": shown, "repos": repos, "skills": skills(), "mine": mine::shown(state_dir)})
}

/// What the sorting turn reads of your instructions for every repo: a file's words, a text's words, and for a skill a
/// line naming it (the turn opens it with the Skill tool). Why, when one is gone: the turn then waits.
pub(crate) fn for_triage(state_dir: &StateDir) -> Result<String, InstructionsError> {
    let mut parts = Vec::new();
    for one in items(state_dir)
        .into_iter()
        .filter(|one| one["where"].as_str().unwrap_or("").is_empty())
    {
        let why = gone(state_dir, &one);
        if !why.is_empty() {
            return Err(InstructionsError::Refused(why));
        }
        parts.push(words_of(state_dir, &one));
    }
    Ok(parts.join("\n\n"))
}

/// One instruction as words a turn or review reads: a file's words, a text's words, a skill's name.
pub(crate) fn words_of(state_dir: &StateDir, one: &Value) -> String {
    let value = one["value"].as_str().unwrap_or("");
    match one["kind"].as_str().unwrap_or("") {
        "file" => std::fs::read_to_string(expanded(value)).unwrap_or_default(),
        "skill" => format!("- Open the skill {value} with the Skill tool: its rules apply."),
        _ => text_of(state_dir, value).unwrap_or_default(),
    }
}

/// What a private review reads of your instructions for `repo`: every repo's and the repo's own, each one's words;
/// one that is gone, or a text for the story's session alone, is left out.
pub(crate) fn for_review(state_dir: &StateDir, repo: &str) -> Vec<String> {
    items(state_dir)
        .into_iter()
        .filter(|one| one["where"].as_str().unwrap_or("").is_empty() || one["where"] == repo)
        .filter(|one| gone(state_dir, one).is_empty() && one["reach"] != "story")
        .map(|one| words_of(state_dir, &one))
        .collect()
}
