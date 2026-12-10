use prw_types::binary::Binary;
use std::fmt::Write as _;

use prw_action::wire::Args;
use prw_core::jira::metadata::FieldSpec;
use prw_core::jira::{adf, Fail};
use prw_core::ticketboard::ticketfields::TicketFields;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::{usage, Failure, Reply};
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::wiki::Wiki;
use crate::{failure, Word};

pub(crate) struct Create<'a> {
    board: &'a dyn TicketBoard,
    project: String,
    kind: String,
    sibling: String,
    summary: String,
    text: String,
    parent: Option<&'a str>,
    labels: Option<&'a str>,
    relates: Option<&'a str>,
    dry_run: bool,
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

fn pick_labels(sibling: &[String], text: &str, chosen: Option<&str>) -> (Vec<String>, Vec<String>) {
    let named = |label: &str| {
        text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .any(|word| word == label)
    };
    if let Some(chosen) = chosen {
        let kept = chosen.split(',').map(str::trim).filter(|l| !l.is_empty());
        return (kept.map(String::from).collect(), Vec::new());
    }
    sibling.iter().cloned().partition(|label| named(label))
}

pub fn create_value_for(field: &FieldSpec, value: &Value) -> Option<Value> {
    let id = |one: &Value| json!({"id": one["id"]});
    if field.custom.ends_with("atlassian-team") {
        return Some(value["id"].clone());
    }
    if matches!(
        field.schema_type.as_str(),
        "option" | "priority" | "securitylevel"
    ) {
        Some(id(value))
    } else if field.schema_type == "array" && field.items_type == "string" {
        Some(value.clone())
    } else if field.schema_type == "array"
        && matches!(
            field.items_type.as_str(),
            "component" | "version" | "option"
        )
    {
        Some(Value::Array(value.as_array()?.iter().map(id).collect()))
    } else {
        None
    }
}

pub fn copy_spec_fields(
    meta: &[FieldSpec],
    like: &Value,
) -> (serde_json::Map<String, Value>, Vec<String>, Vec<String>) {
    let (mut fields, mut copied, mut left) = (serde_json::Map::new(), Vec::new(), Vec::new());
    for field in meta {
        let (id, name) = (field.key.as_str(), field.name.as_str());
        let set = &like[id];
        let empty = set.is_null() || set == &json!([]) || set == &json!({}) || set == &json!("");
        if SKIP.contains(&id) || SKIP_NAMES.contains(&name) || empty {
            continue;
        }
        match create_value_for(field, set) {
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

pub fn markdown_to_adf(text: &str) -> Value {
    adf::to_adf(&unwrap(text))
}

impl Create<'_> {
    fn story_assignee(&self, parent: Option<&TicketKey>) -> (Option<String>, &'static str) {
        let Some(parent) = parent else {
            return (None, "assignee: nobody (no story)");
        };
        let owner = self
            .board
            .read_ticket(parent, TicketScope::Assignee)
            .ok()
            .and_then(|ticket| ticket.assignee.and_then(|person| person.account_id));
        let me = self.board.me().ok().and_then(|person| person.account_id);
        match (owner, me) {
            (Some(owner), Some(me)) if owner == me => (Some(me.to_string()), "assignee: you"),
            (Some(_), Some(_)) => (None, "assignee: nobody (the story is not yours)"),
            _ => (None, "assignee: nobody (the story's assignee is unknown)"),
        }
    }

    fn needed(args: &Args, name: &str) -> Result<String, Failure> {
        args.flag(name)
            .map(String::from)
            .ok_or_else(|| usage(format!("{} jira create needs {name}", Binary::name())))
    }

    fn made_already(&self, parent: Option<&TicketKey>) -> Result<Option<TicketKey>, Fail> {
        let (project, summary) = (&self.project, &self.summary);
        let found = self.board.recent_created(project, parent.cloned())?;
        Ok(found
            .into_iter()
            .find(|one| {
                one.summary == summary.as_str()
                    && parent
                        .is_none_or(|key| one.parent.as_ref().is_none_or(|got| &got.key == key))
            })
            .map(|one| one.key))
    }

    pub(crate) fn run(word: &Word, file: &str) -> Reply {
        let args = word.args();
        let (project, kind, sibling) = (
            Self::needed(args, "--project")?,
            Self::needed(args, "--type")?,
            Self::needed(args, "--like")?,
        );
        let body = Wiki::read(file)?;
        let title = body
            .strip_prefix("# ")
            .and_then(|rest| rest.split_once('\n'))
            .ok_or_else(|| usage("the body must start with a \"# <title>\" line"))?;
        let (summary, text) = (title.0.trim().to_string(), unwrap(title.1));
        let board = word.open_board()?;
        Create {
            board,
            project,
            kind,
            sibling,
            summary,
            text,
            parent: args.flag("--parent"),
            labels: args.flag("--labels"),
            relates: args.flag("--relates"),
            dry_run: args.has("--dry-run"),
        }
        .make()
    }

    fn make(&self) -> Reply {
        let (project, kind, sibling) = (&self.project, &self.kind, &self.sibling);
        let (summary, text) = (&self.summary, &self.text);
        let sibling: TicketKey = sibling.parse()?;
        let types = self.board.issue_types(project).map_err(failure)?;
        let type_id = types
            .into_iter()
            .find(|one| one.name == kind.as_str())
            .map(|one| one.id)
            .ok_or_else(|| usage(format!("{project} has no issue type {kind}")))?;
        let listed = self
            .board
            .create_fields(project, &type_id)
            .map_err(failure)?;
        let like = self
            .board
            .read_ticket(&sibling, TicketScope::Full)
            .map_err(failure)?;
        let mut fields = json!({"project": {"key": project}, "issuetype": {"id": type_id}, "summary": summary,
            "description": adf::to_adf(text)});
        let parent = self
            .parent
            .map(str::parse::<TicketKey>)
            .transpose()?
            .or_else(|| like.parent.as_ref().map(|parent| parent.key.clone()));
        if let Some(parent) = &parent {
            fields["parent"] = json!({"key": parent});
        }
        let (copied_fields, copied, mut left) = copy_spec_fields(&listed, &like.raw_fields);
        if let Some(all) = fields.as_object_mut() {
            all.extend(copied_fields);
        }
        let (kept, dropped) = pick_labels(&like.labels, &format!("{summary}\n{text}"), self.labels);
        if !kept.is_empty() {
            fields["labels"] = json!(kept);
        }
        let (me, assignee_line) = self.story_assignee(parent.as_ref());
        if let Some(me) = me {
            fields["assignee"] = json!({"accountId": me});
        }
        left.push("sprint".into());
        let mut out = format!(
            "summary: {summary}\nparent: {} | copied from {sibling}: {}\nnot copied (planning or unknown format): {}\n{assignee_line}\nlabels kept: {}\nlabels left out: {}\n",
            parent.as_ref().map_or("", TicketKey::as_str),
            copied.join(", "),
            left.join(", "),
            kept.join(", "),
            dropped.join(", ")
        );
        if self.dry_run {
            let shown = serde_json::to_string_pretty(&fields["description"]).unwrap_or_default();
            let _ = writeln!(out, "{}", shown.chars().take(4000).collect::<String>());
            return Ok(out);
        }
        if let Some(key) = self.made_already(parent.as_ref()).map_err(failure)? {
            let _ = writeln!(
                out,
                "Already there {key} {}/browse/{key}",
                self.board.site()
            );
            return Ok(out);
        }
        let key = self
            .board
            .create_ticket(&TicketFields::from(fields))
            .map_err(failure)?;
        for other in self
            .relates
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            let other: TicketKey = other.parse()?;
            self.board
                .link_tickets("Relates", &key, &other)
                .map_err(failure)?;
        }
        let _ = writeln!(out, "created {key} {}/browse/{key}", self.board.site());
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/create.rs"]
mod tests;
