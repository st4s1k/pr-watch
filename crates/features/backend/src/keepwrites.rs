use prw_answers::look::Look;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_store::DbChange;
use prw_types::failure::{usage, Failure};

use crate::lookpress::LookPress;

pub(crate) struct ServePut {
    pub name: &'static str,
    pub value: String,
}

impl DbChange for ServePut {
    type Answer = Result<(), Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Keep::on(db).serve_put(self.name, &self.value)
    }
}

pub(crate) struct LookKept {
    pub look: Look,
}

impl DbChange for LookKept {
    type Answer = Result<Look, Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        let keep = Keep::on(db);
        let kept = LookPress::parsed(keep.serve_get("ui")?);
        let given = self.look;
        let ui = Look {
            motion: given.motion.or(kept.motion),
            mode: given.mode.or(kept.mode),
            dark_theme: given.dark_theme.or(kept.dark_theme),
            light_theme: given.light_theme.or(kept.light_theme),
            whats_new_seen: given.whats_new_seen.or(kept.whats_new_seen),
        };
        keep.serve_put("ui", &serde_json::to_string(&ui).map_err(usage)?)?;
        Ok(ui)
    }
}

pub(crate) struct MigrationDismissed;

impl DbChange for MigrationDismissed {
    type Answer = Result<(), Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        prw_updates::Migration::dismiss(db)
    }
}

pub(crate) struct SlackMarkedRead {
    pub channel: String,
    pub upto_ts: String,
}

impl DbChange for SlackMarkedRead {
    type Answer = Result<usize, Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        prw_slack::kept::Kept::on(db).mark_read(&self.channel, &self.upto_ts)
    }
}
