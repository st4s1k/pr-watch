use std::sync::Arc;

use crate::read::Read;
use crate::ticketrun::TicketRun;
use crate::Error;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_sessions::compose::Compose;
use prw_sessions::lane::Lane;
use prw_sessions::mine::Mine;
use prw_sessions::record::Record;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::claim::Holder;
use serde_json::Value;

use crate::claims::Claims;
use crate::menufacts::MenuFacts;
use crate::read;
use crate::rules::mysession::{MySessionPlan, RowVisibility};
use crate::ticket::Ticket;
use crate::work::Work;
use crate::Instructions;

pub(crate) const BY: &str = crate::rules::mysession::BY;

pub struct MySession<'a> {
    pub run: &'a TicketRun<'a>,
}

impl MySession<'_> {
    fn yours<'a>(live: &'a [Record], key: &str) -> Option<&'a Record> {
        live.iter()
            .find(|one| one.kind == Kind::Mine && one.key.to_string() == key)
    }

    pub fn menu(facts: &MenuFacts, row: &Value, nested: bool) -> Value {
        let key = row["key"].as_str().unwrap_or("");
        let yours_id = Self::yours(&facts.live, key).map(|yours| yours.id.as_str());
        let story = row["parent"]["key"].as_str();
        let refusal = Self::refusal(&facts.live, key, story);
        let vis = if nested || read::done(row) {
            RowVisibility::Hidden
        } else {
            RowVisibility::Open
        };
        MySessionPlan::menu(
            facts.claude,
            facts.startable,
            vis,
            key,
            yours_id,
            refusal.as_deref(),
        )
    }

    fn refusal(live: &[Record], key: &str, story: Option<&str>) -> Option<String> {
        MySessionPlan::refusal(
            key,
            story,
            !Ticket::sessions_in(live, key).is_empty(),
            story.is_some_and(|one| !Ticket::sessions_in(live, one).is_empty()),
        )
    }

    fn named(&self, conn: &Db, key: &str) -> Result<(String, bool), Error> {
        let state_dir = self.run.state_dir;
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let row = rows
            .iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let story = row["parent"]["key"].as_str();
        let live = Record::live(conn).unwrap_or_default();
        if Self::yours(&live, key).is_some() {
            return Err(Error::Refused(
                MySessionPlan::already_running_refusal().into(),
            ));
        }
        if let Some(why) = Self::refusal(&live, key, story) {
            return Err(Error::Refused(why));
        }
        let kept_repo = Work::of(conn, story.unwrap_or(key)).map(|one| one.repo);
        let settings = Settings::of(state_dir);
        let is_known = kept_repo.as_deref().is_some_and(|repo| {
            repo.parse()
                .is_ok_and(|name| settings.repo(&name).is_some())
        });
        let named = MySessionPlan::keep_valid_repo(kept_repo.as_deref(), is_known).map_or_else(
            || Work::pick_repo(state_dir, conn, self.run.branches, self.run.reads, row),
            String::from,
        );
        Ok((named, Claims::held(conn, key).is_none()))
    }

    pub fn start_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        let state_dir = self.run.state_dir;
        let skill = Instructions { state_dir }.mine_usable()?;
        let (named, made) = lane.read(|conn| self.named(conn, key))??;
        let settings = Settings::of(state_dir);
        let repo = named
            .parse()
            .ok()
            .and_then(|name| settings.repo(&name))
            .ok_or_else(|| Error::Refused(MySessionPlan::missing_repo_refusal(key)))?;
        let folder = repo.your_folder_or_why()?;
        let page = Compose::write_mine(state_dir, &named, key, &skill)?;
        let claims = self.run.claims();
        claims.claim_in(lane, reg, key, Holder::Session(BY.into()), now)?;
        let prompt = MySessionPlan::prompt(key);
        match Mine::of(
            state_dir,
            self.run.sessions,
            self.run.programs,
            &folder,
            &prompt,
        )
        .with_page(&page)
        .open_ticket(key, &named)
        {
            Ok(id) => {
                log::action(&format!(
                    "tickets: {key}: Start in my session: your session {id} opened in {} with the {skill} skill",
                    folder.display()
                ));
                Ok(format!("{key}: your session {id} is open"))
            }
            Err(why) => {
                if MySessionPlan::should_release_claim(made) {
                    claims
                        .release_in(lane, reg, key, now)
                        .or_log("release claim");
                }
                Err(Error::Refused(format!("Your session did not open: {why}")))
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/mysession.rs"]
mod tests;
