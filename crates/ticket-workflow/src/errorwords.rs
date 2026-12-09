use prw_action::wire::{self, Args};
use prw_cli::report::ReportWord;
use prw_errors::Record;
use prw_types::clock;
use prw_types::failure::{refused, usage, Reply};
use serde_json::json;

use crate::app::App;

const ERRORS_SHAPE: u32 = 2;

pub struct ErrorWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl ErrorWords<'_> {
    pub fn report(&self, text: &str, number: Option<&str>) -> Reply {
        let state_dir = self.app.state_dir();
        ReportWord {
            state_dir,
            args: self.args,
        }
        .run(
            text,
            number,
            || self.app.open().ok(),
            |conn, session, id, said| {
                prw_reviews::Reported::of(state_dir, self.app.adapters().sessions())
                    .told(conn, session, id, said);
            },
        )
    }

    fn line(record: &Record) -> String {
        let state = if record.acknowledged() {
            "acknowledged"
        } else if record.recovered_at.is_some() {
            "fixed"
        } else {
            "open"
        };
        let back = if record.back { ", back" } else { "" };
        format!(
            "{} [{}] {}: {} ({} times, last {}, {state}{back})\n",
            record.id,
            record.severity,
            record.source,
            record.message,
            record.count,
            clock::stamp(record.last_seen)
        )
    }

    pub fn errors(&self) -> Reply {
        let args = self.args;
        let conn = self.app.open()?;
        let all = prw_errors::Record::list(&conn, true).map_err(|why| usage(why.to_string()))?;
        let (open, worst) = prw_errors::Record::summary(&all);
        let shown: Vec<&Record> = all
            .iter()
            .filter(|r| args.has("--all") || !r.resolved())
            .collect();
        if args.json() {
            let records: Vec<_> = shown.iter().map(|r| r.json()).collect();
            return Ok(wire::json_versioned(
                ERRORS_SHAPE,
                json!({"errors": records, "summary": {"open": open, "worst": worst}}),
            ));
        }
        if shown.is_empty() {
            return Ok("No errors that need you.\n".into());
        }
        Ok(shown.iter().map(|r| Self::line(r)).collect())
    }

    pub fn acknowledge(&self, ids: &[&str]) -> Reply {
        let args = self.args;
        if ids.is_empty() && !args.has("--all") {
            return Err(usage("usage: prw errors-ack <id>... | --all"));
        }
        let mut conn = self.app.open()?;
        let ids: Vec<String> = ids.iter().map(std::string::ToString::to_string).collect();
        let wanted = if args.has("--all") {
            None
        } else {
            Some(ids.as_slice())
        };
        let done = prw_errors::Record::acknowledge(&mut conn, wanted, clock::now())
            .map_err(|why| usage(why.to_string()))?;
        if done == 0 {
            return Err(refused("nothing to acknowledge"));
        }
        Ok(format!("Acknowledged {done}\n"))
    }

    pub fn health(&self) -> Reply {
        let adapters = self.app.adapters();
        let found = prw_health::Health::check(
            self.app.state_dir(),
            self.app.registry(),
            adapters.host_or(),
            adapters.sessions(),
            |dir| {
                prw_updates::Updates::of(
                    dir,
                    adapters.git(),
                    adapters.feed(),
                    adapters.programs(),
                    adapters.notifier(),
                )
                .failure()
            },
        );
        let answer = if self.args.json() {
            wire::json(found.json())
        } else {
            found.text()
        };
        if found.green() {
            Ok(answer)
        } else {
            print!("{answer}");
            Err(refused(format!("{} problems", found.problems.len())))
        }
    }
}
