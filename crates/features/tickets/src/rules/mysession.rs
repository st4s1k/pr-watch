use serde_json::{json, Value};

pub const BY: &str = "Start in my session";
pub const PRESS: &str = "mine";
pub const TERM: &str = "term";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowVisibility {
    Open,
    Hidden,
}

pub struct MySessionPlan;

impl MySessionPlan {
    pub fn refusal(
        key: &str,
        story: Option<&str>,
        key_has_sessions: bool,
        story_has_sessions: bool,
    ) -> Option<String> {
        let blocker = if key_has_sessions {
            Some(key)
        } else if story_has_sessions {
            story
        } else {
            None
        };
        blocker.map(|one| format!("PR Watch's session is on {one}: Stop it on its card first"))
    }

    pub fn menu(
        claude: bool,
        startable: bool,
        row: RowVisibility,
        key: &str,
        yours_id: Option<&str>,
        refusal: Option<&str>,
    ) -> Value {
        if !claude || row == RowVisibility::Hidden {
            return json!([]);
        }
        if let Some(id) = yours_id {
            let session = json!({"id": id, "name": format!("{key}: your session on it")});
            return json!([{"label": "Open terminal", "act": TERM, "session": session}]);
        }
        if startable && refusal.is_none() {
            return json!([{"label": BY, "act": PRESS}]);
        }
        json!([])
    }

    pub fn already_running_refusal() -> &'static str {
        "Your session on it runs already: Open terminal is in its row's menu"
    }

    pub fn keep_valid_repo(kept: Option<&str>, is_known: bool) -> Option<&str> {
        kept.filter(|_| is_known)
    }

    pub fn missing_repo_refusal(key: &str) -> String {
        format!(
            "{key}: PR Watch cannot tell which repo it belongs to: Start asks, or name it in the ticket"
        )
    }

    pub fn prompt(key: &str) -> String {
        format!("let's work on {key}")
    }

    pub fn not_moved(key: &str, id: &str, why: &str) -> String {
        format!(
            "{key}: your session {id} is open and your claim stays, but the ticket did not move to Not yours: {why}. Claim on its row hands it back to PR Watch"
        )
    }

    pub fn claim_went(key: &str, id: &str) -> String {
        format!("{key}: your session {id} is open, but its claim went while it opened")
    }
}

#[cfg(test)]
#[path = "tests/mysession.rs"]
mod tests;
