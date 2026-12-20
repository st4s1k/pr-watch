use crate::atomicfile::{AtomicFile, LockScope};
use crate::instructionstyped::InstructionsTyped;
use crate::seen::Seen;
use crate::InstructionsError;
use prw_answers::instructions::{
    InstructionAdd, InstructionEdit, Instructions as TypedInstructions,
};
use prw_core::config::Settings;
use prw_guard::StepKind;
use std::path::{Path, PathBuf};

use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::log::{self, Logs, OrLog};
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;

use serde_json::{json, Value};

pub(crate) const KINDS: [&str; 3] = ["file", "skill", "text"];
const MODES: [&str; 2] = ["main", "append"];
pub(crate) const MAIN: &str = "main";
const APPEND: &str = "append";
pub const OWN: &str = "prw-pr-implement";
pub(crate) const SETTINGS_LOG: &str = log::SETTINGS;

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

    pub(crate) fn text_of(&self, name: &str) -> Option<String> {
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

    pub(crate) fn skills() -> Vec<String> {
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

    pub fn listed_typed(&self) -> TypedInstructions {
        InstructionsTyped(self).listed()
    }

    pub fn listed(&self) -> Value {
        serde_json::to_value(self.listed_typed()).unwrap_or(Value::Null)
    }

    pub fn places(one: &Value, repos: &[String]) -> Value {
        let place = one["where"].as_str().unwrap_or("");
        serde_json::to_value(InstructionsTyped::places(place, repos)).unwrap_or(Value::Null)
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

    pub(crate) fn repos(&self) -> Vec<String> {
        Settings::of(self.state_dir)
            .watched()
            .into_iter()
            .map(|repo| repo.name.to_string())
            .collect()
    }

    pub(crate) fn checked_fields(
        &self,
        place: &str,
        value: &str,
        kind: &str,
        was: &str,
    ) -> Result<(String, String), InstructionsError> {
        if !place.is_empty() && place != was && !self.repos().contains(&place.to_string()) {
            return Err(InstructionsError::NotYourRepo(place.to_string()));
        }
        let value = value.trim().to_string();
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
            return Err(InstructionsError::NoSkill(value));
        }
        Ok((place.to_string(), value))
    }

    pub(crate) fn name_for(&self, text: &str, taken: &[String]) -> String {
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

    pub(crate) fn said(item: &Value) -> String {
        let place = item["where"].as_str().filter(|place| !place.is_empty());
        format!(
            "{} {} ({})",
            item["kind"].as_str().unwrap_or(""),
            item["value"].as_str().unwrap_or(""),
            place.unwrap_or("Every repo")
        )
    }

    pub(crate) fn write_text(&self, name: &str, words: &str) -> Result<(), InstructionsError> {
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

    pub(crate) fn change(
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

    pub(crate) fn position_of(kept: &[Value], id: i64) -> Result<usize, InstructionsError> {
        kept.iter()
            .position(|one| one["id"].as_i64() == Some(id))
            .ok_or_else(|| {
                InstructionsError::Refused(
                    "That instruction is gone already: Settings shows the list again".into(),
                )
            })
    }

    pub fn add_typed(&self, asked: &InstructionAdd) -> Result<(), InstructionsError> {
        InstructionsTyped(self).add(asked)
    }

    pub fn add(&self, asked: &Value) -> Result<(), InstructionsError> {
        self.add_typed(&InstructionAdd {
            kind: Self::asked_text(asked, "kind"),
            place: asked["where"].as_str().unwrap_or("").to_string(),
            value: Self::asked_text(asked, "value"),
            step: asked["step"].as_str().map(str::to_string),
            mode: asked["mode"].as_str().map(str::to_string),
        })
    }

    pub(crate) fn slot_for(
        step: Option<&str>,
        mode: Option<&str>,
    ) -> Result<(StepKind, String), InstructionsError> {
        let key = step.map_or("", str::trim);
        let key = if key.is_empty() {
            StepKind::Build.key().into()
        } else {
            key.to_string()
        };
        if StepKind::GUARDED.iter().any(|one| *one == key) {
            return Err(InstructionsError::Refused(format!(
                "PR Watch's guard owns {key}: no layer reaches it"
            )));
        }
        let step = StepKind::parse(&key).ok_or_else(|| {
            InstructionsError::Refused(format!("No step {key}: {}", StepKind::keys()))
        })?;
        let mode = mode.map_or("", str::trim);
        let mode = if mode.is_empty() {
            APPEND.into()
        } else {
            mode.to_string()
        };
        if !MODES.iter().any(|one| *one == mode) {
            return Err(InstructionsError::Refused(format!(
                "No slot {mode}: {}",
                MODES.join(", ")
            )));
        }
        Ok((step, mode))
    }

    pub(crate) fn drop_main(&self, kept: &mut Vec<Value>, step: StepKind) {
        if let Some(at) = kept
            .iter()
            .position(|one| Self::of_step(one, step) && Self::is_main(one))
        {
            self.forget(&kept.remove(at));
        }
    }

    pub(crate) fn forget(&self, item: &Value) {
        if item["kind"] == "text" {
            let _ = std::fs::remove_file(self.text_path(item["value"].as_str().unwrap_or("")));
        }
        Seen {
            state_dir: self.state_dir,
        }
        .forget(&item["id"])
        .or_log("forget seen instruction");
    }

    pub fn edit_typed(&self, asked: &InstructionEdit) -> Result<(), InstructionsError> {
        InstructionsTyped(self).edit(asked)
    }

    pub fn edit(&self, asked: &Value) -> Result<(), InstructionsError> {
        let Some(id) = asked["id"].as_i64() else {
            return Err(InstructionsError::Refused(
                "That instruction is gone already: Settings shows the list again".into(),
            ));
        };
        self.edit_typed(&InstructionEdit {
            id,
            place: asked["where"].as_str().unwrap_or("").to_string(),
            value: Self::asked_text(asked, "value"),
        })
    }

    pub fn remove_typed(&self, id: i64) -> Result<(), InstructionsError> {
        InstructionsTyped(self).remove(id)
    }

    pub fn remove(&self, asked: &Value) -> Result<(), InstructionsError> {
        let Some(id) = asked["id"].as_i64() else {
            return Err(InstructionsError::Refused(
                "That instruction is gone already: Settings shows the list again".into(),
            ));
        };
        self.remove_typed(id)
    }

    pub(crate) fn mine_file(&self) -> PathBuf {
        self.folder().join("mine.json")
    }

    pub(crate) fn mine_picked(&self) -> String {
        std::fs::read_to_string(self.mine_file())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|kept| kept["skill"].as_str().map(String::from))
            .unwrap_or_default()
    }

    pub fn mine_shown(&self) -> Value {
        serde_json::to_value(InstructionsTyped(self).mine_shown()).unwrap_or(Value::Null)
    }

    pub fn choose_mine_typed(&self, skill: &str) -> Result<(), InstructionsError> {
        InstructionsTyped(self).choose_mine(skill)
    }

    pub fn choose_mine(&self, asked: &Value) -> Result<(), InstructionsError> {
        self.choose_mine_typed(asked["skill"].as_str().unwrap_or(""))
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
