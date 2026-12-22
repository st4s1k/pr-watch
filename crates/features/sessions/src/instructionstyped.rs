use prw_answers::instructions::{
    Instruction, InstructionAdd, InstructionEdit, InstructionPlace, InstructionWords, Instructions,
    LearnedFile, MineSkill,
};
use prw_core::log::{self, Logs};
use prw_guard::StepKind;
use prw_pr::instructionrow::InstructionKind;
use prw_store::keep::Keep;
use prw_store::store::Store;
use prw_types::failure::{refused, Failure};
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::atomicfile::{AtomicFile, LockScope};
use crate::learned::{LearnedRule, LearnedRules, ALL_SCOPE, RULES_NOTE};
use crate::seen::Seen;
use crate::{Instructions as StoreInstructions, InstructionsError};

pub(crate) struct InstructionsTyped<'a>(pub &'a StoreInstructions<'a>);

impl InstructionsTyped<'_> {
    pub(crate) fn learned_listed(
        state_dir: &StateDir,
        repos: &[String],
    ) -> Result<Vec<LearnedFile>, Failure> {
        let db = state_dir.db();
        if !db.exists() {
            return Ok(Vec::new());
        }
        let unread = |why: &dyn std::fmt::Display| {
            refused(format!("your learned rules cannot be read: {why}"))
        };
        let conn = Store::open_read(&db).map_err(|why| unread(&why))?;
        let notes = Keep::on(&conn)
            .notes(RULES_NOTE)
            .map_err(|why| unread(&why))?;
        let mut entries: Vec<(String, Vec<LearnedRule>)> = notes
            .into_iter()
            .filter_map(|(scope, raw)| {
                let rules: Vec<LearnedRule> = serde_json::from_str(&raw).ok()?;
                (!rules.is_empty()).then_some((scope, rules))
            })
            .collect();
        entries.sort_by(|(a, _), (b, _)| match (a == ALL_SCOPE, b == ALL_SCOPE) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.cmp(b),
        });
        Ok(entries
            .into_iter()
            .map(|(scope, rules)| {
                let place = if scope == ALL_SCOPE {
                    "Every repo".to_string()
                } else {
                    scope.clone()
                };
                let watched = scope == ALL_SCOPE || repos.iter().any(|repo| repo == &scope);
                LearnedFile {
                    scope,
                    place,
                    watched,
                    steps: "Plan and build, Private review, Fix".into(),
                    text: LearnedRules::render_markdown(&rules),
                    count: rules.len(),
                }
            })
            .collect())
    }

    fn rows_or_why<T>(read: Result<Vec<T>, impl std::fmt::Display>) -> (Vec<T>, Option<String>) {
        match read {
            Ok(rows) => (rows, None),
            Err(why) => {
                let why = why.to_string();
                log::action(&why);
                (Vec::new(), Some(why))
            }
        }
    }

    pub(crate) fn listed(&self) -> Instructions {
        let store = self.0;
        let repos = store.repos();
        let seen = Seen {
            state_dir: store.state_dir,
        };
        let (rows, items_unread) = Self::rows_or_why(store.items());
        let (learned, learned_unread) =
            Self::rows_or_why(LearnedRules::listed_typed(store.state_dir, &repos));
        let items = rows
            .into_iter()
            .map(|one| {
                let id = one["id"].as_i64().unwrap_or(0);
                let place = one["where"].as_str().unwrap_or("").to_string();
                let kind = one["kind"].as_str().unwrap_or("").to_string();
                let value = one["value"].as_str().unwrap_or("").to_string();
                let step = one["step"].as_str().unwrap_or("").to_string();
                let mode = one["mode"].as_str().unwrap_or("").to_string();
                let text = if kind == "text" {
                    store.text_of(&value).unwrap_or_default()
                } else {
                    String::new()
                };
                let gone = store.gone(&one);
                let changed = StepKind::parse(&step)
                    .zip(store.bytes_of(&one))
                    .is_some_and(|(kind, bytes)| seen.changed(kind, &one["id"], &bytes));
                let watched = place.is_empty() || repos.contains(&place);
                let words = Self::words(&kind, &value, &text, &place, &repos);
                Instruction {
                    id,
                    place,
                    kind,
                    value,
                    step,
                    mode,
                    text,
                    gone,
                    changed,
                    watched,
                    words,
                }
            })
            .collect();
        Instructions {
            items,
            learned,
            repos,
            skills: StoreInstructions::skills(),
            mine: self.mine_shown(),
            items_unread,
            learned_unread,
        }
    }

    fn words(
        kind: &str,
        value: &str,
        text: &str,
        place: &str,
        repos: &[String],
    ) -> InstructionWords {
        let shown = match kind {
            "skill" => format!("{value}, loaded at the start"),
            "text" => text
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("")
                .to_string(),
            _ => value.to_string(),
        };
        let label = match kind {
            "file" => "File",
            "skill" => "Skill",
            _ => "Text",
        };
        InstructionWords {
            place: if place.is_empty() {
                "Every repo".to_string()
            } else {
                place.to_string()
            },
            kind: label.to_string(),
            shown,
            places: Self::places(place, repos),
        }
    }

    pub(crate) fn places(place: &str, repos: &[String]) -> Vec<InstructionPlace> {
        let mut places = vec![InstructionPlace {
            v: String::new(),
            l: "Every repo".to_string(),
        }];
        places.extend(repos.iter().map(|repo| InstructionPlace {
            v: repo.clone(),
            l: repo.clone(),
        }));
        if !place.is_empty() && !repos.iter().any(|repo| repo == place) {
            places.push(InstructionPlace {
                v: place.to_string(),
                l: format!("{place} · not watched"),
            });
        }
        places
    }

    pub(crate) fn mine_shown(&self) -> MineSkill {
        let store = self.0;
        let skill = store.mine_picked();
        let gone = if skill.is_empty() {
            String::new()
        } else {
            store.gone(&json!({"kind": "skill", "value": skill}))
        };
        let skills = StoreInstructions::skills();
        let mut choices = vec![[String::new(), "None".to_string()]];
        choices.extend(skills.iter().map(|name| [name.clone(), name.clone()]));
        if !skill.is_empty() && !skills.contains(&skill) {
            choices.push([skill.clone(), format!("{skill} · gone")]);
        }
        let mut first = gone.chars();
        let said = first.next().map_or(String::new(), |c| {
            c.to_uppercase().collect::<String>() + first.as_str()
        });
        MineSkill {
            skill,
            gone,
            said,
            choices,
        }
    }

    pub(crate) fn add(&self, asked: &InstructionAdd) -> Result<(), InstructionsError> {
        let store = self.0;
        let kind = asked.kind.trim().to_string();
        if InstructionKind::parse(&kind).is_none() {
            return Err(InstructionsError::Refused(format!(
                "No kind {kind}: {}",
                InstructionKind::KEYS.join(", ")
            )));
        }
        let (step, mode) =
            StoreInstructions::slot_for(asked.step.as_deref(), asked.mode.as_deref())?;
        store.change(|kept| {
            let (place, mut value) = store.checked_fields(&asked.place, &asked.value, &kind, "")?;
            if mode == crate::instructions::MAIN {
                store.drop_main(kept, step);
            }
            if kind == "text" {
                let taken: Vec<String> = kept
                    .iter()
                    .filter(|one| one["kind"] == "text")
                    .filter_map(|one| one["value"].as_str().map(String::from))
                    .collect();
                let name = store.name_for(&value, &taken);
                store.write_text(&name, &value)?;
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
            let line = format!("{} added", StoreInstructions::said(&item));
            kept.push(item);
            Ok(line)
        })
    }

    pub(crate) fn edit(&self, asked: &InstructionEdit) -> Result<(), InstructionsError> {
        let store = self.0;
        store.change(|kept| {
            let at = StoreInstructions::position_of(kept, asked.id)?;
            let item = &mut kept[at];
            let kind = item["kind"].as_str().unwrap_or("").to_string();
            let was = item["where"].as_str().unwrap_or("").to_string();
            let (place, mut value) =
                store.checked_fields(&asked.place, &asked.value, &kind, &was)?;
            if kind == "text" {
                let name = item["value"].as_str().unwrap_or("").to_string();
                store.write_text(&name, &value)?;
                value = name;
            }
            item["where"] = json!(place);
            item["value"] = json!(value);
            Ok(format!("{} edited", StoreInstructions::said(item)))
        })
    }

    pub(crate) fn remove(&self, id: i64) -> Result<(), InstructionsError> {
        let store = self.0;
        store.change(|kept| {
            let item = kept.remove(StoreInstructions::position_of(kept, id)?);
            store.forget(&item);
            Ok(format!("{} removed", StoreInstructions::said(&item)))
        })
    }

    pub(crate) fn choose_mine(&self, skill: &str) -> Result<(), InstructionsError> {
        let store = self.0;
        let skill = skill.trim().to_string();
        if !skill.is_empty() && !StoreInstructions::skills().contains(&skill) {
            return Err(InstructionsError::NoSkill(skill));
        }
        if store.mine_picked() == skill {
            return Ok(());
        }
        AtomicFile::lock_and_run(
            store.state_dir,
            LockScope::List,
            |why| InstructionsError::Refused(format!("your pick is not saved: {why}")),
            || {
                AtomicFile::write(
                    &store.mine_file(),
                    json!({"skill": skill}).to_string().as_bytes(),
                )
                .map_err(|why| InstructionsError::Refused(format!("your pick is not saved: {why}")))
            },
        )?;
        let said = if skill.is_empty() { "none" } else { &skill };
        Logs::new(store.state_dir).line(
            crate::instructions::SETTINGS_LOG,
            &format!("config changed: Start in my session: {said}"),
        );
        Ok(())
    }
}
