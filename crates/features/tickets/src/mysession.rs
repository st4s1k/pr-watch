use std::path::Path;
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
use prw_types::SessionId;
use serde_json::Value;

use crate::claims::Claims;
use crate::menufacts::MenuFacts;
use crate::read;
use crate::rules::mysession::{MySessionPlan, RowVisibility};
use crate::ticket::Ticket;
use crate::work::Work;
use crate::Instructions;

pub(crate) const BY: &str = crate::rules::mysession::BY;

struct Place {
    repo: String,
    story: Option<String>,
}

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

    fn free(live: &[Record], key: &str, story: Option<&str>) -> Result<(), Error> {
        Self::refusal(live, key, story).map_or(Ok(()), |why| Err(Error::Refused(why)))
    }

    fn place(&self, conn: &Db, key: &str) -> Result<Place, Error> {
        let state_dir = self.run.state_dir;
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let row = rows
            .iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let story = row["parent"]["key"].as_str();
        let live = Record::live(conn)?;
        if Self::yours(&live, key).is_some() {
            return Err(Error::Refused(
                MySessionPlan::already_running_refusal().into(),
            ));
        }
        Self::free(&live, key, story)?;
        let kept_repo = Work::of(conn, story.unwrap_or(key)).map(|one| one.repo);
        let settings = Settings::of(state_dir);
        let is_known = kept_repo.as_deref().is_some_and(|repo| {
            repo.parse()
                .is_ok_and(|name| settings.repo(&name).is_some())
        });
        let repo = MySessionPlan::keep_valid_repo(kept_repo.as_deref(), is_known).map_or_else(
            || Work::pick_repo(state_dir, conn, self.run.branches, self.run.reads, row),
            String::from,
        );
        Ok(Place {
            repo,
            story: story.map(String::from),
        })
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
        let place = lane.read(|conn| self.place(conn, key))??;
        let settings = Settings::of(state_dir);
        let repo = place
            .repo
            .parse()
            .ok()
            .and_then(|name| settings.repo(&name))
            .ok_or_else(|| Error::Refused(MySessionPlan::missing_repo_refusal(key)))?;
        let folder = repo.your_folder_or_why()?;
        let page = Compose::write_mine(state_dir, &place.repo, key, &skill)?;
        let claims = self.run.claims();
        let claiming = claims.note_in(lane, reg, key, Holder::Session(BY.into()), now)?;
        match self.open(lane, key, &place, &folder, &page) {
            Ok(id) => {
                log::action(&format!(
                    "tickets: {key}: Start in my session: your session {id} opened in {} with the {skill} skill",
                    folder.display()
                ));
                if let Some(claiming) = claiming {
                    claims
                        .move_noted_in(lane, claiming)
                        .map_err(|why| Self::not_moved(key, &id, &why))?;
                }
                Ok(format!("{key}: your session {id} is open"))
            }
            Err(why) => {
                if let Some(claiming) = claiming {
                    Claims::drop_note_in(lane, claiming).or_log("release claim");
                }
                Err(why)
            }
        }
    }

    fn open(
        &self,
        lane: &impl Lane,
        key: &str,
        place: &Place,
        folder: &Path,
        page: &Path,
    ) -> Result<SessionId, Error> {
        let live = lane.read(Record::live)??;
        Self::free(&live, key, place.story.as_deref())?;
        let prompt = MySessionPlan::prompt(key);
        Mine::of(
            self.run.state_dir,
            self.run.sessions,
            self.run.programs,
            folder,
            &prompt,
        )
        .with_page(page)
        .open_ticket(key, &place.repo)
        .map_err(|why| Error::Refused(format!("Your session did not open: {why}")))
    }

    fn not_moved(key: &str, id: &SessionId, why: &Error) -> Error {
        Error::Refused(if matches!(why, Error::Stale) {
            MySessionPlan::claim_went(key, id.as_str())
        } else {
            MySessionPlan::not_moved(key, id.as_str(), &why.to_string())
        })
    }
}

#[cfg(test)]
#[path = "tests/mysession.rs"]
mod tests;
