// The presses of a My PRs card that `prw` takes as the page sent them: a finding's mark and Send to my session, the session's
// moves, Rebase now, a check's Re-run, a teammate's comment's mark and Post, and the waits. Each is posted to its address
// with the PR it is for; the window works out none of them, it only says which one was pressed.
use crate::pending::{Control, Intent};
use serde_json::{json, Value};

/// One press of a card, besides the switches and the buttons `prw` names itself (`CardAction::Press`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MinePress {
    /// A finding's mark box: `mark` is the value of the choice (`done`, `not relevant`, `pick:review`, ... or empty for Open).
    Mark { id: String, mark: String },
    /// Send to my session: one finding's `id`, or every open one not told yet with none (Send all).
    Send { id: Option<String> },
    /// A move of the telling row: `how` is `start`, `stop`, `again`, `keep` or `throw`, with the session told, if any.
    Tell {
        how: String,
        session: String,
        name: String,
    },
    /// Rebase now (one key) or Rebase all behind (several), after the question.
    Rebase { keys: Vec<String> },
    /// Re-run on a failing check's pill: run the check's failed jobs again on GitHub.
    Rerun { check: String },
    /// A teammate's comment's mark: here only, nothing changes on GitHub.
    TeamMark { id: String, mark: String },
    /// Post the reply your session drafted on a teammate's thread.
    TeamPost { id: String },
    /// Waits for someone: who, what, an optional link and whether it holds the whole story.
    WaitSet {
        ticket: String,
        who: String,
        what: String,
        link: String,
        story: bool,
    },
    /// Clear the mark of someone the PRs wait for.
    WaitClear { ticket: String },
    /// Clear the wait for a PR of the ticket that closed unmerged.
    AfterClear,
}

impl MinePress {
    /// The address and the body of the page's own press that this is, for the PR `repo` #`number`.
    pub fn wire(&self, repo: &str, number: u32) -> (&'static str, Value) {
        let act = |word: &str, more: Value| {
            let mut body = json!({"action": word, "repo": repo, "pr": number});
            for (field, value) in more.as_object().into_iter().flatten() {
                body[field] = value.clone();
            }
            ("/api/action", body)
        };
        let own = |path: &'static str, more: Value| {
            let mut body = json!({"repo": repo, "pr": number});
            for (field, value) in more.as_object().into_iter().flatten() {
                body[field] = value.clone();
            }
            (path, body)
        };
        match self {
            MinePress::Mark { id, mark } => act("mark-finding", json!({"id": id, "mark": mark})),
            MinePress::Send { id: Some(id) } => act("thread-send", json!({"id": id})),
            MinePress::Send { id: None } => act("thread-send", json!({})),
            MinePress::Tell { how, session, name } => act(
                "thread-tell",
                json!({"do": how, "session": session, "name": name}),
            ),
            MinePress::Rebase { keys } => {
                ("/api/action", json!({"action": "rebase-now", "prs": keys}))
            }
            MinePress::Rerun { check } => act("check-rerun", json!({"check": check})),
            MinePress::TeamMark { id, mark } => {
                own("/api/teamcomments/mark", json!({"id": id, "mark": mark}))
            }
            MinePress::TeamPost { id } => own("/api/teamcomments/post", json!({"id": id})),
            MinePress::WaitSet {
                ticket,
                who,
                what,
                link,
                story,
            } => own(
                "/api/waits/set",
                json!({"ticket": ticket, "who": who, "what": what, "link": link, "story": story}),
            ),
            MinePress::WaitClear { ticket } => own("/api/waits/clear", json!({"ticket": ticket})),
            MinePress::AfterClear => own("/api/waits/after/clear", json!({})),
        }
    }

    pub fn control(&self) -> Control {
        let word = Control::Word;
        match self {
            MinePress::Rebase { .. } => Control::Rebase,
            MinePress::Mark { id, .. } => word(format!("mark:{id}")),
            MinePress::TeamMark { id, .. } => word(format!("team-mark:{id}")),
            MinePress::Tell { how, .. } => word(format!("tell:{how}")),
            MinePress::Send { id: Some(id) } => word(format!("send:{id}")),
            MinePress::Send { id: None } => word("send-all".to_string()),
            MinePress::Rerun { check } => word(format!("rerun:{check}")),
            MinePress::TeamPost { id } => word(format!("team-post:{id}")),
            MinePress::WaitSet { ticket, .. } => Self::wait_set(ticket),
            MinePress::WaitClear { ticket } => word(format!("wait-clear:{ticket}")),
            MinePress::AfterClear => word("after-clear".to_string()),
        }
    }

    pub fn wait_set(ticket: &str) -> Control {
        Control::Word(format!("wait-set:{ticket}"))
    }

    pub fn intent(&self) -> Option<Intent> {
        let words = match self {
            MinePress::Mark { mark, .. } | MinePress::TeamMark { mark, .. } => {
                return Some(Intent::Picked(mark.clone()))
            }
            MinePress::Rebase { .. } => "Rebasing\u{2026}",
            MinePress::Send { .. } => "Sending\u{2026}",
            MinePress::Tell { how, .. } => match how.as_str() {
                "start" => "Starting\u{2026}",
                "stop" => "Stopping\u{2026}",
                "again" => "Telling\u{2026}",
                "keep" => "Keeping\u{2026}",
                "throw" => "Setting aside\u{2026}",
                _ => "Sending\u{2026}",
            },
            MinePress::Rerun { .. } => "Re-running\u{2026}",
            MinePress::TeamPost { .. } => "Posting\u{2026}",
            MinePress::WaitSet { .. } => "Setting the wait\u{2026}",
            MinePress::WaitClear { .. } | MinePress::AfterClear => "Clearing\u{2026}",
        };
        Some(Intent::Words(words))
    }
}
