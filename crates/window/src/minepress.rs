use crate::pending::{Control, Intent};
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MinePress {
    Mark {
        id: String,
        mark: String,
    },
    Send {
        id: Option<String>,
    },
    Tell {
        how: String,
        session: String,
        name: String,
    },
    Rebase {
        keys: Vec<String>,
    },
    Rerun {
        check: String,
    },
    ChangeDone {
        id: String,
    },
    TeamMark {
        id: String,
        mark: String,
    },
    TeamPost {
        id: String,
    },
    WaitSet {
        ticket: String,
        who: String,
        what: String,
        link: String,
        story: bool,
    },
    WaitClear {
        ticket: String,
    },
    AfterClear,
    Reviewers {
        add: Vec<String>,
        remove: Vec<String>,
    },
    ConditionMet {
        n: usize,
    },
}

impl MinePress {
    pub fn wire(&self, pr: &PrKey) -> (&'static str, Value) {
        let (repo, number) = (pr.repo(), pr.number());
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
            MinePress::ChangeDone { id } => act("mark-finding", json!({"id": id, "mark": "done"})),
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
            MinePress::Reviewers { add, remove } => {
                act("pr-reviewers", json!({"add": add, "remove": remove}))
            }
            MinePress::ConditionMet { n } => own("/api/waits/met", json!({"n": n})),
        }
    }

    pub fn control(&self) -> Control {
        let word = Control::Word;
        match self {
            MinePress::Rebase { .. } => Control::Rebase,
            MinePress::Mark { id, .. } | MinePress::ChangeDone { id } => word(format!("mark:{id}")),
            MinePress::TeamMark { id, .. } => word(format!("team-mark:{id}")),
            MinePress::Tell { how, .. } => word(format!("tell:{how}")),
            MinePress::Send { id: Some(id) } => word(format!("send:{id}")),
            MinePress::Send { id: None } => word("send-all".to_string()),
            MinePress::Rerun { check } => word(format!("rerun:{check}")),
            MinePress::TeamPost { id } => word(format!("team-post:{id}")),
            MinePress::WaitSet { ticket, .. } => Self::wait_set(ticket),
            MinePress::WaitClear { ticket } => word(format!("wait-clear:{ticket}")),
            MinePress::AfterClear => word("after-clear".to_string()),
            MinePress::Reviewers { .. } => word("reviewers".to_string()),
            MinePress::ConditionMet { n } => word(format!("condition-met:{n}")),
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
            MinePress::ChangeDone { .. } | MinePress::ConditionMet { .. } => "Marking\u{2026}",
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
            MinePress::Reviewers { add, .. } if add.is_empty() => "Taking off\u{2026}",
            MinePress::Reviewers { .. } => "Asking\u{2026}",
        };
        Some(Intent::Words(words))
    }
}
