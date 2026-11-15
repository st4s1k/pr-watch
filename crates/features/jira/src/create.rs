//! `prw jira create <body.md> --project <P> --type <T> --like <KEY> [--parent <KEY>] [--relates <K1,K2>] [--labels <A,B>] [--dry-run]`:
//! an issue from a markdown body. The summary is the body's `# ` title. From `--like` it copies every field of the
//! type's create screen that the sibling has set, except assignee, labels, sprint, rank and estimates; the parent
//! defaults to the sibling's. The assignee is the user when the parent story is theirs, else nobody. A sibling label is
//! kept only when the text names it (or `--labels A,B` says which); the others are listed.
use std::fs;

use prw_core::jira::{adf, Fail, Jira};
use prw_core::wire::{usage, Args, Failure, Reply};
use serde_json::{json, Value};

use crate::{failure, Word};

/// An issue made from a markdown body, as a copy of a sibling.
pub(crate) struct Create<'a> {
    pub file: &'a str,
}

const SKIP: [&str; 14] = [
    "labels",
    "summary",
    "description",
    "issuetype",
    "project",
    "parent",
    "assignee",
    "reporter",
    "issuelinks",
    "attachment",
    "timetracking",
    "timeoriginalestimate",
    "timeestimate",
    "duedate",
];
const SKIP_NAMES: [&str; 5] = ["Sprint", "Rank", "Epic Link", "Development", "Restrict to"];

fn block_start(line: &str) -> bool {
    let line = line.trim_start();
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    line.starts_with(['#', '|'])
        || line.starts_with("```")
        || line.starts_with("- ")
        || (digits > 0 && line[digits..].starts_with(". "))
}

/// Soft-wrapped lines joined (a line ending in two spaces keeps its break), `*italic*` made bold.
pub(crate) fn unwrap(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut fence = false;
    for line in text.split('\n') {
        if line.starts_with("```") {
            fence = !fence;
        }
        let joinable = match out.last() {
            Some(prev) => {
                !fence
                    && !line.trim().is_empty()
                    && !prev.trim().is_empty()
                    && !prev.ends_with("  ")
                    && !prev.trim_start().starts_with(['#', '|'])
                    && !prev.trim_start().starts_with("```")
                    && !block_start(line)
            }
            None => false,
        };
        if joinable {
            if let Some(prev) = out.last_mut() {
                *prev = format!("{} {}", prev.trim_end(), line.trim());
            }
        } else {
            out.push(line.to_string());
        }
    }
    bold(&out.join("\n"))
}

/// `*italic*` (not `**bold**`, not inside a word) as `**italic**`: the markdown subset has no italic.
fn bold(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let before_ok = at == 0 || !(chars[at - 1] == '*' || word(chars[at - 1]));
        if chars[at] == '*' && before_ok {
            let inner = chars[at + 1..]
                .iter()
                .take_while(|c| **c != '*' && **c != '\n')
                .count();
            let close = at + 1 + inner;
            let after_ok =
                close + 1 >= chars.len() || !(chars[close + 1] == '*' || word(chars[close + 1]));
            if inner > 0 && close < chars.len() && chars[close] == '*' && after_ok {
                out.push_str("**");
                out.extend(&chars[at + 1..close]);
                out.push_str("**");
                at = close + 1;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// (kept, left out): the sibling's labels the text names as a whole word, or exactly `chosen` when the caller gave them.
fn pick_labels(sibling: &Value, text: &str, chosen: Option<&str>) -> (Vec<String>, Vec<String>) {
    let named = |label: &str| {
        text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .any(|word| word == label)
    };
    if let Some(chosen) = chosen {
        let kept = chosen.split(',').map(str::trim).filter(|l| !l.is_empty());
        return (kept.map(String::from).collect(), Vec::new());
    }
    sibling
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .partition(|label| named(label))
}

pub fn create_value(schema: &Value, value: &Value) -> Option<Value> {
    let kind = schema["type"].as_str().unwrap_or("");
    let custom = schema["custom"].as_str().unwrap_or("");
    let id = |one: &Value| json!({"id": one["id"]});
    if custom.ends_with("atlassian-team") {
        return Some(value["id"].clone());
    }
    match kind {
        "option" | "priority" | "securitylevel" => Some(id(value)),
        "array" if schema["items"] == "string" => Some(value.clone()),
        "array"
            if ["component", "version", "option"]
                .contains(&schema["items"].as_str().unwrap_or("")) =>
        {
            Some(Value::Array(value.as_array()?.iter().map(id).collect()))
        }
        _ => None,
    }
}

/// (the fields to send, the "Name=value" words of those copied, the names left): every field of the create screen the
/// sibling has set, except the planning fields.
pub fn copy_fields(
    meta: &[Value],
    like: &Value,
) -> (serde_json::Map<String, Value>, Vec<String>, Vec<String>) {
    let (mut fields, mut copied, mut left) = (serde_json::Map::new(), Vec::new(), Vec::new());
    for field in meta {
        let (id, name) = (
            field["fieldId"].as_str().unwrap_or(""),
            field["name"].as_str().unwrap_or(""),
        );
        let set = &like[id];
        let empty = set.is_null() || set == &json!([]) || set == &json!({}) || set == &json!("");
        if SKIP.contains(&id) || SKIP_NAMES.contains(&name) || empty {
            continue;
        }
        match create_value(&field["schema"], set) {
            Some(value) => {
                fields.insert(id.into(), value);
                let shown = set["name"]
                    .as_str()
                    .or_else(|| set["value"].as_str())
                    .map_or_else(|| set.to_string(), String::from);
                copied.push(format!("{name}={shown}"));
            }
            None => left.push(name.to_string()),
        }
    }
    (fields, copied, left)
}

/// The markdown body as an ADF document: soft-wrapped lines joined, `*italic*` made bold.
/// A description keeps "@Name" as text: only comments get mentions (`mention.rs`).
pub fn markdown_to_adf(text: &str) -> Value {
    adf::to_adf(&unwrap(text))
}

impl Create<'_> {
    /// The user's account when the parent story is assigned to them; the draft line says which case it is.
    fn story_assignee(jira: &Jira, parent: Option<&str>) -> (Option<String>, &'static str) {
        let Some(parent) = parent else {
            return (None, "assignee: nobody (no story)");
        };
        let account = |path: &str| {
            jira.get(path).ok().and_then(|one| {
                one["accountId"].as_str().map(String::from).or_else(|| {
                    one["fields"]["assignee"]["accountId"]
                        .as_str()
                        .map(String::from)
                })
            })
        };
        let owner = account(&format!("/rest/api/3/issue/{parent}?fields=assignee"));
        match (owner, account("/rest/api/3/myself")) {
            (Some(owner), Some(me)) if owner == me => (Some(me), "assignee: you"),
            (Some(_), Some(_)) => (None, "assignee: nobody (the story is not yours)"),
            _ => (None, "assignee: nobody (the story's assignee is unknown)"),
        }
    }

    fn needed(args: &Args, name: &str) -> Result<String, Failure> {
        args.flag(name)
            .map(String::from)
            .ok_or_else(|| usage(format!("prw jira create needs {name}")))
    }

    /// The key of an issue you made in the last  minutes under `parent` (else in `project`) with this summary:
    /// the run before this one made it, so a repeat creates nothing.
    fn made_already(
        jira: &Jira,
        project: &str,
        parent: Option<&str>,
        summary: &str,
    ) -> Result<Option<String>, Fail> {
        let place = parent.map_or_else(
            || format!("project = {project}"),
            |key| format!("parent = {key}"),
        );
        let found = jira.search(&json!({
            "jql": format!("{place} AND creator = currentUser() AND created >= -10m"),
            "fields": ["summary", "parent"],
            "maxResults": 50,
        }))?;
        Ok(found["issues"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["fields"]["summary"] == summary
                    && parent.is_none_or(|key| {
                        one["fields"]["parent"]["key"]
                            .as_str()
                            .is_none_or(|got| got == key)
                    })
            })
            .and_then(|one| one["key"].as_str().map(String::from)))
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let (file, args) = (self.file, word.args());
        let (project, kind, sibling) = (
            Self::needed(args, "--project")?,
            Self::needed(args, "--type")?,
            Self::needed(args, "--like")?,
        );
        let body = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        let title = body
            .strip_prefix("# ")
            .and_then(|rest| rest.split_once('\n'))
            .ok_or_else(|| usage("the body must start with a \"# <title>\" line"))?;
        let (summary, text) = (title.0.trim().to_string(), unwrap(title.1));
        let jira = word.open()?;
        let types = jira
            .get(&format!(
                "/rest/api/3/issue/createmeta/{project}/issuetypes"
            ))
            .map_err(failure)?;
        let type_id = types["issueTypes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| one["name"] == kind.as_str())
            .and_then(|one| one["id"].as_str())
            .ok_or_else(|| usage(format!("{project} has no issue type {kind}")))?
            .to_string();
        let meta = jira
            .get(&format!(
                "/rest/api/3/issue/createmeta/{project}/issuetypes/{type_id}?maxResults=200"
            ))
            .map_err(failure)?;
        let like = jira
            .get(&format!("/rest/api/3/issue/{sibling}"))
            .map_err(failure)?["fields"]
            .clone();
        let mut fields = json!({"project": {"key": project}, "issuetype": {"id": type_id}, "summary": summary,
            "description": adf::to_adf(&text)});
        let parent = args
            .flag("--parent")
            .map(String::from)
            .or_else(|| like["parent"]["key"].as_str().map(String::from));
        if let Some(parent) = &parent {
            fields["parent"] = json!({"key": parent});
        }
        let listed = meta["fields"].as_array().cloned().unwrap_or_default();
        let (copied_fields, copied, mut left) = copy_fields(&listed, &like);
        if let Some(all) = fields.as_object_mut() {
            all.extend(copied_fields);
        }
        let (kept, dropped) = pick_labels(
            &like["labels"],
            &format!("{summary}\n{text}"),
            args.flag("--labels"),
        );
        if !kept.is_empty() {
            fields["labels"] = json!(kept);
        }
        let (me, assignee_line) = Self::story_assignee(&jira, parent.as_deref());
        if let Some(me) = me {
            fields["assignee"] = json!({"accountId": me});
        }
        left.push("sprint".into());
        let mut out = format!(
            "summary: {summary}\nparent: {} | copied from {sibling}: {}\nnot copied (planning or unknown format): {}\n{assignee_line}\nlabels kept: {}\nlabels left out: {}\n",
            parent.clone().unwrap_or_default(),
            copied.join(", "),
            left.join(", "),
            kept.join(", "),
            dropped.join(", ")
        );
        if args.has("--dry-run") {
            let shown = serde_json::to_string_pretty(&fields["description"]).unwrap_or_default();
            out.push_str(&format!(
                "{}\n",
                shown.chars().take(4000).collect::<String>()
            ));
            return Ok(out);
        }
        if let Some(key) =
            Self::made_already(&jira, &project, parent.as_deref(), &summary).map_err(failure)?
        {
            out.push_str(&format!(
                "Already there {key} {}/browse/{key}\n",
                jira.site()
            ));
            return Ok(out);
        }
        let made = jira
            .post("/rest/api/3/issue", &json!({"fields": fields}))
            .map_err(failure)?;
        let key = made["key"].as_str().unwrap_or("").to_string();
        for other in args
            .flag("--relates")
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            jira.post(
                "/rest/api/3/issueLink",
                &json!({"type": {"name": "Relates"}, "inwardIssue": {"key": key}, "outwardIssue": {"key": other}}),
            )
            .map_err(failure)?;
        }
        out.push_str(&format!("created {key} {}/browse/{key}\n", jira.site()));
        Ok(out)
    }
}
