use prw_core::log::OrLog;
use prw_store::asks::{AskRow, Asks};
use prw_store::store::Db;
use prw_store::DbChange;
use prw_types::failure::Failure;
use serde_json::Value;

pub(crate) struct AsksBefore {
    pub since: String,
}

impl DbChange for AsksBefore {
    type Answer = Result<usize, Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        let asks = Asks::on(db);
        asks.drop_asks_before(&self.since)?;
        asks.sweep_answers(&self.since)
    }
}

pub(crate) struct AsksListed;

impl DbChange for AsksListed {
    type Answer = Result<Vec<AskRow>, Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Asks::on(db).list()
    }
}

pub(crate) struct AskDone {
    pub id: i64,
}

impl DbChange for AskDone {
    type Answer = ();

    fn apply(self, db: &mut Db) {
        Asks::on(db).finish_no_answer(self.id).or_log("finish ask");
    }
}

pub(crate) struct AskAnswered {
    pub id: i64,
    pub ok: bool,
    pub answer: Value,
    pub at: String,
}

impl DbChange for AskAnswered {
    type Answer = ();

    fn apply(self, db: &mut Db) {
        Asks::on(db)
            .finish_ask(self.id, self.ok, &self.answer, &self.at)
            .or_log("finish ask");
    }
}
