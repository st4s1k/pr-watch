//! Start in my session: the skill you pick in Settings › Tickets (`Instructions::choose_mine`) gives a ticket's row the ⋯ menu item "Start
//! in my session": a story's or a ticket's own, never a subtask's nor a Done ticket's. The press opens your own Claude
//! session on the ticket, in your folder of its repo, with "Use the <skill> skill: let's work on <KEY>": your settings
//! and permissions, no guard. You drive it; PR Watch only opens it and keeps off the ticket with a claim (made before
//! it opens, and let go again when it does not open). While that session runs the row's menu has Open terminal, which
//! names the session.

use crate::read::Read;
use crate::Error;
use prw_core::claim::Holder;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_sessions::mine::Mine;
use prw_sessions::record::Record;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::instructions::Instructions;
use crate::read;
use crate::ticket::Ticket;
use crate::work::Work;

pub(crate) const BY: &str = "Start in my session";
const PRESS: &str = "mine";
const TERM: &str = "term";

/// Start in my session, for the folders of `state_dir`.
pub struct MySession<'a> {
    pub state_dir: &'a StateDir,
}

impl MySession<'_> {
    /// The session of yours that Start in my session opened on `key`, while it runs.
    fn yours(conn: &Connection, key: &str) -> Option<Record> {
        Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .find(|one| one.kind == Kind::Mine && one.key == key)
    }

    /// The row's ⋯ menu: Open terminal while your session on it runs; else, with a skill picked and installed, Start in my
    /// session where nothing of PR Watch's is on the ticket. `nested`: a subtask whose story is on the tab has none.
    pub fn menu(&self, conn: &Connection, row: &Value, nested: bool) -> Value {
        let key = row["key"].as_str().unwrap_or("");
        if nested || read::done(row) {
            return json!([]);
        }
        if let Some(yours) = Self::yours(conn, key) {
            let session = json!({"id": yours.id, "name": format!("{key}: your session on it")});
            return json!([{"label": "Open terminal", "act": TERM, "session": session}]);
        }
        let story = row["parent"]["key"].as_str();
        if (Instructions {
            state_dir: self.state_dir,
        })
        .mine_usable()
        .is_ok()
            && Self::refusal(conn, key, story).is_none()
        {
            return json!([{"label": BY, "act": PRESS}]);
        }
        json!([])
    }

    /// Why PR Watch's own session being on the ticket (or its story) keeps Start in my session away; none when it is not.
    fn refusal(conn: &Connection, key: &str, story: Option<&str>) -> Option<String> {
        [Some(key), story].into_iter().flatten().find_map(|one| {
            (!Ticket::of(conn, one).sessions(conn).is_empty())
                .then(|| format!("PR Watch's session is on {one}: Stop it on its card first"))
        })
    }

    /// Start in my session on `key`: your session opens in your folder of its repo, the ticket claimed meanwhile. The
    /// repo is the one the ticket's work was started in, else the pick Start makes. A claim the press made goes again when
    /// the session does not open.
    pub fn start(
        &self,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let skill = Instructions { state_dir }.mine_usable()?;
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let row = rows
            .iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let story = row["parent"]["key"].as_str();
        if Self::yours(conn, key).is_some() {
            return Err(Error::Refused(
                "Your session on it runs already: Open terminal is in its row's menu".into(),
            ));
        }
        if let Some(why) = Self::refusal(conn, key, story) {
            return Err(Error::Refused(why));
        }
        let kept_repo = Work::of(conn, story.unwrap_or(key)).map(|one| one.repo);
        let settings = Settings::of(state_dir);
        let named = kept_repo
            .filter(|repo| settings.repo(repo).is_some())
            .unwrap_or_else(|| Work::pick_repo(state_dir, conn, row));
        let repo = settings.repo(&named).ok_or_else(|| {
            Error::Refused(format!(
                "{key}: PR Watch cannot tell which repo it belongs to: Start asks, or name it in the ticket"
            ))
        })?;
        let folder = repo.your_folder_or_why()?;
        let made = Claims::held(conn, key).is_none();
        Claims::claim(state_dir, reg, conn, key, Holder::Session(BY.into()), now)?;
        let prompt = format!("Use the {skill} skill: let's work on {key}");
        match Mine::of(state_dir, &folder, &prompt).open_ticket(key, &named) {
            Ok(id) => {
                log::action(&format!(
                    "tickets: {key}: Start in my session: your session {id} opened in {} with the {skill} skill",
                    folder.display()
                ));
                Ok(format!("{key}: your session {id} is open"))
            }
            Err(why) => {
                if made {
                    let _ = Claims::unclaim(state_dir, reg, conn, key, now);
                }
                Err(Error::Refused(format!("Your session did not open: {why}")))
            }
        }
    }
}
