use prw_core::table::Owner;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::asks::Asks;
use crate::buildwaits::BuildWaits;
use crate::claimer::Claimer;
use crate::claims::Claims;
use crate::ended::Ended;
use crate::lefthand::LeftByHand;
use crate::localwork::LocalWork;
use crate::owedplan::OwedPlans;
use crate::prs::{Pr, TicketPrs};
use crate::question::Question;
use crate::read::{self, Read};
use crate::remind::Remind;
use crate::step;
use crate::steps::Steps;
use crate::teammate::TeammateWait;
use crate::ticket::Ticket;
use crate::work::Work;

pub struct Stage<'a> {
    pub conn: &'a Db,
    pub key: &'a str,
    pub prs: &'a TicketPrs,
}

impl Stage<'_> {
    fn owner_word(owner: Owner) -> &'static str {
        match owner {
            Owner::Session(_) | Owner::Itself => "working",
            Owner::You => "yours",
            Owner::App => "PR Watch",
            Owner::Github => "waits for GitHub",
            Owner::Teammates => "waits for teammates",
            Owner::Nobody => "",
        }
    }

    pub(crate) fn of(
        &self,
        state_dir: &StateDir,
        blocker: Option<&str>,
        by_itself: bool,
        teammate: Option<&TeammateWait>,
    ) -> Option<Value> {
        let row = Read::row(self.conn, self.key);
        self.of_row(state_dir, row.as_ref(), blocker, by_itself, teammate)
    }

    pub(crate) fn of_row(
        &self,
        state_dir: &StateDir,
        row: Option<&Value>,
        blocker: Option<&str>,
        by_itself: bool,
        teammate: Option<&TeammateWait>,
    ) -> Option<Value> {
        let Self { conn, key, prs } = *self;
        let ticket = Ticket::of(conn, key);
        let (state, since) = (ticket.step_word()?, ticket.since()?);
        let table = step::table();
        let known = table.state(&state)?;
        let claimed = (state == "not_yours")
            .then(|| Claimer::row_of(conn, key))
            .flatten();
        let parked = ticket.is_parked();
        let whose = if parked {
            "parked"
        } else if OwedPlans::waits(conn, &ticket) {
            Self::owner_word(Owner::App)
        } else if (Ended { state_dir }).of(conn, prs, key).is_some() {
            "yours"
        } else if ticket.starting(conn).is_some() {
            "session Starting"
        } else {
            Self::owner_word(known.owner)
        };
        let own = matches!(state.as_str(), "not_yours" | "moving_jira" | "done")
            .then(|| Claims::own_task(conn, key))
            .flatten();
        let task = LeftByHand::task(conn, key, Some(&state));
        let closed = row.is_some_and(read::done);
        if closed && (task.is_some() || own.is_some() || state == "not_yours") {
            return None;
        }
        let owned = task.is_some() || own.is_some();
        let steps_left = owned
            .then(|| Steps::left_line(state_dir, conn, key))
            .flatten();
        let mut reminded = Remind::said(conn, "step", key, since);
        let text = if let Some(left) = steps_left {
            format!("Yours · {left}")
        } else if owned && Steps::pressed(conn, key) {
            "Its steps are done".to_string()
        } else if let Some(task) = task {
            task
        } else if let Some(why) = own {
            format!("Your own task · {why}")
        } else if let Some(wait) = teammate {
            wait.text()
        } else if state == "waiting_for_gate" {
            reminded.clear();
            match ticket.gate(conn) {
                Ok(Some(gate)) => {
                    prw_sessions::Held::row_words(gate.until, prw_types::clock::now())
                }
                Ok(None) => known.word.to_string(),
                Err(why) => {
                    prw_core::log::action(&format!("tickets: {key}: gate note unread: {why}"));
                    known.word.to_string()
                }
            }
        } else if let Some(part) = LocalWork::failed_at(state_dir, key, Some(&state)) {
            format!("Local work · failed: {part}")
        } else if let Some(row) = claimed {
            row
        } else if state == "plan_ready" && by_itself && Claims::held(conn, key).is_none() {
            let wait = BuildWaits::row(conn, key, since);
            reminded = wait.amber.unwrap_or(reminded);
            wait.text
        } else if let Some(sibling) = blocker.filter(|_| state == "waits") {
            format!("Waits for {sibling}")
        } else if parked {
            match ticket.why() {
                Some(why) => format!("{} · parked: {why}", known.word),
                None => format!("{} · parked", known.word),
            }
        } else if whose.is_empty() {
            known.word.to_string()
        } else {
            format!("{} · {whose}", known.word)
        };
        let yours = text == format!("{} · {}", known.word, Self::owner_word(Owner::You));
        let mut line = json!({"state": state, "word": known.word, "version": ticket.version().to_string(), "text": text,
        "reminded": reminded, "asks": Question::asked(conn, key),
        "needed": Asks::needed(conn, key), "repo": Work::of(conn, key).map(|work| work.repo)});
        if yours {
            line["yours"] = json!(true);
        }
        if parked {
            line["parked"] = json!(true);
        }
        if let Some(wait) = teammate.filter(|wait| !owned && !wait.url.is_empty()) {
            line["href"] = json!(wait.url);
        }
        Some(line)
    }

    pub fn pr_line(conn: &Db, prs: &[Pr], step: Option<&str>) -> Option<Value> {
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
