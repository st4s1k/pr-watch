use prw_action::wire::{self, Args};
use prw_errors::Report;
use prw_reviews::Reported;
use prw_store::store;
use prw_types::binary::Binary;
use prw_types::failure::{usage, Failure, Reply};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::adapters::Adapters;

pub struct ReportWord<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
    pub args: &'a Args,
}

impl ReportWord<'_> {
    fn how() -> Failure {
        usage(format!(
            "usage: {} report \"<what went wrong>\" [--pr <repo> <number> | --pr <repo>#<number>] [--detail <text>] [--json]",
            Binary::name()
        ))
    }

    pub fn run(&self, text: &str, number: Option<&str>) -> Reply {
        let args = self.args;
        let mut error = Report::new("report", "warning", text);
        error.detail = args.flag("--detail").map(String::from);
        error.reporter = Report::caller();
        if let Some(pr) = args.flag("--pr") {
            let not_a_number = || usage("the PR is a number");
            let named = match (pr.contains('#'), number) {
                (true, _) => pr.parse::<PrKey>().map_err(|_| not_a_number())?,
                (false, Some(number)) => {
                    PrKey::of(pr.parse()?, number.parse().map_err(|_| not_a_number())?)
                }
                (false, None) => return Err(Self::how()),
            };
            error.repo = Some(named.repo().to_string());
            error.pr = Some(i64::try_from(named.number().get()).map_err(|_| not_a_number())?);
        } else if number.is_some() {
            return Err(Self::how());
        }
        let (record, new) = error
            .send(self.state_dir)
            .ok_or_else(|| usage("the error could not be kept in pr-watch.db"))?;
        let conn = store::open(&self.state_dir.db()).ok();
        if let (Some(session), Some(conn)) = (Report::session(), conn.as_ref()) {
            Reported::of(self.state_dir, self.adapters.sessions())
                .told(conn, &session, &record.id, text);
        }
        let waits = conn
            .as_ref()
            .and_then(|conn| Reported::waits(conn, &record.id));
        Ok(if args.json() {
            let mut one = record.json();
            one["new"] = json!(new);
            wire::json(json!({"error": one}))
        } else {
            let after = waits.map_or_else(String::new, |wait| {
                format!("The story's session {wait}: it hears this after.\n")
            });
            format!("{}: {}\n{after}", record.id, record.message)
        })
    }
}
