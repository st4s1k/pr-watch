//! Your instructions: your own files, skills and texts on top of pr-implement, set in Settings › Claude Code. Read in place
//! where the old app keeps them: `<state folder>/instructions/list.json` ({"items": [{"id", "where", "kind", "value"}]})
//! and a text's words beside it as `<name>.md`. A `where` of "" is every repo, else a watched repo's name.
//!
//! Settings changes them: add, edit and remove one file, skill or text. Each change runs under one lock on the kept
//! list (`instructions/list.json`, written whole), a text's words are its own `<name>.md` beside it, and each change
//! is one line in the settings log, so Activity shows it.
//!
//! The skill of Start in my session, picked in Settings › Tickets, is kept beside them in `instructions/mine.json`
//! ({"skill"}), one line in the settings log for each change.
use crate::InstructionsError;
use prw_core::config::Settings;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use prw_core::computer::Computer;
use prw_core::log::{self, Logs};
use prw_core::statedir::StateDir;

use serde_json::{json, Value};

const KINDS: [&str; 3] = ["file", "skill", "text"];
/// PR Watch's own skill: it always runs, never one of yours.
pub(crate) const OWN: &str = "prw-pr-implement";

/// One change at a time: Settings sends them one by one, and a list written whole must not lose another's.
static LOCK: Mutex<()> = Mutex::new(());

const WORDS_IN_NAME: usize = 5;
const NAME_LONGEST: usize = 48;
const PICK_FIRST: &str = "Pick your skill first: Settings › Tickets › Start in my session";

/// The instructions kept in `state_dir`.
pub struct Instructions<'a> {
    pub state_dir: &'a StateDir,
}

impl Instructions<'_> {
    fn folder(&self) -> PathBuf {
        self.state_dir.join("instructions")
    }

    fn text_path(&self, name: &str) -> PathBuf {
        self.folder().join(format!("{name}.md"))
    }

    fn text_of(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.text_path(name)).ok()
    }

    fn skill_file(name: &str) -> Option<PathBuf> {
        Some(
            Computer::user_dir()?
                .join(".claude/skills")
                .join(name)
                .join("SKILL.md"),
        )
    }

    /// The folder and the text of an installed skill, none when it is not installed.
    pub(crate) fn skill_text(name: &str) -> Option<(PathBuf, String)> {
        let file = Self::skill_file(name)?;
        let text = std::fs::read_to_string(&file).ok()?;
        Some((file.parent()?.to_path_buf(), text))
    }

    /// A file's path as written: `~/` is your home folder.
    fn expanded(value: &str) -> PathBuf {
        match (value.strip_prefix("~/"), Computer::user_dir()) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(value),
        }
    }

    /// Every instruction, in the order you added them; none before the first.
    pub(crate) fn items(&self) -> Vec<Value> {
        std::fs::read_to_string(self.folder().join("list.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|list| list["items"].as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|one| KINDS.contains(&one["kind"].as_str().unwrap_or("")))
            .collect()
    }

    /// The names of the skills installed in `~/.claude/skills`, but PR Watch's own.
    fn skills() -> Vec<String> {
        let Some(dir) =
            Self::skill_file("x").and_then(|file| file.parent()?.parent().map(Path::to_path_buf))
        else {
            return Vec::new();
        };
        let mut found: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name != OWN && Self::skill_file(name).is_some_and(|file| file.is_file()))
            .collect();
        found.sort();
        found
    }

    /// The words of what is missing from an instruction: "" while its file, skill or text is there.
    pub(crate) fn gone(&self, item: &Value) -> String {
        let value = item["value"].as_str().unwrap_or("");
        match item["kind"].as_str().unwrap_or("") {
            "file" if !Self::expanded(value).is_file() => {
                format!("your rules file is gone: {value}")
            }
            "skill" if !Self::skill_file(value).is_some_and(|file| file.is_file()) => {
                format!("your skill is gone: {value}")
            }
            "text" if self.text_of(value).is_none() => {
                format!("your rules text is gone: {value}.md")
            }
            _ => String::new(),
        }
    }

    /// GET /api/tickets/instructions: the list with each one's text, what is gone, whether its repo is still watched and
    /// its words (`words`: where it applies, its kind, what it says in a line and the places to pick), the watched repos,
    /// the installed skills and the skill of Start in my session.
    pub fn listed(&self) -> Value {
        let repos = self.repos();
        let shown: Vec<Value> = self
            .items()
            .into_iter()
            .map(|mut one| {
                let place = one["where"].as_str().unwrap_or("").to_string();
                one["gone"] = json!(self.gone(&one));
                one["watched"] = json!(place.is_empty() || repos.contains(&place));
                if one["kind"] == "text" {
                    one["text"] = json!(self
                        .text_of(one["value"].as_str().unwrap_or(""))
                        .unwrap_or_default());
                }
                one["words"] = Self::words(&one, &repos);
                one
            })
            .collect();
        json!({"items": shown, "repos": repos, "skills": Self::skills(), "mine": self.mine_shown()})
    }

    /// One instruction in the words Settings lists it with.
    fn words(one: &Value, repos: &[String]) -> Value {
        let kind = one["kind"].as_str().unwrap_or("");
        let value = one["value"].as_str().unwrap_or("");
        let shown = match kind {
            "skill" => format!("{value}, loaded at the start"),
            "text" => one["text"]
                .as_str()
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("")
                .to_string(),
            _ => value.to_string(),
        };
        let place = one["where"].as_str().unwrap_or("");
        let label = match kind {
            "file" => "File",
            "skill" => "Skill",
            _ => "Text",
        };
        json!({"place": if place.is_empty() { "Every repo" } else { place }, "kind": label, "shown": shown,
            "places": Self::places(one, repos)})
    }

    /// The places an instruction may apply to: every repo, each watched repo, and its own when that is no longer watched.
    pub(crate) fn places(one: &Value, repos: &[String]) -> Value {
        let mut places = vec![json!({"v": "", "l": "Every repo"})];
        places.extend(repos.iter().map(|repo| json!({"v": repo, "l": repo})));
        let place = one["where"].as_str().unwrap_or("");
        if !place.is_empty() && !repos.iter().any(|repo| repo == place) {
            places.push(json!({"v": place, "l": format!("{place} · not watched")}));
        }
        json!(places)
    }

    /// What the sorting turn reads of your instructions for every repo: a file's words, a text's words, and for a skill a
    /// line naming it (the turn opens it with the Skill tool). Why, when one is gone: the turn then waits.
    pub(crate) fn for_triage(&self) -> Result<String, InstructionsError> {
        let mut parts = Vec::new();
        for one in self
            .items()
            .into_iter()
            .filter(|one| one["where"].as_str().unwrap_or("").is_empty())
        {
            let why = self.gone(&one);
            if !why.is_empty() {
                return Err(InstructionsError::Refused(why));
            }
            parts.push(self.words_of(&one));
        }
        Ok(parts.join("\n\n"))
    }

    /// One instruction as words a turn or review reads: a file's words, a text's words, a skill's name.
    pub(crate) fn words_of(&self, one: &Value) -> String {
        let value = one["value"].as_str().unwrap_or("");
        match one["kind"].as_str().unwrap_or("") {
            "file" => std::fs::read_to_string(Self::expanded(value)).unwrap_or_default(),
            "skill" => format!("- Open the skill {value} with the Skill tool: its rules apply."),
            _ => self.text_of(value).unwrap_or_default(),
        }
    }

    /// What a private review reads of your instructions for `repo`: every repo's and the repo's own, each one's words;
    /// one that is gone, or a text for the story's session alone, is left out.
    pub(crate) fn for_review(&self, repo: &str) -> Vec<String> {
        self.items()
            .into_iter()
            .filter(|one| one["where"].as_str().unwrap_or("").is_empty() || one["where"] == repo)
            .filter(|one| self.gone(one).is_empty() && one["reach"] != "story")
            .map(|one| self.words_of(&one))
            .collect()
    }

    fn asked_text(asked: &Value, name: &str) -> String {
        asked[name].as_str().unwrap_or("").trim().to_string()
    }

    fn repos(&self) -> Vec<String> {
        Settings::of(self.state_dir)
            .watched()
            .into_iter()
            .map(|repo| repo.name)
            .collect()
    }

    /// (where, value) as asked, or why not in Settings' words. `was`: the repo before an edit, kept though no longer
    /// watched.
    fn checked(
        &self,
        asked: &Value,
        kind: &str,
        was: &str,
    ) -> Result<(String, String), InstructionsError> {
        let place = asked["where"].as_str().unwrap_or("").to_string();
        if !place.is_empty() && place != was && !self.repos().contains(&place) {
            return Err(InstructionsError::NotYourRepo(place.to_string()));
        }
        let value = Self::asked_text(asked, "value");
        if value.is_empty() {
            return Err(InstructionsError::Refused(
                match kind {
                    "file" => "Write the file's path",
                    "skill" => "Pick a skill",
                    _ => "Write the text",
                }
                .into(),
            ));
        }
        if kind == "file" && !(value.starts_with('/') || value.starts_with("~/")) {
            return Err(InstructionsError::Refused(
                "Write the file's whole path, from / or ~/".into(),
            ));
        }
        if kind == "file" && !Self::expanded(&value).is_file() {
            return Err(InstructionsError::Refused(format!("No file at {value}")));
        }
        if kind == "skill" && !Self::skills().contains(&value) {
            return Err(InstructionsError::NoSkill(value.to_string()));
        }
        Ok((place, value))
    }

    /// A new text's file name: its first words, made unique ("use-assertj-never-hamcrest", then "-2").
    fn name_for(&self, text: &str, taken: &[String]) -> String {
        let words: Vec<&str> = text.split_whitespace().take(WORDS_IN_NAME).collect();
        let mut base = String::new();
        for c in words.join(" ").to_lowercase().chars() {
            if c.is_ascii_alphanumeric() {
                base.push(c);
            } else if !base.ends_with('-') {
                base.push('-');
            }
        }
        let base: String = base.trim_matches('-').chars().take(NAME_LONGEST).collect();
        let base = if base.is_empty() { "text".into() } else { base };
        let (mut name, mut more) = (base.clone(), 1);
        while taken.contains(&name) || self.text_path(&name).exists() {
            more += 1;
            name = format!("{base}-{more}");
        }
        name
    }

    /// An instruction in the settings log's words: "file ~/Notes/rules.md (Every repo)".
    fn said(item: &Value) -> String {
        let place = item["where"].as_str().filter(|place| !place.is_empty());
        format!(
            "{} {} ({})",
            item["kind"].as_str().unwrap_or(""),
            item["value"].as_str().unwrap_or(""),
            place.unwrap_or("Every repo")
        )
    }

    fn write_text(&self, name: &str, words: &str) -> Result<(), InstructionsError> {
        std::fs::write(self.text_path(name), format!("{}\n", words.trim_end()))
            .map_err(|why| InstructionsError::Refused(format!("{name}.md is not saved: {why}")))
    }

    /// `how` on the kept list under the lock, the list written back, the line it returns in the settings log.
    fn change(
        &self,
        how: impl FnOnce(&mut Vec<Value>) -> Result<String, InstructionsError>,
    ) -> Result<(), InstructionsError> {
        let _one = LOCK.lock().unwrap_or_else(|held| held.into_inner());
        std::fs::create_dir_all(self.folder()).map_err(|why| InstructionsError::Io {
            step: "your instructions are not saved",
            why,
        })?;
        let mut kept = self.items();
        let line = how(&mut kept)?;
        let list = self.folder().join("list.json");
        let temp = list.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&json!({"items": kept})).map_err(|why| {
            InstructionsError::Json {
                step: "your instructions are not saved",
                why,
            }
        })?;
        std::fs::write(&temp, format!("{text}\n"))
            .and_then(|()| std::fs::rename(&temp, &list))
            .map_err(|why| {
                InstructionsError::Refused(format!("your instructions are not saved: {why}"))
            })?;
        Logs::new(self.state_dir).line(
            log::SETTINGS,
            &format!("config changed: your instructions: {line}"),
        );
        Ok(())
    }

    fn position(kept: &[Value], asked: &Value) -> Result<usize, InstructionsError> {
        kept.iter()
            .position(|one| one["id"] == asked["id"] && !asked["id"].is_null())
            .ok_or_else(|| {
                InstructionsError::Refused(
                    "That instruction is gone already: Settings shows the list again".into(),
                )
            })
    }

    /// Add a file, a skill or a text ({"kind", "where", "value"}; a text's "value" is its words), at the list's end.
    pub fn add(&self, asked: &Value) -> Result<(), InstructionsError> {
        let kind = Self::asked_text(asked, "kind");
        if !KINDS.contains(&kind.as_str()) {
            return Err(InstructionsError::Refused(format!(
                "No kind {kind}: {}",
                KINDS.join(", ")
            )));
        }
        self.change(|kept| {
            let (place, mut value) = self.checked(asked, &kind, "")?;
            if kind == "text" {
                let taken: Vec<String> = kept
                    .iter()
                    .filter(|one| one["kind"] == "text")
                    .filter_map(|one| one["value"].as_str().map(String::from))
                    .collect();
                let name = self.name_for(&value, &taken);
                self.write_text(&name, &value)?;
                value = name;
            }
            let id = kept
                .iter()
                .filter_map(|one| one["id"].as_i64())
                .max()
                .unwrap_or(0)
                + 1;
            let item = json!({"id": id, "where": place, "kind": kind, "value": value});
            let line = format!("{} added", Self::said(&item));
            kept.push(item);
            Ok(line)
        })
    }

    /// Edit one ({"id", "where", "value"}): its kind stays, and a text's words go to its file.
    pub fn edit(&self, asked: &Value) -> Result<(), InstructionsError> {
        self.change(|kept| {
            let at = Self::position(kept, asked)?;
            let item = &mut kept[at];
            let kind = item["kind"].as_str().unwrap_or("").to_string();
            let was = item["where"].as_str().unwrap_or("").to_string();
            let (place, mut value) = self.checked(asked, &kind, &was)?;
            if kind == "text" {
                let name = item["value"].as_str().unwrap_or("").to_string();
                self.write_text(&name, &value)?;
                value = name;
            }
            item["where"] = json!(place);
            item["value"] = json!(value);
            Ok(format!("{} edited", Self::said(item)))
        })
    }

    /// × on one ({"id"}): it goes, and a text's file with it.
    pub fn remove(&self, asked: &Value) -> Result<(), InstructionsError> {
        self.change(|kept| {
            let item = kept.remove(Self::position(kept, asked)?);
            if item["kind"] == "text" {
                let _ = std::fs::remove_file(self.text_path(item["value"].as_str().unwrap_or("")));
            }
            Ok(format!("{} removed", Self::said(&item)))
        })
    }

    fn mine_file(&self) -> PathBuf {
        self.folder().join("mine.json")
    }

    /// The skill picked, "" for none.
    fn mine_picked(&self) -> String {
        std::fs::read_to_string(self.mine_file())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|kept| kept["skill"].as_str().map(String::from))
            .unwrap_or_default()
    }

    /// Settings' row: {"skill", "gone": its words when it is no longer installed, else "", "choices": [[value, words]],
    /// "said": `gone` with a capital}. The choices are None, each installed skill and the pick when it is gone.
    pub fn mine_shown(&self) -> Value {
        let skill = self.mine_picked();
        let missing = if skill.is_empty() {
            String::new()
        } else {
            self.gone(&json!({"kind": "skill", "value": skill}))
        };
        let skills = Self::skills();
        let mut choices = vec![json!(["", "None"])];
        choices.extend(skills.iter().map(|name| json!([name, name])));
        if !skill.is_empty() && !skills.contains(&skill) {
            choices.push(json!([skill, format!("{skill} · gone")]));
        }
        let mut first = missing.chars();
        let said = first.next().map_or(String::new(), |c| {
            c.to_uppercase().collect::<String>() + first.as_str()
        });
        json!({"skill": skill, "gone": missing, "choices": choices, "said": said})
    }

    /// Settings' pick ({"skill"}, "" for none): refused for a skill that is not installed.
    pub fn choose_mine(&self, asked: &Value) -> Result<(), InstructionsError> {
        let skill = asked["skill"].as_str().unwrap_or("").trim().to_string();
        if !skill.is_empty() && !Self::skills().contains(&skill) {
            return Err(InstructionsError::NoSkill(skill.to_string()));
        }
        if self.mine_picked() == skill {
            return Ok(());
        }
        std::fs::create_dir_all(self.folder())
            .and_then(|()| std::fs::write(self.mine_file(), json!({"skill": skill}).to_string()))
            .map_err(|why| InstructionsError::Refused(format!("your pick is not saved: {why}")))?;
        let said = if skill.is_empty() { "none" } else { &skill };
        Logs::new(self.state_dir).line(
            log::SETTINGS,
            &format!("config changed: Start in my session: {said}"),
        );
        Ok(())
    }

    /// The skill Start in my session opens, or why it cannot: none picked, or the one picked is no longer installed.
    pub fn mine_usable(&self) -> Result<String, InstructionsError> {
        let skill = self.mine_picked();
        if skill.is_empty() {
            return Err(InstructionsError::Refused(PICK_FIRST.into()));
        }
        let missing = self.gone(&json!({"kind": "skill", "value": skill}));
        if missing.is_empty() {
            return Ok(skill);
        }
        let mut first = missing.chars();
        Err(InstructionsError::Refused(
            first.next().map_or(String::new(), |letter| {
                letter.to_uppercase().collect::<String>() + first.as_str()
            }),
        ))
    }
}

#[cfg(test)]
#[path = "tests/instructions.rs"]
mod tests;
