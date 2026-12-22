use std::collections::HashMap;

use prw_core::log::OrLog;
use prw_errors::Report;
use prw_store::door::MoveRow;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::rules::buildwait::{BuildWait, RowWords, Seen, HINT};

const NOTE: &str = "build-waits";

pub(crate) struct NotStarted {
    pub key: String,
    pub refused: Option<String>,
}

pub(crate) struct BuildWaits<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

impl BuildWaits<'_> {
    fn source(key: &str) -> String {
        format!("build-waits:{key}")
    }

    fn parse(text: &str) -> Option<BuildWait> {
        serde_json::from_str(text).ok()
    }

    pub(crate) fn row(conn: &Db, key: &str, ready_since: i64) -> RowWords {
        match Keep::on(conn).note_get(NOTE, key) {
            Ok(note) => note.as_deref().and_then(Self::parse).map_or_else(
                || RowWords::since(ready_since),
                |wait| wait.row(uncounted::awake(wait.since, clock::now())),
            ),
            Err(_) => RowWords::unread(),
        }
    }

    pub(crate) fn follow(&self, conn: &Db, waiting: Vec<NotStarted>) -> Result<(), Failure> {
        let mut kept: HashMap<String, String> = Keep::on(conn).notes(NOTE)?.into_iter().collect();
        for one in waiting {
            let before = kept.remove(&one.key);
            self.go_on(conn, one, before.as_deref().and_then(Self::parse))?;
        }
        for key in kept.keys() {
            self.settle(key);
            Keep::on(conn)
                .note_del(NOTE, key)
                .or_log("ended build wait");
        }
        Ok(())
    }

    fn go_on(
        &self,
        conn: &Db,
        NotStarted { key, refused }: NotStarted,
        before: Option<BuildWait>,
    ) -> Result<(), Failure> {
        let was_reported = before.as_ref().is_some_and(|wait| wait.reported.is_some());
        let written = MoveRow::newest(conn, TABLE, &key, StepEvent::Written.as_str())?
            .and_then(|row| clock::parse(&row.at));
        let mut wait = BuildWait::after(
            before,
            Seen {
                written,
                refused,
                now: self.now,
            },
        );
        if was_reported && wait.reported.is_none() {
            self.settle(&key);
        }
        let waited = uncounted::awake(wait.since, self.now);
        if wait.report_due(waited) {
            self.report(&key, &wait.report_what(&key, waited));
            wait.reported = Some(wait.why.clone());
        }
        Keep::on(conn)
            .note_put(NOTE, &key, &serde_json::json!(wait).to_string())
            .or_log("build wait");
        Ok(())
    }

    fn report(&self, key: &str, what: &str) {
        let mut late = Report::new(&Self::source(key), "warning", what);
        late.key = Some(Self::source(key));
        late.fix_hint = Some(HINT.into());
        late.send(self.state_dir);
    }

    fn settle(&self, key: &str) {
        prw_errors::Record::recovered(self.state_dir, &Self::source(key));
    }
}
