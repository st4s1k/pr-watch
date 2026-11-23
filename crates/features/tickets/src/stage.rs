//! A row's two grey lines from the kept state: the step's word with whose move it is ("Building · working"), and the
//! ticket's PR ("#172 open · in review" while any PR is open; "#169 merged · after-merge waits" only once every PR is
//! merged or closed and the ticket is finishing).

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Owner;
use serde_json::{json, Value};

use crate::asks::Asks;
use crate::auto::builds_by_itself;
use crate::claimer::Claimer;
use crate::claims::Claims;
use crate::ended::Ended;
use crate::prs::Pr;
use crate::question::Question;
use crate::remind::Remind;
use crate::step;
use crate::ticket::Ticket;
use crate::work::Work;

/// The row's grey lines of the ticket `key`.
pub struct Stage<'a> {
    pub conn: &'a Connection,
    pub key: &'a str,
}

impl Stage<'_> {
    /// Whose move it is, as the row says it.
    fn owner_word(owner: Owner) -> &'static str {
        match owner {
            Owner::Session(_) | Owner::Itself => "working",
            Owner::You => "yours",
            Owner::App => "PR Watch",
            Owner::Github => "waits for GitHub",
            Owner::Nobody => "",
        }
    }

    /// The kept step of `key` as the row shows it: {"state", "word", "version", "text", "reminded", "asks" (its open
    /// question), "needed" (a ticket it asks for), "repo"}, none before any.
    /// `blocker`: the sibling a waiting subtask waits for.
    /// `by_itself`: Build by itself is on, so a plan that is ready says it builds by itself.
    pub fn of(
        &self,
        state_dir: &StateDir,
        blocker: Option<&str>,
        by_itself: bool,
    ) -> Option<Value> {
        let Self { conn, key } = *self;
        let ticket = Ticket::of(conn, key);
        let (state, since) = (ticket.step_word()?, ticket.since()?);
        let table = step::table();
        let known = table.state(&state)?;
        let claimed = (state == "not_yours")
            .then(|| Claimer::row_of(conn, key))
            .flatten();
        let whose = match (state.as_str(), blocker) {
            ("waits", Some(sibling)) => format!("waits for {sibling}"),
            _ if Ended { state_dir }.of(conn, key).is_some() => "yours".to_string(),
            _ if ticket.starting(conn).is_some() => "session Starting".to_string(),
            _ => Self::owner_word(known.owner).to_string(),
        };
        let own = matches!(state.as_str(), "not_yours" | "moving_jira" | "done")
            .then(|| Claims::own_task(conn, key))
            .flatten();
        let text = if let Some(why) = own {
            format!("Your own task · {why}")
        } else if let Some(row) = claimed {
            row
        } else if state == "plan_ready" && by_itself && Claims::held(conn, key).is_none() {
            builds_by_itself(since)
        } else if whose.is_empty() {
            known.word.to_string()
        } else {
            format!("{} · {whose}", known.word)
        };
        Some(
            json!({"state": state, "word": known.word, "version": ticket.version().to_string(), "text": text,
            "reminded": Remind::said(conn, "step", key, since), "asks": Question::asked(conn, key),
            "needed": Asks::needed(conn, key), "repo": Work::of(conn, key).map(|work| work.repo)}),
        )
    }

    /// The line of the ticket's PRs, none when they say nothing new: `step` is the ticket's kept step.
    pub fn pr_line(conn: &Connection, prs: &[Pr], step: Option<&str>) -> Option<Value> {
        let link = |pr: &Pr| format!("#my-prs/{}/{}", pr.repo, pr.number);
        if let Some(open) = prs.iter().find(|pr| pr.open()) {
            let word = open.word(conn);
            let text = if word.is_empty() {
                format!("#{} open", open.number)
            } else {
                format!("#{} open · {word}", open.number)
            };
            return Some(json!({"kind": "pr", "text": text, "href": link(open)}));
        }
        let merged = prs
            .iter()
            .find(|pr| pr.merged)
            .filter(|_| step == Some("finishing"))?;
        Some(
            json!({"kind": "pr", "text": format!("#{} merged · after-merge waits", merged.number), "href": link(merged)}),
        )
    }
}
