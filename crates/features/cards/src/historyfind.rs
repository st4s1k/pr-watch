use prw_core::account::Account;
use prw_pr::read::Node;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::reposlug::RepoSlug;
use prw_types::TicketKey;
use serde_json::{json, Value};

pub const FOUND_KEY: &str = "history-found";
const ENDED: &str = "is:pr author:@me is:closed";
const LATE_LISTING: i64 = clock::DAY;

pub struct HistoryFind<'a> {
    pub conn: &'a Connection,
    pub account: &'a dyn Account,
    pub hosts: &'a [String],
    pub round: i64,
    pub now: i64,
}

impl HistoryFind<'_> {
    pub fn kept(conn: &Connection) -> Value {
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
        let mut found = Self::kept(self.conn);
        if !open {
            return Ok(found);
        }
        let mut changed = false;
        for host in self.hosts {
            let last = found["at"][host].as_str().and_then(clock::parse);
            if last.is_some_and(|last| self.round <= last) {
                continue;
            }
            let query = match last {
                Some(last) => format!("{ENDED} closed:>={}", clock::stamp(last - LATE_LISTING)),
                None => ENDED.to_string(),
            };
            let Ok(out) = self.account.searched_prs(host, &query) else {
                continue;
            };
            Self::merge_lines(&mut found["prs"], host, &out);
            found["at"][host] = json!(clock::stamp(self.now));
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
            keep::Keep::on(self.conn).serve_put(FOUND_KEY, &found.to_string())?;
        }
        Ok(found)
    }

    fn merge_lines(prs: &mut Value, host: &str, nodes: &[Value]) {
        let Some(list) = prs.as_array_mut() else {
            return;
        };
        for node in nodes {
            let Some(slug) = node["repository"]["nameWithOwner"]
                .as_str()
                .and_then(|repo| repo.parse::<RepoSlug>().ok())
            else {
                continue;
            };
            let Some(number) = node["number"].as_u64().map(PrNumber::new) else {
                continue;
            };
            let key = PrKey::from_slug(slug, number).to_string();
            let text = |field: &str| node[field].as_str().unwrap_or("");
            let merged = node["mergedAt"].is_string();
            let state = if merged { "merged" } else { "closed" };
            let day = if merged {
                text("mergedAt")
            } else {
                text("closedAt")
            };
            let ticket = Node::ticket_in(text("headRefName"), text("title"), text("body"))
                .as_ref()
                .map(TicketKey::to_string)
                .unwrap_or_default();
            let entry = json!({
                "key": key,
                "host": host,
                "title": text("title"),
                "state": state,
                "day": day,
                "url": text("url"),
                "ticket": ticket,
            });
            match list.iter().position(|item| item["key"] == key.as_str()) {
                Some(at) => list[at] = entry,
                None => list.push(entry),
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/historyfind.rs"]
mod tests;
