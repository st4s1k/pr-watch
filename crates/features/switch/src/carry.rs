use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use prw_core::table::Who;

use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_pr::waits::Mark;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::Error;

const SHOWN: [&str; 8] = [
    "file", "line", "where", "title", "problem", "fix", "severity", "ac",
];

struct Final {
    pr: String,
    id: String,
    event: ItemEvent,
    detail: Option<Value>,
}

#[derive(Default)]
pub struct Plan {
    waits: Vec<(String, Mark)>,
    afters: Vec<(String, String)>,
    switches: Vec<(String, &'static str, bool)>,
    finals: Vec<Final>,
}

fn read(path: &Path) -> Result<Value, Error> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Value::Null),
        Err(why) => return Err(Error::Stored(format!("{}: {why}", path.display()))),
    };
    serde_json::from_str(&text).map_err(|why| Error::Stored(format!("{}: {why}", path.display())))
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

fn closing(mark: &str) -> Option<ItemEvent> {
    match mark {
        "done" => Some(ItemEvent::MarkDone),
        "not relevant" | "not a problem" => Some(ItemEvent::NotRelevant),
        "left as is" => Some(ItemEvent::Leave),
        _ => None,
    }
}

fn is_pr(key: &str) -> bool {
    key.contains('#')
}

impl Plan {
    pub fn read(state_dir: &StateDir) -> Result<Plan, Error> {
        let mut plan = Plan::default();
        plan.marks(state_dir)?;
        plan.switches(state_dir)?;
        plan.finals(state_dir)?;
        Ok(plan)
    }

    fn marks(&mut self, state_dir: &StateDir) -> Result<(), Error> {
        let waits = read(&state_dir.join("waits.json"))?;
        for (ticket, mark) in waits.as_object().into_iter().flatten() {
            let who = text(mark, "who");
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
        let after = read(&state_dir.join("after.json"))?;
        for (pr, entry) in after.as_object().into_iter().flatten() {
            let first = text(entry, "after");
            if is_pr(pr) && is_pr(&first) {
                self.afters.push((pr.clone(), first));
            }
        }
        Ok(())
    }

    fn switches(&mut self, state_dir: &StateDir) -> Result<(), Error> {
        let fix = read(&state_dir.join("autofix.json"))?;
        for (pr, on) in fix.as_object().into_iter().flatten() {
            if let (true, Some(on)) = (is_pr(pr), on.as_bool()) {
                self.switches.push((pr.clone(), "auto_fix", on));
            }
        }
        let push = read(&state_dir.join("fixpush.json"))?;
        for (pr, entry) in push.as_object().into_iter().flatten() {
            if is_pr(pr) && entry["stay"].as_bool() == Some(true) {
                self.switches.push((pr.clone(), "auto_push", false));
            }
        }
        Ok(())
    }

    fn finals(&mut self, state_dir: &StateDir) -> Result<(), Error> {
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
                let record = read(&reviews.join(&name).join(&file))?;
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
                        let number = prw_types::PrNumber::new(number);
                        let pr = name
                            .parse()
                            .map_or_else(|_| PrKey::empty(number), |repo| PrKey::new(repo, number))
                            .to_string();
                        self.finals.push(Final {
                            pr,
                            id: text(found, "id"),
                            event,
                            detail: Some(Value::Object(detail)),
                        });
                    }
                }
            }
        }
        let settled = read(&state_dir.join("settle.json"))?;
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
        Ok(())
    }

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

    pub fn apply(&self, reg: &Registry, conn: &mut Db, now: i64) -> Result<(), Error> {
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
    fn close(
        &self,
        reg: &Registry,
        conn: &mut Db,
        now: i64,
    ) -> Result<(), prw_types::failure::Failure> {
        let item = PrItem::of(&self.pr, &self.id).machine(conn)?;
        if item.row().is_some() {
            return Ok(());
        }
        keep::Keep::on(conn).put_item(&self.pr, &self.id, "finding")?;
        if let Some(detail) = &self.detail {
            PrItem::of(&self.pr, &self.id).set_detail(conn, &detail.to_string())?;
        }
        for (event, who) in [(ItemEvent::Found, Who::App), (self.event, Who::You)] {
            PrItem::of(&self.pr, &self.id)
                .machine(conn)?
                .advance(event, who)
                .why("carried over from the old app")
                .send(conn, reg, now)?;
        }
        Ok(())
    }
}
