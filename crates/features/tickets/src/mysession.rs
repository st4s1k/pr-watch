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
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::menufacts::MenuFacts;
use crate::read;
use crate::ticket::Ticket;
use crate::work::Work;
use crate::Instructions;

pub(crate) const BY: &str = "Start in my session";
const PRESS: &str = "mine";
const TERM: &str = "term";

pub struct MySession<'a> {
    pub run: &'a TicketRun<'a>,
}

impl MySession<'_> {
    fn yours<'a>(live: &'a [Record], key: &str) -> Option<&'a Record> {
        live.iter()
            .find(|one| one.kind == Kind::Mine && one.key.to_string() == key)
    }

    pub fn menu(facts: &MenuFacts, row: &Value, nested: bool) -> Value {
        if !facts.claude {
            return json!([]);
        }
        let key = row["key"].as_str().unwrap_or("");
        if nested || read::done(row) {
            return json!([]);
        }
        if let Some(yours) = Self::yours(&facts.live, key) {
            let session = json!({"id": yours.id, "name": format!("{key}: your session on it")});
            return json!([{"label": "Open terminal", "act": TERM, "session": session}]);
        }
        let story = row["parent"]["key"].as_str();
        if facts.startable && Self::refusal(&facts.live, key, story).is_none() {
            return json!([{"label": BY, "act": PRESS}]);
        }
        json!([])
    }

    fn refusal(live: &[Record], key: &str, story: Option<&str>) -> Option<String> {
        [Some(key), story].into_iter().flatten().find_map(|one| {
            (!Ticket::sessions_in(live, one).is_empty())
                .then(|| format!("PR Watch's session is on {one}: Stop it on its card first"))
        })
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
                "Your session on it runs already: Open terminal is in its row's menu".into(),
            ));
        }
        if let Some(why) = Self::refusal(&live, key, story) {
            return Err(Error::Refused(why));
        }
        let kept_repo = Work::of(conn, story.unwrap_or(key)).map(|one| one.repo);
        let settings = Settings::of(state_dir);
        let named = kept_repo
            .filter(|repo| {
                repo.parse()
                    .is_ok_and(|name| settings.repo(&name).is_some())
            })
            .unwrap_or_else(|| {
                Work::pick_repo(state_dir, conn, self.run.branches, self.run.reads, row)
            });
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
            .ok_or_else(|| {
            Error::Refused(format!(
                "{key}: PR Watch cannot tell which repo it belongs to: Start asks, or name it in the ticket"
            ))
        })?;
        let folder = repo.your_folder_or_why()?;
        let page = Compose::write_mine(state_dir, &named, key, &skill)?;
        let claims = self.run.claims();
        claims.claim_in(lane, reg, key, Holder::Session(BY.into()), now)?;
        let prompt = format!("let's work on {key}");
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
                if made {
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
