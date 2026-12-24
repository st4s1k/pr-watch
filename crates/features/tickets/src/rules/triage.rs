use std::collections::{HashMap, HashSet};

use prw_types::outside::{Outside, RULE};
use serde_json::{json, Value};

pub const SORTING: &str = "Sorting · yours or someone else's";
pub const UNSURE: &str = "Unsure if yours: assign it in Jira if it is";

const ASK: &str = "You sort the subtasks of {story}, a story of the person you work for that nobody has worked on.\n{outside_rule}\n\n\
Story: {title}\n{description}\n\nSubtasks to sort:\n{due}\n\nAll its subtasks, for \"after\":\n{siblings}\n\n\
{folder}For each subtask to sort say whose work it is: \"you\" (the person you work for), \"other\" (someone else: name who \
in \"who\", such as devops or another team) or \"unsure\". Also say in \"after\" which of its subtasks it needs done \
first (a tests subtask after the code it tests); an empty list for none. Your team's rules for this come from the \
person's instructions below, never your own guess.\n\n{rules}\n\n\
Answer with JSON only: {\"KEY\": {\"for\": \"you|other|unsure\", \"who\": \"devops\", \"after\": [\"KEY\"]}}";

const FOLDER: &str = "Its ticket folder, the one place to read its notes: {dir}\n\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriageStage {
    Open,
    Progress,
    Done,
}

#[derive(Clone)]
pub struct TriageSub<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub description: String,
    pub stage: TriageStage,
    pub unassigned: bool,
    pub mine: bool,
    pub unstarted: bool,
}

#[derive(Clone)]
pub struct TriageStory<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub description: String,
    pub subs: Vec<TriageSub<'a>>,
    pub started: bool,
}

pub struct TriageWordRow<'a> {
    pub key: &'a str,
    pub unassigned: bool,
}

pub struct TriagePlan;

impl TriagePlan {
    pub fn due_subs<'a, 'b>(subs: &'b [TriageSub<'a>], answers: &Value) -> Vec<&'b TriageSub<'a>> {
        subs.iter()
            .filter(|one| {
                one.stage != TriageStage::Done && one.unassigned && answers[one.key].is_null()
            })
            .collect()
    }

    pub fn due_for<'a, 'b>(story: &'b TriageStory<'a>, answers: &Value) -> Vec<&'b TriageSub<'a>> {
        if !story.started {
            return Self::due_subs(&story.subs, answers);
        }
        let due: Vec<&TriageSub<'a>> = story
            .subs
            .iter()
            .filter(|one| {
                one.stage == TriageStage::Open
                    && one.unstarted
                    && (one.unassigned || one.mine)
                    && answers[one.key].is_null()
            })
            .collect();
        if due.len() >= 2 {
            due
        } else {
            Vec::new()
        }
    }

    pub fn prompt(
        story: &TriageStory<'_>,
        due: &[&TriageSub<'_>],
        rules: &str,
        folder: Option<&str>,
    ) -> String {
        let folder = folder.map_or(String::new(), |dir| FOLDER.replace("{dir}", dir));
        let siblings: Vec<String> = story
            .subs
            .iter()
            .map(|one| {
                format!(
                    "- {}: {}",
                    one.key,
                    Outside::wrap("Jira title", None, one.title)
                )
            })
            .collect();
        let due: Vec<String> = due
            .iter()
            .map(|one| {
                let title = Outside::wrap("Jira title", None, one.title);
                let desc = Outside::wrap("Jira description", None, &one.description);
                format!("- {}: {title}\n  {desc}", one.key)
            })
            .collect();
        ASK.replace("{outside_rule}", RULE)
            .replace("{story}", story.key)
            .replace("{title}", &Outside::wrap("Jira title", None, story.title))
            .replace(
                "{description}",
                &Outside::wrap("Jira description", None, &story.description),
            )
            .replace("{due}", &due.join("\n"))
            .replace("{siblings}", &siblings.join("\n"))
            .replace("{rules}", rules)
            .replace("{folder}", &folder)
    }

    pub fn parsed(text: &str, keys: &[&str], siblings: &HashSet<&str>) -> Value {
        let said: Value = text
            .find('{')
            .zip(text.rfind('}'))
            .and_then(|(from, to)| serde_json::from_str(text.get(from..=to)?).ok())
            .unwrap_or(Value::Null);
        let mut found = serde_json::Map::new();
        for one in keys {
            let answer = &said[*one];
            let who = answer["who"].as_str().unwrap_or("").trim();
            let after: Vec<&str> = answer["after"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|other| other != one && siblings.contains(other))
                .collect();
            let row = match answer["for"].as_str() {
                Some("you") => {
                    json!({"for": "you", "who": who.chars().take(40).collect::<String>(), "after": after})
                }
                Some("other") => {
                    json!({"for": "other", "who": who.chars().take(40).collect::<String>(), "after": after})
                }
                Some("unsure") => {
                    json!({"for": "unsure", "who": who.chars().take(40).collect::<String>(), "after": after})
                }
                Some(_) | None => {
                    json!({"for": "unsure", "who": "", "after": [], "why": "the answer did not say"})
                }
            };
            found.insert(one.to_string(), row);
        }
        Value::Object(found)
    }

    pub fn said(key: &str, answer: &Value) -> String {
        let whose = match answer["for"].as_str() {
            Some("you") => "for you".to_string(),
            Some("other") => format!(
                "for {}",
                answer["who"]
                    .as_str()
                    .filter(|who| !who.is_empty())
                    .unwrap_or("someone else")
            ),
            Some(_) | None => "unsure".into(),
        };
        format!("{key} {whose}")
    }

    pub fn after_map(kept: &Value) -> HashMap<String, Vec<String>> {
        kept.as_object()
            .into_iter()
            .flatten()
            .filter_map(|(key, one)| {
                let list: Vec<String> = one["after"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| item.as_str().map(String::from))
                    .collect();
                (!list.is_empty()).then(|| (key.clone(), list))
            })
            .collect()
    }

    pub fn is_candidate_head(mine: bool, subtask: bool, stage: TriageStage) -> bool {
        mine && !subtask && stage != TriageStage::Done
    }

    pub fn assign_todo<'a>(untouched: &[TriageStory<'a>], all: &Value) -> Vec<&'a str> {
        untouched
            .iter()
            .flat_map(|story| story.subs.iter())
            .filter(|one| one.unassigned)
            .map(|one| one.key)
            .filter(|key| all[*key]["for"] == "you" && all[*key]["assigned"].is_null())
            .collect()
    }

    pub fn words(
        rows: &[TriageWordRow<'_>],
        untouched: &[TriageStory<'_>],
        answers: &Value,
    ) -> HashMap<String, String> {
        let mut shown = HashMap::new();
        for row in rows.iter().filter(|row| row.unassigned) {
            let text = match (
                answers[row.key]["for"].as_str(),
                answers[row.key]["who"].as_str(),
            ) {
                (Some("other"), who) => format!(
                    "For {}",
                    who.filter(|who| !who.is_empty()).unwrap_or("someone else")
                ),
                (Some("unsure"), _) => UNSURE.to_string(),
                _ => continue,
            };
            shown.insert(row.key.to_string(), text);
        }
        for story in untouched {
            for one in Self::due_for(story, answers) {
                shown.insert(one.key.to_string(), SORTING.to_string());
            }
        }
        shown
    }
}

#[cfg(test)]
#[path = "tests/triage.rs"]
mod tests;
