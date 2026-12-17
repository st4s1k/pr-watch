use crate::atomicfile::{AtomicFile, LockScope};
use crate::learned::LearnedRules;
use crate::seen::Seen;
use crate::InstructionsError;
use prw_core::config::Settings;
use prw_guard::StepKind;
use std::path::{Path, PathBuf};

use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::log::{self, Logs, OrLog};
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;

use serde_json::{json, Value};

const KINDS: [&str; 3] = ["file", "skill", "text"];
const MODES: [&str; 2] = ["main", "append"];
const MAIN: &str = "main";
const APPEND: &str = "append";
pub const OWN: &str = "prw-pr-implement";

const WORDS_IN_NAME: usize = 5;
const NAME_LONGEST: usize = 48;
const PICK_FIRST: &str = "Pick your skill first: Settings › Tickets › Start in my session";

pub struct Instructions<'a> {
    pub state_dir: &'a StateDir,
}

pub struct Pieces {
    pub main: Option<Value>,
    pub appends: Vec<Value>,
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

    pub fn skill_text(name: &str) -> Option<(PathBuf, String)> {
        let file = Self::skill_file(name)?;
        let text = std::fs::read_to_string(&file).ok()?;
        Some((file.parent()?.to_path_buf(), text))
    }

    fn expanded(value: &str) -> PathBuf {
        match (value.strip_prefix("~/"), Computer::user_dir()) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(value),
        }
    }

    fn list_file(&self) -> PathBuf {
        self.folder().join("list.json")
    }

    fn rows(&self) -> Vec<Value> {
        std::fs::read_to_string(self.list_file())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|list| list["items"].as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|one| KINDS.contains(&one["kind"].as_str().unwrap_or("")))
            .collect()
    }

    fn unstepped(rows: &[Value]) -> bool {
        rows.iter().any(|one| one["step"].is_null())
    }

    fn migrated(&self) -> Vec<Value> {
        let mut rows = self.rows();
        if !Self::unstepped(&rows) {
            return rows;
        }
        let list = self.list_file();
        let before = list.with_extension("json.before-steps");
        if !before.exists() {
            let _ = std::fs::copy(&list, &before);
        }
        for one in rows.iter_mut().filter(|one| one["step"].is_null()) {
            one["step"] = json!(StepKind::Build.key());
            one["mode"] = json!(APPEND);
        }
        self.save(&rows).or_log("migrate instructions");
        rows
    }

    pub fn items(&self) -> Vec<Value> {
        let rows = self.rows();
        if !Self::unstepped(&rows) {
            return rows;
        }
        AtomicFile::lock_and_run(
            self.state_dir,
            LockScope::List,
            |why| why,
            || Ok(self.migrated()),
        )
        .unwrap_or(rows)
    }

    fn of_step(one: &Value, step: StepKind) -> bool {
        one["step"] == step.key()
    }

    fn is_main(one: &Value) -> bool {
        one["mode"] == MAIN
    }

    fn reaches(one: &Value, repo: &str) -> bool {
        let place = one["where"].as_str().unwrap_or("");
        place.is_empty() || place == repo
    }

    pub fn pieces(&self, step: StepKind, repo: &str) -> Pieces {
        let rows: Vec<Value> = self
            .items()
            .into_iter()
            .filter(|one| Self::of_step(one, step) && Self::reaches(one, repo))
            .collect();
        let main = rows.iter().find(|one| Self::is_main(one)).cloned();
        let (every, own): (Vec<Value>, Vec<Value>) = rows
            .into_iter()
            .filter(|one| !Self::is_main(one))
            .partition(|one| one["where"].as_str().unwrap_or("").is_empty());
        Pieces {
            main,
            appends: every.into_iter().chain(own).collect(),
        }
    }

    pub fn bytes_of(&self, item: &Value) -> Option<Vec<u8>> {
        let value = item["value"].as_str().unwrap_or("");
        match item["kind"].as_str().unwrap_or("") {
            "file" => std::fs::read(Self::expanded(value)).ok(),
            "skill" => std::fs::read(Self::skill_file(value)?).ok(),
            _ => std::fs::read(self.text_path(value)).ok(),
        }
    }

    fn build_appends(&self) -> impl Iterator<Item = Value> {
        self.items()
            .into_iter()
            .filter(|one| Self::of_step(one, StepKind::Build) && !Self::is_main(one))
    }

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

    pub fn gone(&self, item: &Value) -> String {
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

    pub fn listed(&self) -> Value {
        let repos = self.repos();
        let seen = Seen {
            state_dir: self.state_dir,
        };
        let shown: Vec<Value> = self
            .items()
            .into_iter()
            .map(|mut one| {
                let place = one["where"].as_str().unwrap_or("").to_string();
                one["gone"] = json!(self.gone(&one));
                one["changed"] = json!(StepKind::parse(one["step"].as_str().unwrap_or(""))
                    .zip(self.bytes_of(&one))
                    .is_some_and(|(step, bytes)| seen.changed(step, &one["id"], &bytes)));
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
        json!({
            "items": shown,
            "repos": repos,
            "skills": Self::skills(),
            "mine": self.mine_shown(),
            "learned": LearnedRules::listed(self.state_dir, &repos),
        })
    }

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

    pub fn places(one: &Value, repos: &[String]) -> Value {
        let mut places = vec![json!({"v": "", "l": "Every repo"})];
        places.extend(repos.iter().map(|repo| json!({"v": repo, "l": repo})));
        let place = one["where"].as_str().unwrap_or("");
        if !place.is_empty() && !repos.iter().any(|repo| repo == place) {
            places.push(json!({"v": place, "l": format!("{place} · not watched")}));
        }
        json!(places)
    }

    pub fn for_triage(&self, cli: Cli) -> Result<String, InstructionsError> {
        let mut parts = Vec::new();
        for one in self
            .build_appends()
            .filter(|one| one["where"].as_str().unwrap_or("").is_empty())
        {
            let why = self.gone(&one);
            if !why.is_empty() {
                return Err(InstructionsError::Refused(why));
            }
            parts.push(self.words_of(&one, cli));
        }
        Ok(parts.join("\n\n"))
    }

    pub fn words_of(&self, one: &Value, cli: Cli) -> String {
        let value = one["value"].as_str().unwrap_or("");
        match one["kind"].as_str().unwrap_or("") {
            "file" => std::fs::read_to_string(Self::expanded(value)).unwrap_or_default(),
            "skill" => {
                if cli.has_skill_tool() {
                    format!("- Open the skill {value} with the Skill tool: its rules apply.")
                } else {
                    format!("- Read the skill {value}'s file: its rules apply.")
                }
            }
            _ => self.text_of(value).unwrap_or_default(),
        }
    }

    fn asked_text(asked: &Value, name: &str) -> String {
        asked[name].as_str().unwrap_or("").trim().to_string()
    }

    fn repos(&self) -> Vec<String> {
        Settings::of(self.state_dir)
            .watched()
            .into_iter()
            .map(|repo| repo.name.to_string())
            .collect()
    }

    fn checked(
        &self,
        asked: &Value,
        kind: &str,
        was: &str,
    ) -> Result<(String, String), InstructionsError> {
        let place = asked["where"].as_str().unwrap_or("").to_string();
        if !place.is_empty() && place != was && !self.repos().contains(&place) {
            return Err(InstructionsError::NotYourRepo(place.clone()));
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
            return Err(InstructionsError::NoSkill(value.clone()));
        }
        Ok((place, value))
    }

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
        AtomicFile::write(
            &self.text_path(name),
            format!("{}\n", words.trim_end()).as_bytes(),
        )
        .map_err(|why| InstructionsError::Refused(format!("{name}.md is not saved: {why}")))
    }

    fn save(&self, kept: &[Value]) -> Result<(), InstructionsError> {
        let list = self.list_file();
        let text = serde_json::to_string_pretty(&json!({"items": kept})).map_err(|why| {
            InstructionsError::Json {
                step: "your instructions are not saved",
                why,
            }
        })?;
        AtomicFile::write(&list, format!("{text}\n").as_bytes()).map_err(|why| {
            InstructionsError::Refused(format!("your instructions are not saved: {why}"))
        })
    }

    fn change(
        &self,
        how: impl FnOnce(&mut Vec<Value>) -> Result<String, InstructionsError>,
    ) -> Result<(), InstructionsError> {
        AtomicFile::lock_and_run(
            self.state_dir,
            LockScope::List,
            |why| InstructionsError::Io {
                step: "your instructions are not saved",
                why,
            },
            || {
                std::fs::create_dir_all(self.folder()).map_err(|why| InstructionsError::Io {
                    step: "your instructions are not saved",
                    why,
                })?;
                let mut kept = self.migrated();
                let line = how(&mut kept)?;
                self.save(&kept)?;
                Logs::new(self.state_dir).line(
                    log::SETTINGS,
                    &format!("config changed: your instructions: {line}"),
                );
                Ok(())
            },
        )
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

    pub fn add(&self, asked: &Value) -> Result<(), InstructionsError> {
        let kind = Self::asked_text(asked, "kind");
        if !KINDS.iter().any(|one| *one == kind) {
            return Err(InstructionsError::Refused(format!(
                "No kind {kind}: {}",
                KINDS.join(", ")
            )));
        }
        let (step, mode) = Self::slot(asked)?;
        self.change(|kept| {
            let (place, mut value) = self.checked(asked, &kind, "")?;
            if mode == MAIN {
                self.drop_main(kept, step);
            }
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
            let item = json!({"id": id, "where": place, "kind": kind, "value": value,
                "step": step.key(), "mode": mode});
            let line = format!("{} added", Self::said(&item));
            kept.push(item);
            Ok(line)
        })
    }

    fn slot(asked: &Value) -> Result<(StepKind, String), InstructionsError> {
        let key = Self::asked_text(asked, "step");
        let key = if key.is_empty() {
            StepKind::Build.key().into()
        } else {
            key
        };
        if StepKind::GUARDED.iter().any(|one| *one == key) {
            return Err(InstructionsError::Refused(format!(
                "PR Watch's guard owns {key}: no layer reaches it"
            )));
        }
        let step = StepKind::parse(&key).ok_or_else(|| {
            InstructionsError::Refused(format!("No step {key}: {}", StepKind::keys()))
        })?;
        let mode = Self::asked_text(asked, "mode");
        let mode = if mode.is_empty() { APPEND.into() } else { mode };
        if !MODES.iter().any(|one| *one == mode) {
            return Err(InstructionsError::Refused(format!(
                "No slot {mode}: {}",
                MODES.join(", ")
            )));
        }
        Ok((step, mode))
    }

    fn drop_main(&self, kept: &mut Vec<Value>, step: StepKind) {
        if let Some(at) = kept
            .iter()
            .position(|one| Self::of_step(one, step) && Self::is_main(one))
        {
            self.forget(&kept.remove(at));
        }
    }

    fn forget(&self, item: &Value) {
        if item["kind"] == "text" {
            let _ = std::fs::remove_file(self.text_path(item["value"].as_str().unwrap_or("")));
        }
        Seen {
            state_dir: self.state_dir,
        }
        .forget(&item["id"])
        .or_log("forget seen instruction");
    }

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

    pub fn remove(&self, asked: &Value) -> Result<(), InstructionsError> {
        self.change(|kept| {
            let item = kept.remove(Self::position(kept, asked)?);
            self.forget(&item);
            Ok(format!("{} removed", Self::said(&item)))
        })
    }

    fn mine_file(&self) -> PathBuf {
        self.folder().join("mine.json")
    }

    fn mine_picked(&self) -> String {
        std::fs::read_to_string(self.mine_file())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|kept| kept["skill"].as_str().map(String::from))
            .unwrap_or_default()
    }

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

    pub fn choose_mine(&self, asked: &Value) -> Result<(), InstructionsError> {
        let skill = asked["skill"].as_str().unwrap_or("").trim().to_string();
        if !skill.is_empty() && !Self::skills().contains(&skill) {
            return Err(InstructionsError::NoSkill(skill.clone()));
        }
        if self.mine_picked() == skill {
            return Ok(());
        }
        AtomicFile::lock_and_run(
            self.state_dir,
            LockScope::List,
            |why| InstructionsError::Refused(format!("your pick is not saved: {why}")),
            || {
                AtomicFile::write(
                    &self.mine_file(),
                    json!({"skill": skill}).to_string().as_bytes(),
                )
                .map_err(|why| InstructionsError::Refused(format!("your pick is not saved: {why}")))
            },
        )?;
        let said = if skill.is_empty() { "none" } else { &skill };
        Logs::new(self.state_dir).line(
            log::SETTINGS,
            &format!("config changed: Start in my session: {said}"),
        );
        Ok(())
    }

    pub fn mine_usable(&self) -> Result<String, InstructionsError> {
        if !Providers::new(self.state_dir)
            .used_clis()
            .contains(&Cli::Claude)
        {
            return Err(InstructionsError::Refused(
                "Start in my session requires Claude Code.".into(),
            ));
        }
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
