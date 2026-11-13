//! Start in my session: the skill you pick in Settings › Tickets (`mine.rs`) gives a ticket's row the ⋯ menu item "Start
//! in my session": a story's or a ticket's own, never a subtask's nor a Done ticket's. The press opens your own Claude
//! session on the ticket, in your folder of its repo, with "Use the <skill> skill: let's work on <KEY>": your settings
//! and permissions, no guard. You drive it; PR Watch only opens it and keeps off the ticket with a claim (made before
//! it opens, and let go again when it does not open). While that session runs the row's menu has Open terminal.

use crate::Error;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_sessions::mine::open_ticket;
use prw_sessions::record;
use serde_json::{json, Value};

use crate::ticket::Ticket;
use crate::work::Work;
use crate::{claims, mine, read};

const BY: &str = "Start in my session";
const PRESS: &str = "mine";
const TERM: &str = "term";

/// True when a session of yours that Start in my session opened on `key` runs.
fn yours_runs(conn: &Connection, key: &str) -> bool {
    record::live(conn)
        .unwrap_or_default()
        .iter()
        .any(|one| one.kind == Kind::Mine && one.key == key)
}

/// The row's ⋯ menu: Open terminal while your session on it runs; else, with a skill picked and installed, Start in my
/// session where nothing of PR Watch's is on the ticket. `nested`: a subtask whose story is on the tab has none.
pub fn menu(state_dir: &StateDir, conn: &Connection, row: &Value, nested: bool) -> Value {
    let key = row["key"].as_str().unwrap_or("");
    if nested || read::done(row) {
        return json!([]);
    }
    if yours_runs(conn, key) {
        return json!([{"label": "Open terminal", "act": TERM}]);
    }
    let story = row["parent"]["key"].as_str();
    if mine::usable(state_dir).is_ok() && refusal(conn, key, story).is_none() {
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
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    now: i64,
) -> Result<String, Error> {
    let skill = mine::usable(state_dir)?;
    let data = read::kept(conn);
    let rows = read::all(&data);
    let row = rows
        .iter()
        .find(|row| row["key"] == key)
        .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
    let story = row["parent"]["key"].as_str();
    if yours_runs(conn, key) {
        return Err(Error::Refused(
            "Your session on it runs already: Open terminal is in its row's menu".into(),
        ));
    }
    if let Some(why) = refusal(conn, key, story) {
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
    let folder = repo.your_folder_or_why().map_err(Error::Refused)?;
    let made = claims::held(conn, key).is_none();
    claims::claim(state_dir, reg, conn, (key, BY), now)?;
    let prompt = format!("Use the {skill} skill: let's work on {key}");
    match open_ticket(state_dir, key, &named, &folder, &prompt) {
        Ok(id) => {
            log::action(&format!(
                "tickets: {key}: Start in my session: your session {id} opened in {} with the {skill} skill",
                folder.display()
            ));
            Ok(format!("{key}: your session {id} is open"))
        }
        Err(why) => {
            if made {
                let _ = claims::unclaim(state_dir, reg, conn, key, now);
            }
            Err(Error::Refused(format!("Your session did not open: {why}")))
        }
    }
}
