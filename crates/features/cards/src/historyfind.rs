use prw_core::githost::EndedPr;
use prw_core::githost::GitHost;
use prw_pr::read::Node;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::reposlug::RepoSlug;
use prw_types::TicketKey;
use serde_json::{json, Value};

pub const FOUND_KEY: &str = "history-found";
const LATE_LISTING: i64 = clock::DAY;

pub struct HistoryFind<'a> {
    pub conn: &'a Db,
    pub account: &'a dyn GitHost,
    pub hosts: &'a [String],
    pub round: i64,
    pub now: i64,
}

impl HistoryFind<'_> {
    pub fn kept(conn: &Db) -> Value {
        let parsed = keep::Keep::on(conn)
            .serve_get(FOUND_KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        match parsed {
            Some(mut value) if value.is_object() => {
                if !value["at"].is_object() {
                    value["at"] = json!({});
                }
                if !value["prs"].is_array() {
                    value["prs"] = json!([]);
                }
                value
            }
            _ => json!({"at": {}, "prs": []}),
        }
    }

    pub fn run(&self, open: bool) -> Result<Value, Failure> {
        let kept = Self::kept(self.conn);
        if !open {
            return Ok(Self::view(&kept, self.account, self.hosts, self.now));
        }
        let (found, changed) =
            Self::fetch_delta(kept, self.account, self.hosts, self.round, self.now);
        if changed {
            Self::save(self.conn, &found)?;
        }
        Ok(Self::view(&found, self.account, self.hosts, self.now))
    }

    pub fn view(found: &Value, account: &dyn GitHost, hosts: &[String], now: i64) -> Value {
        let mut current: Vec<(&str, String)> = Vec::new();
        for host in hosts {
            if let Ok(login) = prw_core::login::LoginCache::resolve(host, account, now) {
                current.push((host.as_str(), login.to_string()));
            }
        }
        let mut at = serde_json::Map::new();
        if let Some(map) = found["at"].as_object() {
            for (host, login) in &current {
                let key = format!("{host}/{login}");
                if let Some(value) = map.get(&key) {
                    at.insert(key, value.clone());
                }
            }
        }
        let prs: Vec<Value> = found["prs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| {
                let Some(host) = item["host"].as_str() else {
                    return false;
                };
                let Some(login) = item["login"].as_str() else {
                    return false;
                };
                current
                    .iter()
                    .any(|(h, l)| *h == host && l.as_str() == login)
            })
            .cloned()
            .collect();
        json!({"at": at, "prs": prs})
    }

    pub fn fetch_delta(
        mut found: Value,
        account: &dyn GitHost,
        hosts: &[String],
        round: i64,
        now: i64,
    ) -> (Value, bool) {
        let mut changed = false;
        for host in hosts {
            let Ok(login) = prw_core::login::LoginCache::resolve(host, account, now) else {
                continue;
            };
            let at_key = format!("{host}/{login}");
            let last = found["at"][&at_key].as_str().and_then(clock::parse);
            if last.is_some_and(|last| round <= last) {
                continue;
            }
            let since = last.map(|last| clock::stamp(last - LATE_LISTING));
            let Ok(ended) = account.my_ended(host, since) else {
                continue;
            };
            Self::merge_lines(&mut found["prs"], host, login.as_str(), &ended);
            found["at"][&at_key] = json!(clock::stamp(now));
            changed = true;
        }
        if changed {
            if let Some(prs) = found["prs"].as_array_mut() {
                prs.sort_by(|a, b| {
                    let da = a["day"].as_str().unwrap_or("");
                    let db = b["day"].as_str().unwrap_or("");
                    db.cmp(da).then_with(|| {
                        b["key"]
                            .as_str()
                            .unwrap_or("")
                            .cmp(a["key"].as_str().unwrap_or(""))
                    })
                });
            }
        }
        (found, changed)
    }

    pub fn save(conn: &Db, found: &Value) -> Result<(), Failure> {
        keep::Keep::on(conn).serve_put(FOUND_KEY, &found.to_string())
    }

    fn merge_lines(prs: &mut Value, host: &str, login: &str, ended: &[EndedPr]) {
        let Some(list) = prs.as_array_mut() else {
            return;
        };
        for pr in ended {
            let Ok(slug) = pr.repo.parse::<RepoSlug>() else {
                continue;
            };
            let key = PrKey::from_slug(slug, pr.number).to_string();
            let (state, day) = match &pr.merged {
                Some(merged) => ("merged", merged.as_str()),
                None => ("closed", pr.closed.as_str()),
            };
            let ticket = Node::ticket_in(&pr.head, &pr.title, &pr.body)
                .as_ref()
                .map(TicketKey::to_string)
                .unwrap_or_default();
            let entry = json!({
                "key": key,
                "host": host,
                "login": login,
                "title": pr.title,
                "state": state,
                "day": day,
                "url": pr.url,
                "ticket": ticket,
            });
            match list.iter().position(|item| {
                item["key"] == key.as_str() && item["host"] == host && item["login"] == login
            }) {
                Some(at) => list[at] = entry,
                None => list.push(entry),
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/historyfind.rs"]
mod tests;
