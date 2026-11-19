//! What you set per PR in the old app comes over once, from its files into pr-watch.db: wait marks (`waits.json`) and
//! the PRs that merge after another (`after.json`), each PR's Auto-fix (`autofix.json`) and Auto-push (`fixpush.json`,
//! its switch only), and your final marks on findings (`markBy` "you" in the private reviews' records under
//! `self-review/`, and the picks of yours in `settle.json`). Only history starts empty. Not carried: `branchhold.json`
//! (a lock that lapses in 60 minutes), `claimwait.json` (a 10-minute timer), `macwait/` and `machold/` (marks of
//! sessions that waited for the Mac, each tied to a process that is gone). The old files stay where they are.
use std::fs;
use std::path::Path;

use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, DETAIL};
use prw_pr::waits::Mark;
use serde_json::Value;

use crate::Error;

/// The finding's fields the card shows.
const SHOWN: [&str; 8] = [
    "file", "line", "where", "title", "problem", "fix", "severity", "ac",
];

/// A final mark of yours: the item to make, the event that closes it and what the card shows of it.
struct Final {
    pr: String,
    id: String,
    event: ItemEvent,
    detail: Option<Value>,
}

/// Everything the old files hold that comes over.
#[derive(Default)]
pub struct Plan {
    waits: Vec<(String, Mark)>,
    afters: Vec<(String, String)>,
    switches: Vec<(String, &'static str, bool)>,
    finals: Vec<Final>,
}

fn read(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

/// The event that closes a finding with this mark of yours, in the item table's words.
fn closing(mark: &str) -> Option<ItemEvent> {
    match mark {
        "done" => Some(ItemEvent::MarkDone),
        "not relevant" | "not a problem" => Some(ItemEvent::NotRelevant),
        "left as is" => Some(ItemEvent::Leave),
        _ => None,
    }
}

/// `<repo>#<pr>`: a key of a PR; the file's other keys (`met`) are not.
fn is_pr(key: &str) -> bool {
    key.contains('#')
}

impl Plan {
    /// What the old state holds that comes over.
    pub fn read(state_dir: &StateDir) -> Plan {
        let mut plan = Plan::default();
        plan.marks(state_dir);
        plan.switches(state_dir);
        plan.finals(state_dir);
        plan
    }

    fn marks(&mut self, state_dir: &StateDir) {
        let waits = read(&state_dir.join("waits.json"));
        for (ticket, mark) in waits.as_object().into_iter().flatten() {
            let who = text(mark, "who");
            // a mark set on a PR holds it and the PRs built on it; one with no PR holds its ticket's every PR
            let at = Some(text(mark, "pr")).filter(|pr| !pr.is_empty());
            if !who.is_empty() {
                let mark = Mark {
                    who,
                    what: text(mark, "what"),
                    link: text(mark, "link"),
                    by: text(mark, "by"),
                    at: text(mark, "at"),
                };
                self.waits
                    .push((at.unwrap_or_else(|| ticket.clone()), mark));
            }
        }
        let after = read(&state_dir.join("after.json"));
        for (pr, entry) in after.as_object().into_iter().flatten() {
            // "<repo>" with no number is a PR that was not open yet: prw settles that by itself, so it stays behind
            let first = text(entry, "after");
            if is_pr(pr) && is_pr(&first) {
                self.afters.push((pr.clone(), first));
            }
        }
    }

    fn switches(&mut self, state_dir: &StateDir) {
        let fix = read(&state_dir.join("autofix.json"));
        for (pr, on) in fix.as_object().into_iter().flatten() {
            if let (true, Some(on)) = (is_pr(pr), on.as_bool()) {
                self.switches.push((pr.clone(), "auto_fix", on));
            }
        }
        let push = read(&state_dir.join("fixpush.json"));
        for (pr, entry) in push.as_object().into_iter().flatten() {
            if is_pr(pr) && entry["stay"].as_bool() == Some(true) {
                self.switches.push((pr.clone(), "auto_push", false));
            }
        }
    }

    /// The findings of the private reviews' records that you marked, then the picks of yours in `settle.json`.
    fn finals(&mut self, state_dir: &StateDir) {
        let reviews = state_dir.join("self-review");
        for repo in fs::read_dir(&reviews).into_iter().flatten().flatten() {
            let name = repo.file_name().to_string_lossy().into_owned();
            for file in fs::read_dir(repo.path()).into_iter().flatten().flatten() {
                let file = file.file_name().to_string_lossy().into_owned();
                let Some(number) = file
                    .strip_suffix(".json")
                    .and_then(|n| n.parse::<u64>().ok())
                else {
                    continue;
                };
                let record = read(&reviews.join(&name).join(&file));
                for found in record["findings"].as_array().into_iter().flatten() {
                    let event = closing(found["mark"].as_str().unwrap_or_default());
                    if let (Some(event), "you") =
                        (event, found["markBy"].as_str().unwrap_or_default())
                    {
                        let detail: serde_json::Map<String, Value> = SHOWN
                            .iter()
                            .filter(|key| !found[**key].is_null())
                            .map(|key| (key.to_string(), found[*key].clone()))
                            .collect();
                        self.finals.push(Final {
                            pr: PrKey::new(&name, number).to_string(),
                            id: text(found, "id"),
                            event,
                            detail: Some(Value::Object(detail)),
                        });
                    }
                }
            }
        }
        let settled = read(&state_dir.join("settle.json"));
        for (pr, debates) in settled.as_object().into_iter().flatten() {
            for (id, debate) in debates.as_object().into_iter().flatten() {
                let event = closing(debate["state"].as_str().unwrap_or_default());
                let known = self.finals.iter().any(|one| one.pr == *pr && one.id == *id);
                if let (Some(event), "you", false) =
                    (event, debate["by"].as_str().unwrap_or_default(), known)
                {
                    self.finals.push(Final {
                        pr: pr.clone(),
                        id: id.clone(),
                        event,
                        detail: None,
                    });
                }
            }
        }
        self.finals
            .retain(|one| is_pr(&one.pr) && !one.id.is_empty());
    }

    /// One line: how much comes over (or came), "nothing" when there is nothing.
    pub fn words(&self) -> String {
        let counts = [
            (self.waits.len(), "wait marks"),
            (self.afters.len(), "merge-after marks"),
            (self.switches.len(), "switches"),
            (self.finals.len(), "final marks"),
        ];
        let said: Vec<String> = counts
            .iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, what)| format!("{count} {what}"))
            .collect();
        if said.is_empty() {
            "nothing to carry over".into()
        } else {
            said.join(", ")
        }
    }

    /// Put everything in pr-watch.db: a mark or switch is replaced, an item already there is left as it is.
    pub fn apply(&self, reg: &Registry, conn: &mut Connection, now: i64) -> Result<(), Error> {
        for (key, mark) in &self.waits {
            mark.put(conn, key)?;
        }
        for (pr, first) in &self.afters {
            Mark::put_after(conn, pr, first)?;
        }
        for (pr, name, on) in &self.switches {
            keep::Keep::on(conn).put_switch(pr, name, *on)?;
        }
        for one in &self.finals {
            one.close(reg, conn, now)?;
        }
        Ok(())
    }
}

impl Final {
    /// One final mark: the item found, then closed by you.
    fn close(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        now: i64,
    ) -> Result<(), prw_core::wire::Failure> {
        let item = PrItem::of(&self.pr, &self.id).machine(conn)?;
        if item.row().is_some() {
            return Ok(());
        }
        keep::Keep::on(conn).put_item(&self.pr, &self.id, "finding")?;
        if let Some(detail) = &self.detail {
            keep::Keep::on(conn).note_put(DETAIL, item.key(), &detail.to_string())?;
        }
        for (event, who) in [(ItemEvent::Found, Who::App), (self.event, Who::You)] {
            item.advance(event, who)
                .why("carried over from the old app")
                .send(conn, reg, now)?;
        }
        Ok(())
    }
}
