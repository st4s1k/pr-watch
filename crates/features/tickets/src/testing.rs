use prw_core::config::Settings;
use prw_core::ticketboard::TicketBoard;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

const KEPT: &str = "tickets-statuses";
const DAY: i64 = 86_400;

pub struct Testing(Vec<String>);

impl std::ops::Deref for Testing {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.0
    }
}

impl Testing {
    fn statuses(conn: &mut Connection, board: &dyn TicketBoard, now: i64) -> Vec<String> {
        let kept: Value = keep::Keep::on(conn)
            .serve_get(KEPT)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let site = board.site();
        let fresh = kept["site"] == site && kept["at"].as_i64().is_some_and(|at| now - at < DAY);
        let names = if fresh {
            kept["names"].clone()
        } else {
            match board.all_statuses() {
                Ok(listed) => {
                    let names: Vec<&str> = listed
                        .iter()
                        .map(|one| one.name.as_str())
                        .filter(|name| !name.is_empty())
                        .collect();
                    let put = json!({"site": site, "at": now, "names": names});
                    let _ = keep::Keep::on(conn).serve_put(KEPT, &put.to_string());
                    put["names"].clone()
                }
                Err(_) => kept["names"].clone(),
            }
        };
        names
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect()
    }

    pub fn given(state_dir: &StateDir) -> Self {
        Self(
            Settings::of(state_dir).setting("tickets")["testing_statuses"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect(),
        )
    }

    pub fn read(state_dir: &StateDir, conn: &mut Connection, board: &dyn TicketBoard) -> Self {
        let extra = Self::given(state_dir);
        let mut found: Vec<String> = Vec::new();
        for name in Self::statuses(conn, board, clock::now()) {
            if extra.named(&name) && !found.iter().any(|one| one.eq_ignore_ascii_case(&name)) {
                found.push(name);
            }
        }
        Self(found)
    }

    pub fn named(&self, name: &str) -> bool {
        let text = name.trim().to_lowercase();
        !text.is_empty()
            && (text.contains("test")
                || text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == "qa")
                || self.0.iter().any(|one| one.to_lowercase() == text))
    }

    pub fn deployed(name: &str, category: &str) -> bool {
        let text = name.trim().to_lowercase();
        category == crate::read::DONE || text.contains("deployed") || text.contains("verified")
    }

    pub fn delivered(&self, name: &str) -> bool {
        self.named(name) || Self::deployed(name, "")
    }
}

#[cfg(test)]
#[path = "tests/testing.rs"]
mod tests;
