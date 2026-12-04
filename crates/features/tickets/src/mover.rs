use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use prw_core::log;
use serde_json::Value;

use crate::columns::Columns;
use crate::moves::lowered;
use crate::path::{self, Transitions};
use crate::read;
use crate::standing::Slot;

pub use prw_jira::NOT_YET;

pub(crate) const EMPTY_NOTE: &str = "For QA is empty. Write the note, or does it need none?";
pub(crate) const REOPENED: &str = "Reopened";
pub(crate) const STUCK: &str = "Jira has no way";
pub(crate) const PAST: &str = "Nothing is left to move:";

fn issue(key: &str) -> String {
    format!("/rest/api/3/issue/{key}")
}

fn transition<'a>(listed: &'a [Value], status: &str) -> Option<&'a Value> {
    listed
        .iter()
        .find(|one| path::plain(one["to"]["name"].as_str().unwrap_or("")) == path::plain(status))
}

pub(crate) enum Qa {
    Can,
    Cannot,
    Empty(String),
}

impl Qa {
    pub(crate) fn read(jira: &dyn JiraRest, story: &str) -> Result<Qa, Fail> {
        let page = format!("{}/browse/{story}", jira.site());
        for comment in prw_jira::Issue::of(jira, story).comments()? {
            let Some(text) = prw_jira::status_text(&comment) else {
                continue;
            };
            let lines: Vec<String> = text
                .lines()
                .map(|line| line.trim().to_lowercase())
                .filter(|line| !line.is_empty())
                .collect();
            let after = |line: &str, label: &str| {
                line.strip_prefix(label)
                    .map(|rest| rest.trim_start_matches(':').trim().to_string())
            };
            let notes: Vec<String> = lines
                .iter()
                .enumerate()
                .filter_map(|(at, line)| {
                    let said = after(line, "can qa test it").or_else(|| after(line, "for qa"))?;
                    let said = if said.is_empty() {
                        lines.get(at + 1)?.clone()
                    } else {
                        said
                    };
                    Some(said)
                })
                .collect();
            let id = comment["id"].as_str().unwrap_or("");
            let link = format!("{page}?focusedCommentId={id}");
            if notes.iter().all(|note| *note == NOT_YET.to_lowercase()) {
                return Ok(Qa::Empty(link));
            }
            return Ok(if notes.iter().any(|note| note.starts_with("no")) {
                Qa::Cannot
            } else {
                Qa::Can
            });
        }
        Ok(Qa::Empty(page))
    }
}

pub(crate) enum Note {
    Target(String),
    Empty(String),
}

impl Note {
    pub(crate) fn target(self, status: &str) -> String {
        match self {
            Note::Target(target) => target,
            Note::Empty(_) => status.to_string(),
        }
    }
}

pub(crate) struct Mover<'a> {
    pub(crate) jira: &'a dyn JiraRest,
}

impl Mover<'_> {
    pub(crate) fn to_status(
        &self,
        slot: Slot,
        status: &str,
        why: &str,
        columns: Option<&Columns>,
    ) -> Result<String, Fail> {
        let Slot { key, point } = slot;
        let jira = self.jira;
        let ticket = jira.get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
        let fields = &ticket["fields"];
        let name = fields["status"]["name"]
            .as_str()
            .unwrap_or("its status")
            .to_string();
        let category = fields["status"]["statusCategory"]["key"]
            .as_str()
            .unwrap_or("");
        if path::plain(&name) == path::plain(status) {
            return Ok(format!("Already in {status}"));
        }
        if Columns::passed(columns, &name, category, status) {
            return Ok(format!("{PAST} it is in {name}, past {status}."));
        }
        if point == "start" && category != read::TODO {
            return Ok(format!("Left in {name}: not To Do"));
        }
        self.go(slot, &name, fields, status, why)
    }

    fn go(
        &self,
        slot: Slot,
        name: &str,
        fields: &Value,
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let (jira, key) = (self.jira, slot.key);
        let moves = jira.get(&format!("{}/transitions", issue(key)))?;
        let offered: Vec<Value> = moves["transitions"].as_array().cloned().unwrap_or_default();
        if let Some(chosen) = transition(&offered, status) {
            self.send(key, chosen)?;
            let moved = chosen["to"]["name"].as_str().unwrap_or(status);
            log::action(&format!(
                "{key}: moved to {moved} in Jira, {}",
                lowered(why)
            ));
            return Ok(format!("Moved to {moved}"));
        }
        let (project, kind) = Self::sort(key, fields);
        let transitions = Transitions {
            jira,
            project: &project,
            kind: &kind,
        };
        if let Some(route) = transitions.shortest(name, &offered, status)? {
            return self.walk(slot, name, offered, &route, status, why);
        }
        let targets: Vec<&str> = offered
            .iter()
            .filter_map(|one| one["to"]["name"].as_str())
            .collect();
        let offers = if targets.is_empty() {
            format!("Jira offers no move from {name}.")
        } else {
            format!("Jira offers {} from {name}.", targets.join(", "))
        };
        Ok(format!("{STUCK} from {name} to {status}.\n{offers}"))
    }

    fn sort(key: &str, fields: &Value) -> (String, String) {
        let project = fields["project"]["key"].as_str().map_or_else(
            || key.rsplit_once('-').map_or("", |p| p.0).to_string(),
            String::from,
        );
        let kind = fields["issuetype"]["name"].as_str().unwrap_or("");
        (project, kind.to_string())
    }

    pub(crate) fn way(&self, key: &str, status: &str) -> Result<bool, Fail> {
        let jira = self.jira;
        let ticket = jira.get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
        let fields = &ticket["fields"];
        let moves = jira.get(&format!("{}/transitions", issue(key)))?;
        let offered: Vec<Value> = moves["transitions"].as_array().cloned().unwrap_or_default();
        if transition(&offered, status).is_some() {
            return Ok(true);
        }
        let (project, kind) = Self::sort(key, fields);
        let transitions = Transitions {
            jira,
            project: &project,
            kind: &kind,
        };
        let name = fields["status"]["name"].as_str().unwrap_or("");
        Ok(transitions.shortest(name, &offered, status)?.is_some())
    }

    pub(crate) fn reopen(&self, key: &str) -> Result<String, Fail> {
        let ticket = self
            .jira
            .get(&format!("{}?fields=status,issuetype,project", issue(key)))?;
        let fields = &ticket["fields"];
        let name = fields["status"]["name"].as_str().unwrap_or("its status");
        let category = fields["status"]["statusCategory"]["key"]
            .as_str()
            .unwrap_or("");
        if path::plain(name) == path::plain(REOPENED) {
            return Ok(format!("Already in {REOPENED}"));
        }
        if category != read::DONE {
            return Ok(format!("{key} is not done in Jira: it is in {name}"));
        }
        self.go(
            Slot {
                key,
                point: "reopen",
            },
            name,
            fields,
            REOPENED,
            "you asked for it",
        )
    }

    fn send(&self, key: &str, chosen: &Value) -> Result<(), Fail> {
        prw_jira::Issue::of(self.jira, key).transition(chosen["id"].as_str().unwrap_or(""))
    }

    fn walk(
        &self,
        slot: Slot,
        from: &str,
        offers: Vec<Value>,
        route: &[String],
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let key = slot.key;
        let (mut at, mut offered) = (from.to_string(), Some(offers));
        for step in route {
            let listed = match offered.take() {
                Some(listed) => listed,
                None => self.jira.get(&format!("{}/transitions", issue(key)))?["transitions"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            };
            let chosen = transition(&listed, step).ok_or_else(|| Fail::Failed {
                status: None,
                line: format!("Jira no longer offers a move from {at} to {step}"),
            })?;
            self.send(key, chosen)?;
            at = chosen["to"]["name"].as_str().unwrap_or(step).to_string();
            let way = if Some(step) == route.last() {
                String::new()
            } else {
                format!("on its way to {status}, ")
            };
            log::action(&format!(
                "{key}: moved to {at} in Jira, {way}{}",
                lowered(why)
            ));
        }
        Ok(format!("Moved to {at}"))
    }
}
