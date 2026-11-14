//! Settings › Claude Code changes your instructions: add, edit and remove one file, skill or text. Each change runs under
//! one lock on the kept list (`instructions/list.json`, written whole), a text's words are its own `<name>.md` beside
//! it, and each change is one line in the settings log, so Activity shows it.
use crate::InstructionsError;
use prw_core::config::Settings;
use std::sync::Mutex;

use prw_core::log::{self, Logs};
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::instructions::{expanded, folder, items, skills, text_path, KINDS};

/// One change at a time: Settings sends them one by one, and a list written whole must not lose another's.
static LOCK: Mutex<()> = Mutex::new(());

const WORDS_IN_NAME: usize = 5;
const NAME_LONGEST: usize = 48;

fn text_of(asked: &Value, name: &str) -> String {
    asked[name].as_str().unwrap_or("").trim().to_string()
}

fn repos(state_dir: &StateDir) -> Vec<String> {
    Settings::of(state_dir)
        .watched()
        .into_iter()
        .map(|repo| repo.name)
        .collect()
}

/// (where, value) as asked, or why not in Settings' words. `was`: the repo before an edit, kept though no longer watched.
fn checked(
    state_dir: &StateDir,
    (asked, kind): (&Value, &str),
    was: &str,
) -> Result<(String, String), InstructionsError> {
    let place = asked["where"].as_str().unwrap_or("").to_string();
    if !place.is_empty() && place != was && !repos(state_dir).contains(&place) {
        return Err(InstructionsError::NotYourRepo(place.to_string()));
    }
    let value = text_of(asked, "value");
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
    if kind == "file" && !expanded(&value).is_file() {
        return Err(InstructionsError::Refused(format!("No file at {value}")));
    }
    if kind == "skill" && !skills().contains(&value) {
        return Err(InstructionsError::NoSkill(value.to_string()));
    }
    Ok((place, value))
}

/// A new text's file name: its first words, made unique ("use-assertj-never-hamcrest", then "-2").
fn name_for(state_dir: &StateDir, text: &str, taken: &[String]) -> String {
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
    while taken.contains(&name) || text_path(state_dir, &name).exists() {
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

fn write_text(state_dir: &StateDir, name: &str, words: &str) -> Result<(), InstructionsError> {
    std::fs::write(
        text_path(state_dir, name),
        format!("{}\n", words.trim_end()),
    )
    .map_err(|why| InstructionsError::Refused(format!("{name}.md is not saved: {why}")))
}

/// `how` on the kept list under the lock, the list written back, the line it returns in the settings log.
fn change(
    state_dir: &StateDir,
    how: impl FnOnce(&mut Vec<Value>) -> Result<String, InstructionsError>,
) -> Result<(), InstructionsError> {
    let _one = LOCK.lock().unwrap_or_else(|held| held.into_inner());
    std::fs::create_dir_all(folder(state_dir))?;
    let mut kept = items(state_dir);
    let line = how(&mut kept)?;
    let list = folder(state_dir).join("list.json");
    let temp = list.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&json!({"items": kept}))?;
    std::fs::write(&temp, format!("{text}\n"))
        .and_then(|()| std::fs::rename(&temp, &list))
        .map_err(|why| {
            InstructionsError::Refused(format!("your instructions are not saved: {why}"))
        })?;
    Logs::new(state_dir).line(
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
pub fn add(state_dir: &StateDir, asked: &Value) -> Result<(), InstructionsError> {
    let kind = text_of(asked, "kind");
    if !KINDS.contains(&kind.as_str()) {
        return Err(InstructionsError::Refused(format!(
            "No kind {kind}: {}",
            KINDS.join(", ")
        )));
    }
    change(state_dir, |kept| {
        let (place, mut value) = checked(state_dir, (asked, &kind), "")?;
        if kind == "text" {
            let taken: Vec<String> = kept
                .iter()
                .filter(|one| one["kind"] == "text")
                .filter_map(|one| one["value"].as_str().map(String::from))
                .collect();
            let name = name_for(state_dir, &value, &taken);
            write_text(state_dir, &name, &value)?;
            value = name;
        }
        let id = kept
            .iter()
            .filter_map(|one| one["id"].as_i64())
            .max()
            .unwrap_or(0)
            + 1;
        let item = json!({"id": id, "where": place, "kind": kind, "value": value});
        let line = format!("{} added", said(&item));
        kept.push(item);
        Ok(line)
    })
}

/// Edit one ({"id", "where", "value"}): its kind stays, and a text's words go to its file.
pub fn edit(state_dir: &StateDir, asked: &Value) -> Result<(), InstructionsError> {
    change(state_dir, |kept| {
        let at = position(kept, asked)?;
        let item = &mut kept[at];
        let kind = item["kind"].as_str().unwrap_or("").to_string();
        let was = item["where"].as_str().unwrap_or("").to_string();
        let (place, mut value) = checked(state_dir, (asked, &kind), &was)?;
        if kind == "text" {
            let name = item["value"].as_str().unwrap_or("").to_string();
            write_text(state_dir, &name, &value)?;
            value = name;
        }
        item["where"] = json!(place);
        item["value"] = json!(value);
        Ok(format!("{} edited", said(item)))
    })
}

/// × on one ({"id"}): it goes, and a text's file with it.
pub fn remove(state_dir: &StateDir, asked: &Value) -> Result<(), InstructionsError> {
    change(state_dir, |kept| {
        let item = kept.remove(position(kept, asked)?);
        if item["kind"] == "text" {
            let _ =
                std::fs::remove_file(text_path(state_dir, item["value"].as_str().unwrap_or("")));
        }
        Ok(format!("{} removed", said(&item)))
    })
}
